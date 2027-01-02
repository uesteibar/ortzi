package com.uesteibar.ortzi

import android.Manifest
import android.content.Context
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Choreographer
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.concurrent.thread
import com.uesteibar.ortzi.ui.PageShown
import com.uesteibar.ortzi.ui.PictureSource
import com.uesteibar.ortzi.ui.Viewed
import com.uesteibar.ortzi.ui.Widgets
import com.uesteibar.ortzi.ui.sentKey
import com.uesteibar.ortzi.ui.sentPictures
import uniffi.ortzi_core.Approval
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.Approvals
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationKind
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.CoreListener
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.FileSize
import uniffi.ortzi_core.FoundMessage
import uniffi.ortzi_core.FoundMessages
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.ModelList
import uniffi.ortzi_core.fitFiles
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.ModelPrefs
import uniffi.ortzi_core.OrtziCore
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.Place
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.ProviderSign
import uniffi.ortzi_core.Places
import uniffi.ortzi_core.PushApp
import uniffi.ortzi_core.PushSettingsView
import uniffi.ortzi_core.PushSwitch
import uniffi.ortzi_core.Roster
import uniffi.ortzi_core.SearchResults
import uniffi.ortzi_core.SlashList
import uniffi.ortzi_core.TextRange
import uniffi.ortzi_core.VoiceNote
import uniffi.ortzi_core.forgetKeptRoster
import uniffi.ortzi_core.registerPushRelay

sealed interface SessionMode {
    /** A stored sign-in is being read: which screen comes is not known yet. */
    data object Restoring : SessionMode
    data object Disconnected : SessionMode
    data object Demo : SessionMode
    data class Gateway(val address: String) : SessionMode
}

data class ActiveDraft(
    val draft: Draft,
    val modelId: String,
    val modelName: String,
    val effort: Effort,
    val modelPicked: Boolean = false,
    val effortPicked: Boolean = false,
    /** Off, or null: a new session asks unless he says otherwise. */
    val approval: Approval? = null,
    /** Who serves [modelId], for the mark of the composer. */
    val provider: ProviderSign? = null,
) {
    /** The selector as the core offers it, with his choice marked. */
    val approvals: Approvals?
        get() = draft.composer.approvals?.let { if (approval == null) it else it.copy(current = approval) }

    fun approve(choice: Approval): ActiveDraft = copy(approval = choice.takeIf { it == Approval.OFF })
}

object DraftRefreshPolicy {
    fun merge(current: ActiveDraft, fetched: Draft): ActiveDraft {
        val hasFetchedModel =
            fetched.composer.modelId.isNotBlank() || fetched.composer.modelName.isNotBlank()
        val nextModelId = if (current.modelPicked || !hasFetchedModel) {
            current.modelId
        } else {
            fetched.composer.modelId
        }
        val nextModelName = if (current.modelPicked || !hasFetchedModel) {
            current.modelName
        } else {
            fetched.composer.modelName
        }
        val nextProvider = if (current.modelPicked || !hasFetchedModel) {
            current.provider
        } else {
            fetched.composer.provider
        }
        val nextEffort = if (current.effortPicked) {
            current.effort
        } else {
            fetched.composer.effort
        }
        return current.copy(
            draft = fetched,
            modelId = nextModelId,
            modelName = nextModelName,
            effort = nextEffort,
            provider = nextProvider,
            // Chosen for the one bot, not for the next.
            approval = current.approval.takeIf { fetched.place.botId == current.draft.place.botId },
        )
    }

    /** A picked model brings its own first level, which a later refresh must not replace. */
    fun pick(current: ActiveDraft, model: ModelOption): ActiveDraft = current.copy(
        modelId = model.id,
        modelName = model.name,
        provider = model.sign,
        effort = model.startEffort ?: current.effort,
        modelPicked = true,
        effortPicked = true,
    )
}

/** What a result of the search opened its chat for. */
data class Sought(
    val conversationId: String,
    val words: String,
    /** The message that holds them, once the core has found it. */
    val itemId: String? = null,
    val shown: Boolean = false,
)

data class SnackbarNotice(
    val id: Long,
    val label: String,
    val title: String,
    val undoConversationId: String?,
)

/**
 * Owns the active [OrtziCore] instance (gateway or demo fixture), applies patches on the main
 * thread, keeps the gateway credentials via Android Keystore, and persists the small screen-only
 * state (which bots are open, which projects are collapsed).
 */
class OrtziState(
    context: Context,
    private val credentialsStore: CredentialsStore = KeystoreCredentialsStore(context),
    voiceRecorderFactory: VoiceRecorderFactory = AndroidVoiceRecorderFactory(context.applicationContext),
    private var voicePermissionChecker: () -> Boolean = {
        context.applicationContext.checkSelfPermission(Manifest.permission.RECORD_AUDIO) ==
            PackageManager.PERMISSION_GRANTED
    },
    private var voiceClockMs: () -> Long = { SystemClock.elapsedRealtime() },
) {
    private val appContext = context.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val prefs: SharedPreferences =
        appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    var sessionMode: SessionMode by mutableStateOf(SessionMode.Disconnected)
        private set

    var connectState: ConnectState by mutableStateOf(ConnectState())
        private set

    val connectInProgress: Boolean
        get() = connectState.inProgress

    /**
     * The roster that Home shows next came after a sign-in on the Connect screen in this run, not
     * at a start with the last list: its bots come in one after the other. Home takes it once.
     */
    var botsArrive: Boolean by mutableStateOf(false)

    val connectError: String?
        get() = connectState.error

    val connectProgressMessage: String?
        get() = connectState.progressMessage

    var roster: Roster? by mutableStateOf(null)
        private set

    var openConversationId: String? by mutableStateOf(null)
        private set

    /** The replies of the open chat that are coming in, and how far each one shows. */
    internal val reveals = Reveals()

    private var shownConversation: Conversation? by mutableStateOf(null)

    var conversation: Conversation?
        get() = shownConversation
        private set(value) {
            if (value?.id != shownConversation?.id) reveals.clear()
            value?.items?.forEach(reveals::heard)
            shownConversation = value
        }

    var searchOpen: Boolean by mutableStateOf(false)
        private set

    /** The chats in which the words of the search were said, for the query that it names. */
    var said: FoundMessages? by mutableStateOf(null)
        private set

    /** What he came for in the open chat, when a result of the search opened it. */
    var sought: Sought? by mutableStateOf(null)
        private set

    /** Set while "See all" of a bot is on the screen, or under the chat or draft that is. */
    var allSessions: AllSessions? by mutableStateOf(null)
        private set

    /** Where he was in the home list. */
    var homeList = LazyListState()
        private set

    private var trail: List<String> = emptyList()

    /** Opened from outside the lists, as an archived session is from the finder: still places. */
    private val unlisted = mutableSetOf<String>()

    var activeDraft: ActiveDraft? by mutableStateOf(null)
        private set

    /** Moves when the models he keeps or the efforts they remember may have changed. */
    var modelRevision: Long by mutableStateOf(0L)
        private set

    /** Why the core turned down a choice of a model or an effort as it was made. */
    private var turnedDown: String? by mutableStateOf(null)

    /** The grey line of the selector: that, or what the conversation says of a choice not taken. */
    val modelRefusal: String?
        get() = turnedDown ?: conversation?.composer?.refused

    var showModelSheet: Boolean by mutableStateOf(false)
        private set

    var showControlsSheet: Boolean by mutableStateOf(false)
        private set

    var snackbar: SnackbarNotice? by mutableStateOf(null)
        private set

    private var snackbarSeq = 0L

    var openBots: Set<String> by mutableStateOf(loadSet(KEY_OPEN_BOTS))
        private set

    var pinnedBots: List<String> by mutableStateOf(loadOrderedList(KEY_PINNED_BOTS))
        private set

    var collapsedProjects: Set<String> by mutableStateOf(loadSet(KEY_COLLAPSED_PROJECTS))
        private set

    var drafts: Map<String, String> by mutableStateOf(emptyMap())
        private set

    var editingQueuedId: String? by mutableStateOf(null)
        private set

    var draftSending: Boolean by mutableStateOf(false)
        private set

    var voiceRecording: VoiceRecordingUiState? by mutableStateOf(null)
        private set

    var pendingSends: List<PendingSend> by mutableStateOf(emptyList())
        private set

    /** Messages that took the place of a dimmed row of [pendingSends]: they only lose the dimness. */
    val settledItemIds: MutableSet<String> = mutableSetOf()

    var attachedFiles: Map<String, List<PickedAttachment>> by mutableStateOf(emptyMap())
        private set

    var attachmentErrors: Map<String, String> by mutableStateOf(emptyMap())
        private set

    var sharedIncomingFiles: List<PickedAttachment> by mutableStateOf(emptyList())
        private set

    var sharedIncomingError: String? by mutableStateOf(null)
        private set

    var sharedIncomingText: String? by mutableStateOf(null)
        private set

    /** Moves on when what is held is replaced or dropped: files still being read are then not taken. */
    private var shareGeneration = 0L

    var scrollToBottomNonce: Long by mutableStateOf(0L)
        private set

    var loadingOlderConversationId: String? by mutableStateOf(null)
        private set

    var stoppingTaskKeys: Set<String> by mutableStateOf(emptySet())
        private set

    var taskStopErrors: Map<String, String> by mutableStateOf(emptyMap())
        private set

    var selfUpdateEnabled: Boolean by mutableStateOf(BuildConfig.SELF_UPDATE_ENABLED)
        private set

    var installedVersionName: String by mutableStateOf(BuildConfig.VERSION_NAME)
        private set

    var availableUpdate: AvailableUpdate? by mutableStateOf(null)
        private set

    var updateDismissedForSession: Boolean by mutableStateOf(false)
        private set

    var showUpdateSheet: Boolean by mutableStateOf(false)
        private set

    var updateDownloadState: UpdateDownloadState by mutableStateOf(UpdateDownloadState.Idle)
        private set

    var manualUpdateCheckState: ManualUpdateCheckState by mutableStateOf(ManualUpdateCheckState.Idle)
        private set

    var canInstallUpdates: Boolean by mutableStateOf(true)
        private set

    var whatsNewReleases: List<ChangelogRelease>? by mutableStateOf(null)
        private set

    val visibleHomeUpdate: AvailableUpdate?
        get() = if (selfUpdateEnabled && !updateDismissedForSession) availableUpdate else null

    var pushAddress: String by mutableStateOf(prefs.getString(KEY_PUSH_ADDRESS, "") ?: "")
        private set

    var pushOnThisPhone: Boolean by mutableStateOf(prefs.getBoolean(KEY_PUSH_ON_THIS_PHONE, true))
        private set

    var pushSettings: PushSettingsView? by mutableStateOf(null)
        private set

    var pushLoading: Boolean by mutableStateOf(false)
        private set

    var pushStatusLine: String? by mutableStateOf(null)
        private set

    var pushStatusIsError: Boolean by mutableStateOf(false)
        private set

    var pushAvailability: PushAvailability by mutableStateOf(PushAvailability.NOT_BUILT_IN)
        private set

    var notificationsPermitted: Boolean by mutableStateOf(true)
        private set

    var showPushPermissionCard: Boolean by mutableStateOf(false)
        private set

    private var pushPermissionDismissed: Boolean =
        prefs.getBoolean(KEY_PUSH_PERMISSION_DISMISSED, false)

    /** Pending conversation id tapped from a push notification while the app was restoring. */
    private var pendingPushConversationId: String? = null

    /** Whether the Activity is currently resumed with the screen interactive. */
    @Volatile
    private var activityInFront: Boolean = false

    /** Whether the user has given touch/key input during this session. */
    @Volatile
    private var hadUserInput: Boolean = false

    /** Elapsed-realtime ms of the last presence input enqueue, to avoid flooding on touch bursts. */
    @Volatile
    private var lastInputReportedMs: Long = 0L

    val effectivePushAvailability: PushAvailability
        get() = if (sessionMode is SessionMode.Demo && !pushEnvOverriddenForTest) {
            PushAvailability.READY
        } else {
            pushAvailability
        }

    val notificationsRowOn: Boolean
        get() {
            val avail = effectivePushAvailability
            if (avail != PushAvailability.READY || !notificationsPermitted || !pushOnThisPhone) {
                return false
            }
            return sessionMode is SessionMode.Demo || pushAddress.isNotBlank()
        }

    val displayPushAddress: String
        get() = if (sessionMode is SessionMode.Demo && pushAddress.isBlank()) {
            DEMO_PUSH_ADDRESS
        } else {
            pushAddress
        }

    @Volatile
    internal var loadOlderGateForTest: (() -> Unit)? = null
    @Volatile
    internal var stopTaskGateForTest: (() -> Unit)? = null
    internal var storedCoreGateForTest: (() -> Unit)? = null
    internal var loadOlderCallCountForTest: Int = 0
    internal var observedPatchBatchesForTest: Int = 0
    internal var observedItemsInsertedPatchesForTest: Int = 0

    private val patchLock = Any()
    private val pendingPatches = ArrayDeque<ConversationPatch>()
    private var pendingPatchGeneration = -1L
    private var patchFlushToken = 0L
    private var patchFlushScheduled = false

    private var voiceController = VoiceRecordingController(
        recorderFactory = voiceRecorderFactory,
        clockMs = voiceClockMs,
    )
    private var attachmentReader: AttachmentReader = AndroidAttachmentReader(appContext)
    internal var filePickerOverrideForTest: (() -> List<String>)? = null
    private var attachmentSeq = 0L
    private var pendingSendSeq = 0L
    private val settledPendingVoiceFiles = mutableMapOf<String, RecordedVoiceFile>()
    @Volatile
    internal var voiceSendGateForTest: (() -> Unit)? = null
    @Volatile
    private var voicePollToken = 0L

    private val coreWorker = CoreCommandWorker("ortzi-core-worker")
    private val voiceWorker = CoreCommandWorker("ortzi-voice-worker")
    private val voiceLevelWorker = CoreCommandWorker("ortzi-voice-level-worker")
    private val updateWorker = CoreCommandWorker("ortzi-update-worker")
    private val pushWorker = CoreCommandWorker("ortzi-push-worker")

    private var pushKeyStore: PushKeyStore = KeystorePushKeyStore(appContext)
    private var pushEnvironment: PushEnvironment = AndroidPushEnvironment(appContext)
    private var pushEnvOverriddenForTest: Boolean = false
    @Volatile
    private var pushGeneration: Long = 0L
    @Volatile
    private var pushRegistrationSeq: Long = 0L

    private var updateTransport: UpdateTransport = AndroidUpdateTransport()
    private var updateInstaller: UpdateInstaller = AndroidUpdateInstaller(appContext)
    private var releasesUrl: String = BuildConfig.RELEASES_URL
    @Volatile
    private var bundledChangelogCache: List<ChangelogRelease>? = null
    @Volatile
    private var updateGeneration = 0L

    /** It runs only while the app is in front. */
    private val network = NetworkWatch(appContext) { wake() }
    private var closedForBackground = false
    /** Between [onBackground] and [onForeground]. */
    private var away = false
    private var creatingSession = false
    @Volatile
    private var coreGeneration = 0L
    private var core: CoreClient? by mutableStateOf(null)

    /** Where pictures are read from: what is drawn asks again when another core is there. */
    internal val pictureSource: PictureSource?
        get() = core
    internal var files = ChatFiles(AndroidFileHost(appContext)) { core }
        private set

    /** The pictures of a message of the open chat that he looks at, over everything else. */
    internal var viewed: Viewed? by mutableStateOf(null)

    /** A page that a bot opened, over the whole window. */
    internal var paged: PageShown? by mutableStateOf(null)
    internal val widgets = Widgets({ files }) { core }
    private var activeListener: CoreListener? = null
    private var pendingCore: CoreClient? = null
    private var pendingListener: CoreListener? = null
    private var pendingGateway: StoredGateway? = null

    init {
        (appContext as? OrtziApp)?.pushKeyStore = pushKeyStore
        refreshPushEnvironment()
        coreWorker.enqueue {
            AndroidVoiceRecorderFactory.cleanupOrphanedFiles(appContext)
        }
        initializeUpdatesOnStartup()
        startStoredGateway()
    }

    /** The core keeps the last roster in the app's private folder, which no backup takes. */
    private fun createGatewayCore(listener: CoreListener, gateway: StoredGateway): CoreClient {
        val folder = appContext.noBackupFilesDir.absolutePath
        return RealCoreClient(
            when (val auth = gateway.auth) {
                is GatewayAuth.Password -> OrtziCore.gatewayWithPassword(
                    listener,
                    gateway.address,
                    auth.username,
                    auth.password,
                    folder,
                )

                is GatewayAuth.Token -> OrtziCore.gateway(
                    listener,
                    gateway.address,
                    auth.token,
                    folder,
                )
            },
        )
    }

    private fun startStoredGateway() {
        if (!credentialsStore.hasStored()) return
        // The session begins here: what comes in during the read, a picked file say, is part of it.
        val gen = ++coreGeneration
        val listener = listenerFor(gen)
        val initialPins = pinnedBots
        val initialModelPrefs = loadModelPrefs()
        sessionMode = SessionMode.Restoring
        // The key store is slow, so the sign-in is read on the worker. The core starts from there at
        // once: the main thread is busy with the first screen, and the kept roster does not wait for it.
        coreWorker.enqueue {
            // The screen waits for this read: however it ends, it has to answer.
            val stored = runCatching { credentialsStore.load() }.getOrNull()
            postMain {
                // The demo, a disconnect or a shutdown came first.
                if (gen != coreGeneration) return@postMain
                sessionMode = if (stored != null) SessionMode.Gateway(stored.address) else SessionMode.Disconnected
            }
            if (stored == null || gen != coreGeneration) return@enqueue
            storedCoreGateForTest?.invoke()
            val created = try {
                createGatewayCore(listener, stored)
            } catch (_: OrtziException) {
                postMain {
                    if (gen != coreGeneration) return@postMain
                    credentialsStore.clear()
                    sessionMode = SessionMode.Disconnected
                }
                return@enqueue
            }
            if (initialPins.isNotEmpty()) {
                safeCore { created.setPinnedBots(initialPins) }
            }
            initialModelPrefs?.let { safeCore { created.setModelPrefs(it) } }
            val initial = try {
                created.roster()
            } catch (_: OrtziException) {
                null
            }
            postMain {
                if (gen != coreGeneration) {
                    closeLateCore(created)
                    return@postMain
                }
                core = created
                activeListener = listener
                pauseIfAway()
                if (initial != null && PatchApplier.shouldAcceptRoster(roster, initial)) {
                    roster = initial
                }
                syncPushForCore(afterSignIn = false)
                tryOpenPendingPushConversation()
            }
        }
    }

    fun updateConnectAddress(value: String) {
        connectState = connectState.withAddress(value)
    }

    fun updateConnectUsername(value: String) {
        connectState = connectState.withUsername(value)
    }

    fun updateConnectPassword(value: String) {
        connectState = connectState.withPassword(value)
    }

    fun updateConnectToken(value: String) {
        connectState = connectState.withToken(value)
    }

    fun toggleConnectMethod() {
        connectState = connectState.toggleMethod()
    }

    fun connectGateway() {
        if (connectState.inProgress) return
        when (val check = connectState.validate()) {
            is ValidationResult.Invalid -> {
                connectState = connectState.withValidationError(check.message)
                return
            }

            is ValidationResult.Valid -> {
                val gateway = check.gateway
                connectState = connectState.connecting()

                closeCoreQuietly(pendingCore)
                pendingCore = null
                pendingListener = null
                pendingGateway = gateway
                val gen = ++coreGeneration
                val listener = listenerFor(gen)
                val initialPins = pinnedBots
                val initialModelPrefs = loadModelPrefs()
                coreWorker.enqueue {
                    if (gen != coreGeneration) return@enqueue
                    val candidate = try {
                        createGatewayCore(listener, gateway)
                    } catch (e: OrtziException) {
                        val message = exceptionMessage(e)
                        postMain {
                            if (gen != coreGeneration) return@postMain
                            pendingGateway = null
                            connectState = connectState.failed(message)
                        }
                        return@enqueue
                    }
                    if (initialPins.isNotEmpty()) {
                        safeCore { candidate.setPinnedBots(initialPins) }
                    }
                    initialModelPrefs?.let { safeCore { candidate.setModelPrefs(it) } }
                    val initial = try {
                        candidate.roster()
                    } catch (_: OrtziException) {
                        null
                    }
                    postMain {
                        if (gen != coreGeneration) {
                            closeLateCore(candidate)
                            return@postMain
                        }
                        pendingCore = candidate
                        pendingListener = listener
                        if (initial != null) {
                            handleConnectRoster(gen, initial)
                        }
                    }
                }
            }
        }
    }

    fun enterDemoMode() {
        if (connectState.inProgress) return
        resetSessionUi()
        closeActiveCores()
        val gen = ++coreGeneration
        val listener = listenerFor(gen)
        activeListener = listener
        val created = RealCoreClient(OrtziCore.fixture(listener))
        core = created
        sessionMode = SessionMode.Demo
        connectState = connectState.clearNotices()
        safeCore {
            if (pinnedBots.isNotEmpty()) {
                created.setPinnedBots(pinnedBots)
            }
            loadModelPrefs(KEY_DEMO_MODEL_PREFS)?.let { created.setModelPrefs(it) }
            val initial = created.roster()
            if (PatchApplier.shouldAcceptRoster(roster, initial)) {
                roster = initial
            }
            pushSettings = created.pushSettings()
        }
        tryOpenPendingPushConversation()
    }

    fun enterDemoModeIfDisconnected() {
        if (sessionMode == SessionMode.Disconnected && !connectState.inProgress) {
            enterDemoMode()
        }
    }

    fun disconnect() {
        credentialsStore.clear()
        val activeCore = core
        val addrToUnregister = if (sessionMode is SessionMode.Gateway) pushAddress.trim() else ""
        val keyStore = pushKeyStore
        // What was kept for the next start goes with the gateway.
        if (activeCore != null) {
            coreWorker.enqueue { safeCore { activeCore.forgetRoster() } }
        }
        if (activeCore != null && addrToUnregister.isNotEmpty()) {
            // Detach activeCore so closeActiveCores() does not close it before unregister runs
            // on pushWorker, keeping blocking push HTTP off coreWorker.
            core = null
            activeListener = null
            val seeks = sought?.conversationId
            coreWorker.enqueue {
                if (seeks != null) safeCore { activeCore.closeConversation(seeks) }
                pushWorker.enqueue {
                    val deviceId = try {
                        keyStore.load()?.deviceId
                    } catch (_: Throwable) {
                        null
                    }
                    if (!deviceId.isNullOrBlank()) {
                        safeCore { activeCore.unregisterPushDevice(addrToUnregister, deviceId) }
                    }
                    try {
                        activeCore.close()
                    } catch (_: Throwable) {
                    }
                }
            }
        }
        closeActiveCores()
        // With no core yet there is nothing to ask. Behind the closes, which write.
        forgetKeptFile()
        resetSessionUi()
        discardShare()
        pushSettings = null
        pushStatusLine = null
        pushStatusIsError = false
        showPushPermissionCard = false
        connectState = connectState.reset()
        sessionMode = SessionMode.Disconnected
    }

    private fun forgetKeptFile() {
        val folder = appContext.noBackupFilesDir.absolutePath
        coreWorker.enqueue { forgetKeptRoster(folder) }
    }

    /** A core that came too late. One that has heard the whole list writes it as it closes. */
    private fun closeLateCore(late: CoreClient) {
        closeCoreQuietly(late)
        if (sessionMode == SessionMode.Disconnected) forgetKeptFile()
    }

    fun shutdown() {
        network.stop()
        discardVoiceRecording()
        clearPendingSends()
        files.close()
        closeActiveCores()
        coreWorker.shutdown()
        voiceWorker.shutdown()
        voiceLevelWorker.shutdown()
        updateWorker.shutdown()
        pushWorker.shutdown()
    }

    private fun closeActiveCores() {
        coreGeneration += 1L
        clearPendingPatches()
        closeCoreQuietly(core)
        core = null
        activeListener = null
        closeCoreQuietly(pendingCore)
        pendingCore = null
        pendingListener = null
        pendingGateway = null
    }

    private fun clearPendingPatches() {
        synchronized(patchLock) {
            pendingPatches.clear()
            pendingPatchGeneration = -1L
            patchFlushToken += 1L
            patchFlushScheduled = false
        }
    }

    private fun resetSessionUi() {
        discardVoiceRecording()
        clearPendingSends()
        clearPendingPatches()
        roster = null
        openConversationId = null
        conversation = null
        viewed = null
        said = null
        sought = null
        loadingOlderConversationId = null
        searchOpen = false
        allSessions = null
        homeList = LazyListState()
        activeDraft = null
        trail = emptyList()
        unlisted.clear()
        showModelSheet = false
        showControlsSheet = false
        snackbar = null
        drafts = emptyMap()
        attachedFiles = emptyMap()
        attachmentErrors = emptyMap()
        stoppingTaskKeys = emptySet()
        taskStopErrors = emptyMap()
        editingQueuedId = null
        draftSending = false
        closedForBackground = false
        creatingSession = false
    }

    private fun listenerFor(generation: Long): CoreListener = object : CoreListener {
        override fun rosterChanged(roster: Roster) {
            postMain {
                if (generation != coreGeneration) return@postMain
                if (sessionMode == SessionMode.Disconnected && connectInProgress) {
                    handleConnectRoster(generation, roster)
                } else if (PatchApplier.shouldAcceptRoster(this@OrtziState.roster, roster)) {
                    // What was asked for on a connection that is gone does not come.
                    val link = roster.connection?.state
                    if (link != ConnectionState.ONLINE && link != this@OrtziState.roster?.connection?.state) {
                        loadingOlderConversationId = null
                    }
                    val waited = openConversationId?.takeIf { conversation?.id != it && listed(it) }
                    this@OrtziState.roster = roster
                    if (waited != null && !listed(waited)) leaveIfGone(waited)
                    if (roster.bots.none { it.id == allSessions?.botId }) closeAllSessions()
                    refreshActiveDraft()
                    if (pushSettings != null) {
                        val active = core
                        if (active != null) {
                            pushWorker.enqueue {
                                if (generation != coreGeneration) return@enqueue
                                val view = try {
                                    active.pushSettings()
                                } catch (_: Throwable) {
                                    return@enqueue
                                }
                                postMain {
                                    if (generation == coreGeneration && pushSettings != null) {
                                        pushSettings = view
                                    }
                                }
                            }
                        }
                    }
                    tryOpenPendingPushConversation()
                }
            }
        }

        override fun modelPrefsChanged(prefs: ModelPrefs) {
            postMain {
                if (generation != coreGeneration) return@postMain
                // The demo's models are made up: they are kept apart and never replace his.
                saveModelPrefs(
                    if (sessionMode is SessionMode.Demo) KEY_DEMO_MODEL_PREFS else KEY_MODEL_PREFS,
                    prefs,
                )
                modelRevision++
            }
        }

        override fun messagesFound(found: FoundMessages) {
            postMain {
                if (generation == coreGeneration) said = found
            }
        }

        override fun noticeChanged(notice: uniffi.ortzi_core.Notice) {}

        override fun conversationOpened(conversation: Conversation) {
            postMain {
                if (generation != coreGeneration) return@postMain
                if (creatingSession || openConversationId == conversation.id) {
                    openConversationId = conversation.id
                    this@OrtziState.conversation = conversation
                    if (loadingOlderConversationId == conversation.id) {
                        loadingOlderConversationId = null
                    }
                    if (editingQueuedId != null &&
                        conversation.queue.messages.none { it.id == editingQueuedId }
                    ) {
                        editingQueuedId = null
                    }
                    pruneTaskStopState(conversation.id, conversation.tasks)
                    if (conversation.kind == ConversationKind.SESSION) {
                        ensureProjectVisible(conversation.botId, conversation.projectId)
                    }
                }
            }
        }

        override fun conversationChanged(patch: ConversationPatch) {
            var shouldSchedule = false
            var token = 0L
            synchronized(patchLock) {
                if (generation != coreGeneration) return
                if (pendingPatchGeneration != generation) {
                    pendingPatches.clear()
                    pendingPatchGeneration = generation
                }
                pendingPatches.addLast(patch)
                if (!patchFlushScheduled) {
                    patchFlushScheduled = true
                    token = patchFlushToken
                    shouldSchedule = true
                }
            }
            if (shouldSchedule) {
                schedulePatchFlush(generation, token)
            }
        }
    }

    private fun schedulePatchFlush(generation: Long, token: Long) {
        postMain {
            if (generation != coreGeneration) {
                clearPendingPatches()
                return@postMain
            }
            try {
                Choreographer.getInstance().postFrameCallback {
                    flushPendingPatches(generation, token)
                }
            } catch (_: Throwable) {
                flushPendingPatches(generation, token)
            }
        }
    }

    private fun flushPendingPatches(generation: Long, token: Long) {
        val batch: List<ConversationPatch> = synchronized(patchLock) {
            if (token != patchFlushToken) return
            patchFlushScheduled = false
            if (generation != coreGeneration ||
                pendingPatchGeneration != generation ||
                pendingPatches.isEmpty()
            ) {
                pendingPatches.clear()
                return
            }
            ArrayList<ConversationPatch>(pendingPatches).also {
                pendingPatches.clear()
            }
        }

        observedPatchBatchesForTest += 1
        var hadOlderUpdate = false
        for (patch in batch) {
            if (patch.change is Change.ItemsInserted) {
                observedItemsInsertedPatchesForTest += 1
                hadOlderUpdate = true
            } else if (patch.change is Change.OlderChanged) {
                hadOlderUpdate = true
            }
        }

        when (val result = PatchApplier.applyBatch(conversation, batch)) {
            is PatchResult.Applied -> {
                settlePendingSendsFromBatch(batch)
                if (hadOlderUpdate && loadingOlderConversationId == result.conversation.id) {
                    loadingOlderConversationId = null
                }
                // One frame can bring a reply and end it: each change is heard on its own.
                batch.filter { it.conversationId == result.conversation.id }.forEach { reveals.heard(it.change) }
                conversation = result.conversation
                pruneTaskStopState(result.conversation.id, result.conversation.tasks)
                if (editingQueuedId != null &&
                    result.conversation.queue.messages.none { it.id == editingQueuedId }
                ) {
                    editingQueuedId = null
                }
            }

            PatchResult.Ignored -> Unit
            PatchResult.Gap -> {
                val id = openConversationId
                val active = core
                if (id != null && batch.any { it.conversationId == id } && active != null) {
                    if (loadingOlderConversationId == id) {
                        loadingOlderConversationId = null
                    }
                    coreWorker.enqueue {
                        if (generation == coreGeneration) {
                            safeCore { active.openConversation(id) }
                        }
                    }
                }
            }
        }
    }

    private fun settlePendingSendsFromBatch(batch: List<ConversationPatch>) {
        if (pendingSends.isEmpty()) return
        for (patch in batch) {
            when (val change = patch.change) {
                is Change.ItemAdded -> settlePendingSendForItem(patch.conversationId, change.item)
                is Change.ItemsInserted -> {
                    for (item in change.items) {
                        settlePendingSendForItem(patch.conversationId, item)
                    }
                }
                else -> Unit
            }
        }
    }

    private fun settlePendingSendForItem(conversationId: String, item: uniffi.ortzi_core.Item) {
        val user = item.body as? ItemBody.User ?: return
        val voiceSec = user.voiceSeconds
        if (voiceSec != null) {
            val (nextPending, matched) = PendingSendList.settleMatchingVoice(
                items = pendingSends,
                conversationId = conversationId,
                voiceSeconds = voiceSec.toInt(),
            )
            if (matched != null) {
                pendingSends = nextPending
                settledItemIds += item.id
                val payload = matched.payload
                if (payload is PendingSendPayload.Voice) {
                    settledPendingVoiceFiles[matched.id] = payload.recordedFile
                }
            }
            return
        }
        if (user.files.isNotEmpty()) {
            val (nextPending, matched) = PendingSendList.settleMatchingFiles(
                items = pendingSends,
                conversationId = conversationId,
                fileNames = user.files.map { it.name },
            )
            if (matched != null) {
                pendingSends = nextPending
                settledItemIds += item.id
            }
        }
    }

    private fun handleConnectRoster(generation: Long, incoming: Roster) {
        if (generation != coreGeneration || !connectInProgress) return
        val conn = incoming.connection
        when (conn?.state) {
            null, ConnectionState.ONLINE -> {
                val gateway = pendingGateway ?: return
                val promoted = pendingCore ?: return
                val promotedListener = pendingListener
                credentialsStore.save(gateway)
                closeCoreQuietly(core)
                core = promoted
                activeListener = promotedListener
                pendingCore = null
                pendingListener = null
                pendingGateway = null
                resetSessionUi()
                connectState = connectState.connected()
                roster = incoming
                botsArrive = true
                sessionMode = SessionMode.Gateway(gateway.address)
                pauseIfAway()
                val pinsToSync = pinnedBots
                if (pinsToSync.isNotEmpty()) {
                    enqueueIntent { it.setPinnedBots(pinsToSync) }
                }
                syncPushForCore(afterSignIn = true)
                tryOpenPendingPushConversation()
            }

            ConnectionState.OFFLINE -> {
                coreGeneration += 1L
                closeCoreQuietly(pendingCore)
                pendingCore = null
                pendingListener = null
                pendingGateway = null
                connectState = connectState.failed(conn.message)
            }

            ConnectionState.CONNECTING, ConnectionState.RETURNING -> {
                connectState = connectState.withProgress(conn.message)
            }
        }
    }

    fun openSearch() {
        searchOpen = true
    }

    fun closeSearch() {
        searchOpen = false
    }

    fun openAllSessions(botId: String) {
        allSessions = AllSessions(botId)
    }

    fun closeAllSessions() {
        allSessions = null
    }

    fun search(query: String): SearchResults =
        core?.search(query)
            ?: SearchResults(emptyList(), emptyList(), emptyList(), emptyList(), emptyList(), emptyList(), emptyList())

    /** Looks for the chats in which it was said, for [said]. An empty query ends that. */
    fun searchMessages(query: String) = enqueueIntent { it.searchMessages(query) }

    /** Opens a chat at the newest message that holds the words, however far above it is. */
    fun openFound(row: FoundMessage) {
        openConversation(row.conversationId)
        val active = core ?: return
        val mine = Sought(row.conversationId, row.words)
        sought = mine
        coreWorker.enqueue {
            // It waits for the older pages, and what he does meanwhile must not wait for it.
            thread(name = "ortzi-find", isDaemon = true) {
                val found = try {
                    active.findOlder(mine.conversationId, mine.words)
                } catch (_: OrtziException) {
                    null
                }
                postMain {
                    if (sought === mine) sought = mine.copy(itemId = found)
                }
            }
        }
    }

    /** The view is at the message: it does not go there again. */
    fun soughtShown(itemId: String) {
        val now = sought ?: return
        if (now.itemId == itemId) sought = now.copy(shown = true)
    }

    fun marksOf(text: String, words: String): List<TextRange> =
        core?.findMarks(text, words).orEmpty()

    fun places(query: String): Places =
        core?.places(query) ?: Places(emptyList(), emptyList())

    /** The skills for a "/" at the start of [text]. The core says which, and when there is a list. */
    fun slash(text: String, conversationId: String? = null, botId: String? = null): SlashList =
        core?.slash(text, conversationId, botId) ?: SlashList(emptyList(), false, false)

    fun openDefaultDraft() {
        val target = DraftPlacePolicy.defaultPlace(places(""), roster) ?: return
        openDraft(target)
    }

    fun openModelSheet() {
        turnedDown = null
        showModelSheet = true
    }

    fun dismissModelRefusal() {
        turnedDown = null
    }

    fun closeModelSheet() {
        showModelSheet = false
    }

    /** The one sheet of the composer's name: model, effort and approvals. */
    fun openControls() {
        turnedDown = null
        showControlsSheet = true
    }

    fun closeControls() {
        showControlsSheet = false
    }

    fun selectApproval(approval: Approval) {
        turnedDown = null
        val convId = openConversationId
        if (convId != null) {
            enqueueIntent(onRefused = { turnedDown = it }) { it.setApproval(convId, approval) }
        } else {
            activeDraft = activeDraft?.approve(approval)
        }
    }

    fun models(
        query: String,
        botId: String? = null,
        conversationId: String? = null,
        all: Boolean = false,
    ): ModelList =
        // A draft has no conversation: the core lists its model when it is told which it holds.
        core?.models(query, botId, conversationId, all, activeDraft?.modelId)
            ?: ModelList(emptyList(), emptyList())

    fun selectModel(model: ModelOption) {
        showModelSheet = false
        turnedDown = null
        val convId = openConversationId
        if (convId != null) {
            enqueueIntent(onRefused = { turnedDown = it }) { it.setModel(convId, model.id) }
        } else {
            activeDraft = activeDraft?.let { DraftRefreshPolicy.pick(it, model) }
        }
    }

    fun selectEffort(effort: Effort) {
        turnedDown = null
        val convId = openConversationId
        if (convId != null) {
            enqueueIntent(onRefused = { turnedDown = it }) { it.setEffort(convId, effort) }
        } else if (activeDraft != null) {
            setDraftEffort(effort)
        }
    }

    /** His yes to the gateway's question on a change of the model. */
    fun confirmModel() {
        val convId = openConversationId ?: return
        turnedDown = null
        enqueueIntent(onRefused = { turnedDown = it }) { it.confirmModel(convId) }
    }

    fun keepModel(modelId: String, kept: Boolean) {
        turnedDown = null
        enqueueIntent(
            onSuccess = { modelRevision++ },
            onRefused = { turnedDown = it },
        ) { it.keepModel(modelId, kept) }
    }

    fun dismissSnackbar() {
        snackbar = null
    }

    fun archiveConversation(
        conversationId: String,
        title: String,
        onResult: (Boolean) -> Unit = {},
    ) {
        val active = core
        if (active == null) {
            onResult(false)
            return
        }
        val gen = coreGeneration
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            var refusedReason: String? = null
            val ok = try {
                active.archive(conversationId)
                true
            } catch (e: OrtziException.Refused) {
                refusedReason = e.reason
                false
            } catch (_: OrtziException) {
                false
            }
            postMain {
                if (gen != coreGeneration) return@postMain
                if (ok) {
                    showSnackbar(
                        label = "Archived",
                        title = title,
                        undoConversationId = conversationId,
                    )
                    onResult(true)
                } else {
                    if (refusedReason != null) {
                        showRefused(refusedReason)
                    }
                    onResult(false)
                }
            }
        }
    }

    fun undoArchive() {
        val id = snackbar?.undoConversationId ?: return
        snackbar = null
        enqueueIntent { it.restore(id) }
    }

    fun restoreSession(conversationId: String) {
        enqueueIntent { it.restore(conversationId) }
    }

    fun setSessionPinned(conversationId: String, pinned: Boolean) {
        enqueueIntent { it.setSessionPinned(conversationId, pinned) }
    }

    fun renameSession(conversationId: String, title: String) {
        enqueueIntent { it.renameSession(conversationId, title) }
    }

    fun toggleUnread(conversationId: String, currentlyUnread: Boolean) {
        enqueueIntent { active ->
            if (currentlyUnread) {
                active.markRead(conversationId)
            } else {
                active.markUnread(conversationId)
            }
        }
    }

    private fun showRefused(reason: String) {
        showSnackbar(
            label = reason,
            title = "",
            undoConversationId = null,
        )
    }

    private fun showSnackbar(label: String, title: String, undoConversationId: String?) {
        snackbarSeq += 1L
        snackbar = SnackbarNotice(
            id = snackbarSeq,
            label = label,
            title = title,
            undoConversationId = undoConversationId,
        )
    }

    fun openDraft(place: PlaceRef) {
        val active = core ?: return
        val fetched = try {
            active.draft(place)
        } catch (e: OrtziException.Refused) {
            showRefused(e.reason)
            return
        } catch (_: OrtziException) {
            return
        }
        val previous = openConversationId
        if (previous != null) {
            val gen = coreGeneration
            coreWorker.enqueue {
                if (gen == coreGeneration) {
                    safeCore { active.closeConversation(previous) }
                }
            }
        }
        discardVoiceRecording()
        forgetTrailAtHome()
        searchOpen = false
        closedForBackground = false
        editingQueuedId = null
        openConversationId = null
        conversation = null
        sought = null
        activeDraft = ActiveDraft(
            draft = fetched,
            modelId = fetched.composer.modelId,
            modelName = fetched.composer.modelName,
            effort = fetched.composer.effort,
            provider = fetched.composer.provider,
        )
        consumeShareInto(Formatting.draftPlaceKey(fetched.place.botId, fetched.place.projectId))
    }

    fun changeDraftPlace(place: PlaceRef) {
        val current = activeDraft
        if (current == null) {
            openDraft(place)
            return
        }
        val active = core ?: return
        val fetched = try {
            active.draft(place)
        } catch (e: OrtziException.Refused) {
            showRefused(e.reason)
            return
        } catch (_: OrtziException) {
            return
        }
        val oldKey = Formatting.draftPlaceKey(current.draft.place.botId, current.draft.place.projectId)
        val newKey = Formatting.draftPlaceKey(fetched.place.botId, fetched.place.projectId)
        if (oldKey != newKey) {
            discardVoiceRecording()
            val typed = draftFor(oldKey)
            drafts = drafts - oldKey + (newKey to typed)
            val oldFiles = attachedFiles[oldKey].orEmpty()
            attachedFiles = attachedFiles - oldKey
            val oldErr = attachmentErrors[oldKey]
            if (oldErr != null) {
                attachmentErrors = attachmentErrors - oldKey + (newKey to oldErr)
            }
            putOnMessage(newKey, oldFiles)
        }
        activeDraft = DraftRefreshPolicy.merge(current, fetched)
    }

    private fun refreshActiveDraft() {
        val current = activeDraft ?: return
        val active = core ?: return
        val placeRef = PlaceRef(
            botId = current.draft.place.botId,
            projectId = current.draft.place.projectId,
        )
        val fetched = try {
            active.draft(placeRef)
        } catch (_: OrtziException) {
            return
        }
        activeDraft = DraftRefreshPolicy.merge(current, fetched)
    }

    fun closeDraft() {
        if (activeDraft == null) return
        discardVoiceRecording()
        activeDraft = null
    }

    /** Back from a chat: to the chat he came from, else to the list that he left. */
    fun back() {
        val (target, rest) = BackTrail.pop(trail, openConversationId, ::exists)
        if (target == null) {
            closeConversation()
        } else {
            trail = rest
            openConversation(target)
        }
    }

    private fun exists(conversationId: String): Boolean =
        conversationId in unlisted || listed(conversationId)

    private fun listed(conversationId: String): Boolean =
        roster?.bots.orEmpty().any { bot ->
            bot.chat.conversationId == conversationId ||
                bot.projects.any { project ->
                    project.sessions.any { it.conversationId == conversationId }
                }
        }

    /** A move that starts at Home or at "See all" starts a new trail. */
    private fun forgetTrailAtHome() {
        if (openConversationId == null && activeDraft == null) trail = emptyList()
    }

    fun draftTextForPlace(place: Place): String =
        draftFor(Formatting.draftPlaceKey(place.botId, place.projectId))

    fun updateDraftForPlace(place: Place, text: String) {
        updateDraft(Formatting.draftPlaceKey(place.botId, place.projectId), text)
    }

    fun setDraftEffort(effort: Effort) {
        val current = activeDraft ?: return
        activeDraft = current.copy(
            effort = effort,
            effortPicked = true,
        )
    }

    fun sendDraft() {
        val active = core ?: return
        val current = activeDraft ?: return
        if (draftSending) return
        val place = current.draft.place
        val placeKey = Formatting.draftPlaceKey(place.botId, place.projectId)
        val text = draftFor(placeKey).trim()
        val files = attachedFilesFor(placeKey)
        if (text.isEmpty() && files.isEmpty()) return

        val placeRef = PlaceRef(botId = place.botId, projectId = place.projectId)
        val modelId = current.modelId.takeIf { it.isNotBlank() }
        val effort = current.effort
        val approval = current.approval

        if (files.isNotEmpty()) {
            drafts = drafts - placeKey
            attachedFiles = attachedFiles - placeKey
            attachmentErrors = attachmentErrors - placeKey
            val pending = PendingSend(
                id = "pf_${++pendingSendSeq}",
                target = VoiceTarget.Draft(placeKey),
                payload = PendingSendPayload.Files(text = text, files = files),
                status = PendingSendStatus.InFlight,
                draftPlace = placeRef,
                draftModelId = modelId,
                draftEffort = effort,
                draftApproval = approval,
            )
            pendingSends = pendingSends + pending
            dispatchPendingSend(active, pending)
            return
        }

        creatingSession = true
        draftSending = true
        val gen = coreGeneration
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            var refusedReason: String? = null
            val newId = try {
                active.createSession(
                    place = placeRef,
                    text = text,
                    modelId = modelId,
                    effort = effort,
                    approval = approval,
                )
            } catch (e: OrtziException.Refused) {
                refusedReason = e.reason
                null
            } catch (_: OrtziException) {
                null
            }
            val fetchedConversation = if (newId != null) {
                try {
                    active.conversation(newId)
                } catch (_: OrtziException) {
                    null
                }
            } else {
                null
            }
            postMain {
                if (gen != coreGeneration) return@postMain
                creatingSession = false
                draftSending = false
                if (newId != null) {
                    drafts = drafts - placeKey
                    val stillOnDraft = activeDraft?.let {
                        Formatting.draftPlaceKey(it.draft.place.botId, it.draft.place.projectId) == placeKey
                    } == true
                    if (stillOnDraft) {
                        activeDraft = null
                        searchOpen = false
                        closedForBackground = false
                        editingQueuedId = null
                        openConversationId = newId
                        if (conversation?.id != newId && fetchedConversation != null) {
                            conversation = fetchedConversation
                        }
                    }
                    ensureProjectVisible(place.botId, place.projectId)
                } else if (refusedReason != null) {
                    showRefused(refusedReason)
                }
            }
        }
    }

    fun openConversation(conversationId: String) {
        val active = core ?: return
        val previous = openConversationId
        discardVoiceRecording()
        forgetTrailAtHome()
        if (roster != null && !listed(conversationId)) unlisted.add(conversationId)
        clearPendingPatches()
        loadingOlderConversationId = null
        searchOpen = false
        activeDraft = null
        closedForBackground = false
        editingQueuedId = null
        openConversationId = conversationId
        conversation = null
        viewed = null
        sought = null
        consumeShareInto(conversationId)
        if (snackbar?.undoConversationId == null) {
            snackbar = null
        }
        val gen = coreGeneration
        pushWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            PushNotifications.clearConversation(appContext, conversationId)
            safeCore { active.reportOpen(conversationId) }
        }
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            if (previous != null && previous != conversationId) {
                safeCore { active.closeConversation(previous) }
            }
            var refusedReason: String? = null
            val ok = try {
                active.openConversation(conversationId)
                true
            } catch (e: OrtziException.Refused) {
                refusedReason = e.reason
                false
            } catch (_: OrtziException) {
                false
            }
            if (!ok) {
                postMain {
                    if (gen != coreGeneration) return@postMain
                    if (openConversationId == conversationId) {
                        openConversationId = null
                    }
                    if (refusedReason != null) {
                        showRefused(refusedReason)
                    }
                }
            }
        }
    }

    /** He wants a picture that is not here: one of the web, or one that did not come. */
    fun showPicture(conversationId: String, itemId: String, fileId: String) =
        enqueueIntent { it.showPicture(conversationId, itemId, fileId) }

    internal fun useFileHostForTest(host: FileHost) {
        files.close()
        files = ChatFiles(host) { core }
    }

    /**
     * A chat that he asked for has left the lists before it came. It may be archived, and then it
     * still comes. A gateway can also be without it, when the list that showed it was the one kept
     * from the last run: then he is not left waiting for it.
     */
    private fun leaveIfGone(conversationId: String) {
        val active = core ?: return
        val gen = coreGeneration
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            try {
                active.openConversation(conversationId)
            } catch (_: OrtziException.NotFound) {
                postMain {
                    if (gen == coreGeneration && openConversationId == conversationId) closeConversation()
                }
            } catch (_: OrtziException) {
            }
        }
    }

    fun loadOlder(conversationId: String) {
        val active = core ?: return
        val conv = conversation ?: return
        if (conv.id != conversationId || !conv.hasOlder) return
        if (loadingOlderConversationId == conversationId) return
        loadingOlderConversationId = conversationId
        loadOlderCallCountForTest += 1
        val gen = coreGeneration
        val gate = loadOlderGateForTest
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            gate?.invoke()
            val ok = try {
                active.loadOlder(conversationId)
                true
            } catch (_: OrtziException) {
                false
            }
            if (!ok) {
                postMain {
                    if (gen == coreGeneration && loadingOlderConversationId == conversationId) {
                        loadingOlderConversationId = null
                    }
                }
            }
        }
    }

    fun closeConversation() {
        val current = openConversationId ?: return
        discardVoiceRecording()
        clearPendingPatches()
        trail = emptyList()
        loadingOlderConversationId = null
        editingQueuedId = null
        openConversationId = null
        conversation = null
        viewed = null
        sought = null
        closedForBackground = false
        if (snackbar?.undoConversationId == null) {
            snackbar = null
        }
        val active = core ?: return
        val gen = coreGeneration
        pushWorker.enqueue {
            if (gen == coreGeneration) safeCore { active.reportOpen(null) }
        }
        coreWorker.enqueue {
            if (gen == coreGeneration) {
                safeCore { active.closeConversation(current) }
            }
        }
    }

    /** He is back, or the network is: the core makes sure of its connection. */
    private fun wake() = enqueueIntent { it.wake() }

    /** He presses "Retry" on the offline strip: the core tries at once. */
    fun retryConnection() = enqueueIntent { it.retryConnection() }

    /** He opens the tally: the core reads the quota anew when it is time to. */
    fun refreshQuota() = enqueueIntent { it.refreshQuota() }

    fun onBackground() {
        away = true
        network.stop()
        pauseVoiceRecording()
        closeForBackground()
        // Last: what is queued for the core before it goes out as usual.
        pauseIfAway()
    }

    private fun closeForBackground() {
        val current = openConversationId ?: return
        val active = core ?: return
        if (!closedForBackground) {
            closedForBackground = true
            val gen = coreGeneration
            coreWorker.enqueue {
                if (gen == coreGeneration) {
                    safeCore { active.closeConversation(current) }
                }
            }
        }
    }

    /** While the app is away the core makes no call of its own, also a core that is made then. */
    private fun pauseIfAway() {
        if (away) enqueueIntent { it.pause() }
    }

    fun onForeground() {
        away = false
        refreshCanInstallUpdates()
        // It makes sure of the connection as `wake` does.
        enqueueIntent { it.resume() }
        network.start()
        if (closedForBackground) {
            closedForBackground = false
            val current = openConversationId ?: return
            val active = core ?: return
            val gen = coreGeneration
            coreWorker.enqueue {
                if (gen == coreGeneration) {
                    safeCore { active.openConversation(current) }
                }
            }
        }
    }

    fun toggleBot(botId: String, open: Boolean? = null) {
        val want = open ?: (botId !in openBots)
        openBots = if (want) openBots + botId else openBots - botId
        saveSet(KEY_OPEN_BOTS, openBots)
    }

    fun togglePinBot(botId: String) {
        val next = PinnedBotsPolicy.toggle(pinnedBots, botId)
        pinnedBots = next
        saveOrderedList(KEY_PINNED_BOTS, next)
        enqueueIntent { it.setPinnedBots(next) }
    }

    fun toggleProjectCollapsed(botId: String, projectId: String?) {
        val key = Formatting.projectKey(botId, projectId)
        collapsedProjects = if (key in collapsedProjects) {
            collapsedProjects - key
        } else {
            collapsedProjects + key
        }
        saveSet(KEY_COLLAPSED_PROJECTS, collapsedProjects)
    }

    fun isProjectCollapsed(botId: String, projectId: String?): Boolean =
        Formatting.projectKey(botId, projectId) in collapsedProjects

    fun draftFor(conversationId: String): String = drafts[conversationId].orEmpty()

    fun updateDraft(conversationId: String, text: String) {
        drafts = drafts + (conversationId to text)
    }

    fun beginEditQueued(conversationId: String, messageId: String, text: String) {
        editingQueuedId = messageId
        updateDraft(conversationId, text)
    }

    fun cancelEditQueued(conversationId: String) {
        editingQueuedId = null
        updateDraft(conversationId, "")
    }

    fun attachedFilesFor(targetKey: String): List<PickedAttachment> =
        attachedFiles[targetKey].orEmpty()

    fun attachedFilesForPlace(place: Place): List<PickedAttachment> =
        attachedFilesFor(Formatting.draftPlaceKey(place.botId, place.projectId))

    fun attachmentErrorFor(targetKey: String): String? = attachmentErrors[targetKey]

    fun attachmentErrorForPlace(place: Place): String? =
        attachmentErrorFor(Formatting.draftPlaceKey(place.botId, place.projectId))

    fun attachUrisForConversation(conversationId: String, uriStrings: List<String>) {
        attachUris(conversationId, uriStrings, PickSource.FILES)
    }

    /** [targetKey] is a conversation, or the place of a new session. */
    fun attachUris(targetKey: String, uriStrings: List<String>, source: PickSource) {
        addPickedUris(targetKey, uriStrings, source)
    }

    /** One quiet line in the composer of [targetKey]. */
    fun sayAtComposer(targetKey: String, line: String) {
        attachmentErrors = attachmentErrors + (targetKey to line)
    }

    /** Every way onto a message comes through here: it never holds more than the core lets it. */
    private fun putOnMessage(targetKey: String, files: List<PickedAttachment>) {
        if (files.isEmpty()) return
        val held = attachedFiles[targetKey].orEmpty()
        val fitting = fitFiles(held.map { it.asSent() }, files.map { it.asSent() })
        // A photo is judged as it will be sent: it is written anew only where that decides.
        if ((held + files).any { it.sentSizeUnknown }) {
            fun ifSmall(file: PickedAttachment) = if (file.sentSizeUnknown) file.asSent(0L) else file.asSent()
            if (fitFiles(held.map(::ifSmall), files.map(::ifSmall)).taken != fitting.taken) {
                measureThenPut(targetKey, files)
                return
            }
        }
        val taken = files.filterIndexed { index, _ -> fitting.taken[index] }
        if (taken.isNotEmpty()) attachedFiles = attachedFiles + (targetKey to held + taken)
        fitting.refusal?.let { sayAtComposer(targetKey, it) }
    }

    private fun measureThenPut(targetKey: String, files: List<PickedAttachment>) {
        val reader = attachmentReader
        val gen = coreGeneration
        val unknown = (attachedFiles[targetKey].orEmpty() + files).filter { it.sentSizeUnknown }
        voiceWorker.enqueue {
            val sizes = unknown.associate { file ->
                val sent = (reader.read(file) as? AttachmentReadResult.Ready)?.bytes?.size?.toLong()
                file.id to (sent ?: file.sizeBytes ?: 0L)
            }
            postMain {
                if (gen != coreGeneration) return@postMain
                fun measured(file: PickedAttachment) = sizes[file.id]?.let { file.copy(sentBytes = it) } ?: file
                attachedFiles[targetKey]?.let { held ->
                    attachedFiles = attachedFiles + (targetKey to held.map(::measured))
                }
                putOnMessage(targetKey, files.map(::measured))
            }
        }
    }

    /** A press that would add to a full message says why it does not. */
    fun sayFull(targetKey: String) {
        val oneMore = listOf(FileSize("", "", 0uL))
        fitFiles(attachedFilesFor(targetKey).map { it.asSent() }, oneMore).refusal
            ?.let { sayAtComposer(targetKey, it) }
    }

    /** Its words go after what is typed there, on a line of their own. */
    private fun appendToDraft(targetKey: String, text: String) {
        if (text.isEmpty()) return
        val typed = draftFor(targetKey)
        updateDraft(targetKey, if (typed.isEmpty()) text else "$typed\n$text")
    }

    private fun intoComposer(targetKey: String, text: String, files: List<PickedAttachment>) {
        putOnMessage(targetKey, files.map { it.copy(id = "att_${++attachmentSeq}") })
        appendToDraft(targetKey, text)
    }

    /** A message that did not go, which the core holds in its bubble, goes again. */
    fun sendAgain(conversationId: String, itemId: String) {
        scrollToBottomNonce += 1L
        enqueueIntent { it.retry(conversationId, itemId) }
    }

    fun discardUnsent(conversationId: String, itemId: String) {
        enqueueIntent { it.discard(conversationId, itemId) }
    }

    /** "Edit": its words and files go back into the composer, unless the files would be too many. */
    fun editUnsent(conversationId: String, itemId: String) {
        val inComposer = attachedFilesFor(conversationId).size.toUInt()
        var back: Pair<String, List<PickedAttachment>>? = null
        enqueueIntent(
            onSuccess = { back?.let { (text, files) -> intoComposer(conversationId, text, files) } },
        ) { current ->
            val taken = current.takeBack(conversationId, itemId, inComposer)
            back = taken.text to taken.files.map(::pickedFrom)
        }
    }

    /** "Edit" of a message that the app still holds. */
    fun editPendingSend(pendingId: String) {
        val item = pendingSends.firstOrNull { it.id == pendingId } ?: return
        val payload = item.payload as? PendingSendPayload.Files ?: return
        val targetKey = when (val target = item.target) {
            is VoiceTarget.Conversation -> target.conversationId
            is VoiceTarget.Draft -> target.placeKey
        }
        // What was read of the files for the send is what the composer holds again.
        val files = payload.encoded?.let { sent -> payload.files.zip(sent) { file, read -> file.copy(held = read) } }
            ?: payload.files
        val there = attachedFilesFor(targetKey).map { it.asSent() }
        val refusal = fitFiles(there, files.map { it.asSent() }).refusal
        if (refusal != null) {
            showRefused(refusal)
            return
        }
        pendingSends = PendingSendList.removeById(pendingSends, pendingId).first
        intoComposer(targetKey, payload.text, files)
    }

    fun removeAttachedFile(targetKey: String, attachmentId: String) {
        val remaining = attachedFiles[targetKey].orEmpty().filterNot { it.id == attachmentId }
        attachedFiles = if (remaining.isEmpty()) {
            attachedFiles - targetKey
        } else {
            attachedFiles + (targetKey to remaining)
        }
        attachmentErrors = attachmentErrors - targetKey
    }

    fun removeAttachedFileForPlace(place: Place, attachmentId: String) {
        removeAttachedFile(Formatting.draftPlaceKey(place.botId, place.projectId), attachmentId)
    }

    fun receiveShare(uriStrings: List<String>, text: String?) {
        if (uriStrings.isEmpty() && text == null) return
        if (openConversationId != null) {
            closeConversation()
        }
        if (activeDraft != null) {
            discardVoiceRecording()
            activeDraft = null
        }
        searchOpen = false
        closeAllSessions()
        showModelSheet = false
        showControlsSheet = false
        discardShare()
        if (uriStrings.isEmpty()) {
            sharedIncomingText = text
            return
        }

        val generation = shareGeneration
        val reader = attachmentReader
        voiceWorker.enqueue {
            val accepted = ArrayList<PickedAttachment>(uriStrings.size)
            var firstError: String? = null
            for (uri in uriStrings) {
                val id = "att_${++attachmentSeq}"
                when (val outcome = AttachmentValidator.inspectAndAccept(reader, uri, id)) {
                    is AttachmentInspectOutcome.Accepted -> accepted.add(outcome.file)
                    is AttachmentInspectOutcome.Refused -> {
                        if (firstError == null) firstError = outcome.message
                    }
                }
            }
            postMain {
                if (generation != shareGeneration) return@postMain
                sharedIncomingFiles = accepted
                sharedIncomingError = firstError
                sharedIncomingText = text
            }
        }
    }

    fun discardShare() {
        shareGeneration += 1L
        sharedIncomingFiles = emptyList()
        sharedIncomingError = null
        sharedIncomingText = null
    }

    private fun consumeShareInto(targetKey: String) {
        val incoming = sharedIncomingFiles
        val incomingErr = sharedIncomingError
        val incomingText = sharedIncomingText
        if (incoming.isEmpty() && incomingErr == null && incomingText == null) return
        if (incomingErr != null) {
            attachmentErrors = attachmentErrors + (targetKey to incomingErr)
        }
        putOnMessage(targetKey, incoming)
        incomingText?.let { appendToDraft(targetKey, it) }
        discardShare()
    }

    private fun addPickedUris(targetKey: String, uriStrings: List<String>, source: PickSource) {
        if (uriStrings.isEmpty()) return
        attachmentErrors = attachmentErrors - targetKey
        val reader = attachmentReader
        val gen = coreGeneration
        voiceWorker.enqueue {
            val accepted = ArrayList<PickedAttachment>(uriStrings.size)
            var firstError: String? = null
            for (uri in uriStrings) {
                val id = "att_${++attachmentSeq}"
                when (val outcome = AttachmentValidator.inspectAndAccept(reader, uri, id)) {
                    is AttachmentInspectOutcome.Accepted -> accepted.add(outcome.file.copy(source = source))
                    is AttachmentInspectOutcome.Refused -> {
                        if (firstError == null) firstError = outcome.message
                    }
                }
            }
            postMain {
                if (gen != coreGeneration) return@postMain
                putOnMessage(targetKey, accepted)
                if (firstError != null) {
                    attachmentErrors = attachmentErrors + (targetKey to firstError)
                }
            }
        }
    }

    fun submitComposer(conversationId: String) {
        val active = core ?: return
        val rawText = draftFor(conversationId)
        val text = rawText.trim()
        val files = attachedFilesFor(conversationId)
        val editingId = editingQueuedId
        if (editingId != null) {
            editingQueuedId = null
            updateDraft(conversationId, "")
            enqueueIntent(
                onRefused = { reason ->
                    showRefused(reason)
                    if (editingQueuedId == null) {
                        editingQueuedId = editingId
                        restoreDraftText(conversationId, rawText)
                    }
                },
            ) { current ->
                if (text.isEmpty()) {
                    current.removeQueued(conversationId, editingId)
                } else {
                    current.editQueued(conversationId, editingId, text)
                }
            }
            return
        }
        if (files.isNotEmpty()) {
            drafts = drafts - conversationId
            attachedFiles = attachedFiles - conversationId
            attachmentErrors = attachmentErrors - conversationId
            val pending = PendingSend(
                id = "pf_${++pendingSendSeq}",
                target = VoiceTarget.Conversation(conversationId),
                payload = PendingSendPayload.Files(text = text, files = files),
                status = PendingSendStatus.InFlight,
            )
            pendingSends = pendingSends + pending
            scrollToBottomNonce += 1L
            dispatchPendingSend(active, pending)
            return
        }
        val conv = conversation
        val steering = conv?.request == null && conv?.composer?.turnRunning == true
        if (text.isEmpty()) {
            if (steering) {
                enqueueIntent { it.stop(conversationId) }
            }
            return
        }
        updateDraft(conversationId, "")
        scrollToBottomNonce += 1L
        enqueueIntent(
            onRefused = { reason ->
                showRefused(reason)
                restoreDraftText(conversationId, rawText)
            },
        ) { it.send(conversationId, text) }
    }

    fun queueComposer(conversationId: String) {
        if (core == null) return
        val rawText = draftFor(conversationId)
        val text = rawText.trim()
        if (text.isEmpty()) return
        editingQueuedId = null
        updateDraft(conversationId, "")
        enqueueIntent(
            onRefused = { reason ->
                showRefused(reason)
                restoreDraftText(conversationId, rawText)
            },
        ) { it.queue(conversationId, text) }
    }

    fun removeQueued(conversationId: String, messageId: String) {
        if (core == null) return
        enqueueIntent(
            onSuccess = {
                if (editingQueuedId == messageId) {
                    editingQueuedId = null
                    updateDraft(conversationId, "")
                }
            },
        ) { it.removeQueued(conversationId, messageId) }
    }

    fun isTaskStopping(conversationId: String, taskId: String): Boolean =
        taskStopKey(conversationId, taskId) in stoppingTaskKeys

    fun taskStopError(conversationId: String, taskId: String): String? =
        taskStopErrors[taskStopKey(conversationId, taskId)]

    fun stopTask(conversationId: String, taskId: String) {
        val active = core ?: return
        val key = taskStopKey(conversationId, taskId)
        if (key in stoppingTaskKeys) return
        stoppingTaskKeys = stoppingTaskKeys + key
        taskStopErrors = taskStopErrors - key
        val gen = coreGeneration
        val gate = stopTaskGateForTest
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            gate?.invoke()
            var refusedReason: String? = null
            val ok = try {
                active.stopTask(conversationId, taskId)
                true
            } catch (e: OrtziException) {
                refusedReason = exceptionMessage(e)
                false
            }
            postMain {
                if (gen != coreGeneration) return@postMain
                if (!ok) {
                    stoppingTaskKeys = stoppingTaskKeys - key
                    taskStopErrors = taskStopErrors + (key to (refusedReason ?: "Could not stop task"))
                } else {
                    val stillPresent = conversation?.takeIf { it.id == conversationId }
                        ?.tasks?.any { it.id == taskId } == true
                    if (!stillPresent) {
                        stoppingTaskKeys = stoppingTaskKeys - key
                    }
                }
            }
        }
    }

    private fun pruneTaskStopState(conversationId: String, tasks: List<uniffi.ortzi_core.Task>) {
        val prefix = "$conversationId:"
        val activeKeys = tasks.mapTo(HashSet(tasks.size)) { taskStopKey(conversationId, it.id) }
        if (stoppingTaskKeys.any { it.startsWith(prefix) && it !in activeKeys }) {
            stoppingTaskKeys = stoppingTaskKeys.filterTo(LinkedHashSet()) {
                !it.startsWith(prefix) || it in activeKeys
            }
        }
        if (taskStopErrors.keys.any { it.startsWith(prefix) && it !in activeKeys }) {
            taskStopErrors = taskStopErrors.filterKeys {
                !it.startsWith(prefix) || it in activeKeys
            }
        }
    }

    private fun taskStopKey(conversationId: String, taskId: String): String =
        "$conversationId:$taskId"

    fun resumeQueue(conversationId: String) {
        if (core == null) return
        enqueueIntent(
            onSuccess = {
                scrollToBottomNonce += 1L
            },
        ) { it.resumeQueue(conversationId) }
    }

    fun answerApproval(conversationId: String, requestId: String, decision: ApprovalDecision) {
        enqueueIntent { it.answerApproval(conversationId, requestId, decision) }
    }

    fun answerQuestion(conversationId: String, requestId: String, answer: String): Boolean {
        if (core == null) return false
        val trimmed = answer.trim()
        if (trimmed.isEmpty()) return false
        enqueueIntent { it.answerQuestion(conversationId, requestId, trimmed) }
        return true
    }

    fun answerChoices(conversationId: String, requestId: String, choices: List<String>) {
        enqueueIntent { it.answerChoices(conversationId, requestId, choices) }
    }

    /** The value goes to the core as he typed it. It is not kept here. */
    fun answerSecret(conversationId: String, requestId: String, value: String) {
        enqueueIntent { it.answerSecret(conversationId, requestId, value) }
    }

    fun answerLogin(conversationId: String, requestId: String, identifier: String, password: String) {
        enqueueIntent { it.answerLogin(conversationId, requestId, identifier, password) }
    }

    /** Sends the values of a connection card directly to the core. Nothing is kept here. */
    fun answerConnection(conversationId: String, requestId: String, values: Map<String, String>) {
        enqueueIntent { it.answerConnection(conversationId, requestId, values) }
    }

    /** The core holds it, so the card is still folded when he comes back to the chat. */
    fun foldRequest(conversationId: String, requestId: String, folded: Boolean) {
        enqueueIntent { it.foldRequest(conversationId, requestId, folded) }
    }

    fun skipRequest(conversationId: String, requestId: String) {
        enqueueIntent { it.skipRequest(conversationId, requestId) }
    }

    private fun restoreDraftText(conversationId: String, previousText: String) {
        val current = draftFor(conversationId)
        val restored = if (current.isEmpty()) previousText else "$previousText\n$current"
        updateDraft(conversationId, restored)
    }

    fun hasRecordAudioPermission(): Boolean = voicePermissionChecker()

    fun onVoicePermissionDenied() {
        showRefused(VoiceNoteDefaults.PERMISSION_DENIED_MESSAGE)
    }

    /** True when the microphone really records. */
    fun startVoiceRecordingForConversation(conversationId: String): Boolean =
        startVoiceRecording(VoiceTarget.Conversation(conversationId))

    fun startVoiceRecordingForDraft(place: Place): Boolean = startVoiceRecording(
        VoiceTarget.Draft(Formatting.draftPlaceKey(place.botId, place.projectId)),
    )

    private fun startVoiceRecording(target: VoiceTarget): Boolean {
        val token = ++voicePollToken
        return when (val result = voiceController.start(target)) {
            VoiceStartResult.Started -> {
                voiceRecording = voiceController.state
                scheduleVoiceLevelPoll(token)
                true
            }

            is VoiceStartResult.Failed -> {
                voiceRecording = voiceController.state
                showRefused(result.message)
                false
            }
        }
    }

    private fun scheduleVoiceLevelPoll(token: Long) {
        mainHandler.postDelayed(
            {
                if (token != voicePollToken) return@postDelayed
                val session = voiceController.activeSessionForPoll() ?: return@postDelayed
                voiceLevelWorker.enqueue {
                    if (token != voicePollToken) return@enqueue
                    val level = try {
                        session.pollAmplitude()
                    } catch (_: Throwable) {
                        0f
                    }
                    postMain {
                        if (token != voicePollToken) return@postMain
                        val running = voiceController.recordSample(level)
                        voiceRecording = voiceController.state
                        if (running) {
                            scheduleVoiceLevelPoll(token)
                        }
                    }
                }
            },
            VoiceNoteDefaults.SAMPLE_INTERVAL_MS,
        )
    }

    /** Stops the microphone and keeps the note, when the recording bar is no longer on screen. */
    fun pauseVoiceRecording() {
        voicePollToken += 1L
        voiceController.pauseToStopped()
        voiceRecording = voiceController.state
    }

    fun discardVoiceRecording() {
        voicePollToken += 1L
        voiceController.discard()
        voiceRecording = null
    }

    /** For Settings in debug builds: where the level of the last recording got to. */
    val lastRecordingLine: String?
        get() = if (BuildConfig.DEBUG) {
            voiceController.lastRecording?.line() ?: "Last recording: none yet"
        } else {
            null
        }

    fun pendingSendsForConversation(conversationId: String): List<PendingSend> =
        pendingSends.filter { it.target == VoiceTarget.Conversation(conversationId) }

    fun pendingSendsForDraft(placeKey: String): List<PendingSend> =
        pendingSends.filter { it.target == VoiceTarget.Draft(placeKey) }

    fun sendVoiceRecording() {
        val active = core ?: return
        voicePollToken += 1L
        val taken = when (val result = voiceController.takeForSend()) {
            is VoiceTakeForSendResult.Ready -> {
                voiceRecording = null
                result
            }

            is VoiceTakeForSendResult.Failed -> {
                voiceRecording = voiceController.state
                showRefused(result.message)
                return
            }
        }

        val id = "pv_${++pendingSendSeq}"
        val payload = PendingSendPayload.Voice(
            seconds = taken.seconds,
            voiceNote = taken.voiceNote,
            recordedFile = taken.recordedFile,
        )
        when (val target = taken.target) {
            is VoiceTarget.Conversation -> {
                drafts = drafts - target.conversationId
                val item = PendingSend(
                    id = id,
                    target = target,
                    payload = payload,
                    status = PendingSendStatus.InFlight,
                )
                pendingSends = pendingSends + item
                scrollToBottomNonce += 1L
                dispatchPendingSend(active, item)
            }

            is VoiceTarget.Draft -> {
                val current = activeDraft
                if (current == null) {
                    taken.recordedFile.delete()
                    return
                }
                val place = current.draft.place
                val placeRef = PlaceRef(botId = place.botId, projectId = place.projectId)
                drafts = drafts - target.placeKey
                val item = PendingSend(
                    id = id,
                    target = target,
                    payload = payload,
                    status = PendingSendStatus.InFlight,
                    draftPlace = placeRef,
                    draftModelId = current.modelId.takeIf { it.isNotBlank() },
                    draftEffort = current.effort,
                    draftApproval = current.approval,
                )
                pendingSends = pendingSends + item
                dispatchPendingSend(active, item)
            }
        }
    }

    fun retryPendingSend(pendingId: String) {
        val active = core ?: return
        val existing = pendingSends.firstOrNull { it.id == pendingId } ?: return
        if (existing.status !is PendingSendStatus.Failed) return
        val updated = existing.copy(status = PendingSendStatus.InFlight)
        pendingSends = PendingSendList.markInFlight(pendingSends, pendingId)
        dispatchPendingSend(active, updated)
    }

    fun discardPendingSend(pendingId: String) {
        val (next, removed) = PendingSendList.removeById(pendingSends, pendingId)
        pendingSends = next
        val payload = removed?.payload
        if (payload is PendingSendPayload.Voice) {
            payload.recordedFile.delete()
        }
        settledPendingVoiceFiles.remove(pendingId)?.delete()
    }

    private fun clearPendingSends() {
        for (item in pendingSends) {
            val payload = item.payload
            if (payload is PendingSendPayload.Voice) {
                payload.recordedFile.delete()
            }
        }
        for (file in settledPendingVoiceFiles.values) {
            file.delete()
        }
        settledPendingVoiceFiles.clear()
        pendingSends = emptyList()
    }

    /** The row of a sent picture finds its thumbnail by the name and size that it goes up with. */
    private fun keepSentPictures(item: PendingSend) {
        (item.payload as? PendingSendPayload.Files)?.files?.forEach { file ->
            file.thumbnail?.let { sentPictures.put(sentKey(file.name, file.sizeBytes), it) }
        }
    }

    private fun dispatchPendingSend(active: CoreClient, item: PendingSend) {
        keepSentPictures(item)
        val gen = coreGeneration
        val gate = voiceSendGateForTest
        val reader = attachmentReader

        fun cleanupVoice() {
            val payload = item.payload
            if (payload is PendingSendPayload.Voice) {
                payload.recordedFile.delete()
            }
        }

        fun resolvePayload(): Pair<String, Pair<VoiceNote?, List<Attachment>>>? {
            return when (val payload = item.payload) {
                is PendingSendPayload.Voice -> "" to (payload.voiceNote to emptyList())
                is PendingSendPayload.Files -> {
                    val encoded = payload.encoded ?: run {
                        val read = AttachmentValidator.readAndEncodeAll(reader, payload.files)
                        val bytes = read.getOrElse { err ->
                            val reason = err.message ?: "Could not read attached file."
                            postMain {
                                if (gen == coreGeneration && pendingSends.any { it.id == item.id }) {
                                    pendingSends = PendingSendList.markFailed(pendingSends, item.id, reason)
                                }
                            }
                            return null
                        }
                        postMain {
                            if (gen == coreGeneration) {
                                pendingSends = PendingSendList.withEncodedAttachments(pendingSends, item.id, bytes)
                                // A converted picture has another name and size now.
                                pendingSends.find { it.id == item.id }?.let(::keepSentPictures)
                            }
                        }
                        bytes
                    }
                    payload.text to (null to encoded)
                }
            }
        }

        val defaultError = when (item.payload) {
            is PendingSendPayload.Voice -> "Could not transcribe voice note."
            is PendingSendPayload.Files -> "Could not send attached files."
        }

        when (val target = item.target) {
            is VoiceTarget.Conversation -> {
                val convId = target.conversationId
                voiceWorker.enqueue {
                    if (gen != coreGeneration) {
                        cleanupVoice()
                        return@enqueue
                    }
                    gate?.invoke()
                    val resolved = resolvePayload() ?: return@enqueue
                    val (text, media) = resolved
                    val (voiceNote, attachments) = media
                    var refusedReason: String? = null
                    val ok = try {
                        active.send(
                            conversationId = convId,
                            text = text,
                            voice = voiceNote,
                            attachments = attachments,
                        )
                        true
                    } catch (e: OrtziException) {
                        refusedReason = exceptionMessage(e)
                        false
                    }
                    postMain {
                        if (gen != coreGeneration) {
                            cleanupVoice()
                            return@postMain
                        }
                        val preSettled = settledPendingVoiceFiles.remove(item.id)
                        if (ok) {
                            val (next, removed) = PendingSendList.removeById(pendingSends, item.id)
                            pendingSends = next
                            val removedVoice = (removed?.payload as? PendingSendPayload.Voice)?.recordedFile
                            val itemVoice = (item.payload as? PendingSendPayload.Voice)?.recordedFile
                            (removedVoice ?: preSettled ?: itemVoice)?.delete()
                        } else {
                            if (pendingSends.any { it.id == item.id }) {
                                pendingSends = PendingSendList.markFailed(
                                    pendingSends,
                                    item.id,
                                    refusedReason ?: defaultError,
                                )
                            } else {
                                val itemVoice = (item.payload as? PendingSendPayload.Voice)?.recordedFile
                                (preSettled ?: itemVoice)?.delete()
                            }
                        }
                    }
                }
            }

            is VoiceTarget.Draft -> {
                val placeRef = item.draftPlace ?: return
                creatingSession = true
                voiceWorker.enqueue {
                    if (gen != coreGeneration) {
                        cleanupVoice()
                        return@enqueue
                    }
                    gate?.invoke()
                    val resolved = resolvePayload()
                    if (resolved == null) {
                        postMain {
                            if (gen == coreGeneration) creatingSession = false
                        }
                        return@enqueue
                    }
                    val (text, media) = resolved
                    val (voiceNote, attachments) = media
                    var refusedReason: String? = null
                    val newId = try {
                        active.createSession(
                            place = placeRef,
                            text = text,
                            modelId = item.draftModelId,
                            effort = item.draftEffort,
                            voice = voiceNote,
                            attachments = attachments,
                            approval = item.draftApproval,
                        )
                    } catch (e: OrtziException) {
                        refusedReason = exceptionMessage(e)
                        null
                    }
                    val fetchedConversation = if (newId != null) {
                        try {
                            active.conversation(newId)
                        } catch (_: OrtziException) {
                            null
                        }
                    } else {
                        null
                    }
                    postMain {
                        if (gen != coreGeneration) {
                            creatingSession = false
                            cleanupVoice()
                            return@postMain
                        }
                        creatingSession = false
                        if (newId != null) {
                            val (next, removed) = PendingSendList.removeById(pendingSends, item.id)
                            pendingSends = next
                            val removedVoice = (removed?.payload as? PendingSendPayload.Voice)?.recordedFile
                            val itemVoice = (item.payload as? PendingSendPayload.Voice)?.recordedFile
                            (removedVoice ?: itemVoice)?.delete()
                            drafts = drafts - target.placeKey
                            val stillOnDraft = activeDraft?.let {
                                Formatting.draftPlaceKey(it.draft.place.botId, it.draft.place.projectId) == target.placeKey
                            } == true
                            if (stillOnDraft) {
                                activeDraft = null
                                searchOpen = false
                                closedForBackground = false
                                editingQueuedId = null
                                openConversationId = newId
                                if (conversation?.id != newId && fetchedConversation != null) {
                                    conversation = fetchedConversation
                                }
                                ensureProjectVisible(placeRef.botId, placeRef.projectId)
                            }
                        } else {
                            if (pendingSends.any { it.id == item.id }) {
                                pendingSends = PendingSendList.markFailed(
                                    pendingSends,
                                    item.id,
                                    refusedReason ?: defaultError,
                                )
                            } else {
                                cleanupVoice()
                            }
                        }
                    }
                }
            }
        }
    }

    internal fun setAttachmentReaderForTest(reader: AttachmentReader) {
        attachmentReader = reader
    }

    private fun initializeUpdatesOnStartup() {
        val currentVersion = installedVersionName
        val gen = updateGeneration
        updateWorker.enqueue {
            if (gen != updateGeneration) return@enqueue
            val bundled = loadBundledChangelog()
            val lastSeen = prefs.getString(KEY_LAST_SEEN_VERSION, null)
            val toShow = UpdatePolicy.whatsNewAfterUpdate(
                lastSeenVersionName = lastSeen,
                currentVersionName = currentVersion,
                bundledReleases = bundled,
            )
            if (lastSeen != currentVersion) {
                prefs.edit().putString(KEY_LAST_SEEN_VERSION, currentVersion).apply()
            }
            val canInstall = try {
                updateInstaller.canRequestPackageInstalls()
            } catch (_: Throwable) {
                true
            }
            postMain {
                if (gen != updateGeneration) return@postMain
                canInstallUpdates = canInstall
                if (toShow != null) {
                    whatsNewReleases = toShow
                }
            }
            if (selfUpdateEnabled) {
                runUpdateCheckOnWorker(userInitiated = false, expectedGen = gen)
            }
        }
    }

    private fun loadBundledChangelog(): List<ChangelogRelease> {
        bundledChangelogCache?.let { return it }
        val parsed = try {
            appContext.assets.open("changelog.json").bufferedReader(Charsets.UTF_8).use { reader ->
                UpdatePolicy.parseChangelog(reader.readText())
            }
        } catch (_: Throwable) {
            emptyList()
        }
        bundledChangelogCache = parsed
        return parsed
    }

    private fun refreshCanInstallUpdates() {
        val installer = updateInstaller
        updateWorker.enqueue {
            val allowed = try {
                installer.canRequestPackageInstalls()
            } catch (_: Throwable) {
                true
            }
            postMain {
                canInstallUpdates = allowed
                val dl = updateDownloadState
                if (allowed && dl is UpdateDownloadState.ReadyToInstall && dl.awaitingPermission) {
                    updateDownloadState = dl.copy(awaitingPermission = false)
                }
            }
        }
    }

    fun checkForUpdates(userInitiated: Boolean) {
        if (!selfUpdateEnabled) return
        if (userInitiated) {
            manualUpdateCheckState = ManualUpdateCheckState.Checking
        }
        val gen = updateGeneration
        updateWorker.enqueue {
            runUpdateCheckOnWorker(userInitiated = userInitiated, expectedGen = gen)
        }
    }

    private fun runUpdateCheckOnWorker(userInitiated: Boolean, expectedGen: Long) {
        if (expectedGen != updateGeneration) return
        val transport = updateTransport
        val url = releasesUrl
        val currentVersion = installedVersionName
        val result = try {
            val raw = transport.fetchText(url)
            val releases = UpdatePolicy.parseGitHubReleases(raw)
            val found = UpdatePolicy.selectNewestUpdate(releases, currentVersion)
            if (found != null) {
                val notes = if (found.changelogUrl != null) {
                    try {
                        val changelogJson = transport.fetchText(found.changelogUrl)
                        UpdatePolicy.notesBetween(
                            releases = UpdatePolicy.parseChangelog(changelogJson),
                            installedVersionName = currentVersion,
                            targetVersion = found.version,
                        )
                    } catch (_: Throwable) {
                        emptyList()
                    }
                } else {
                    emptyList()
                }
                Result.success(found.copy(notes = notes))
            } else {
                Result.success(null)
            }
        } catch (t: Throwable) {
            Result.failure(t)
        }

        val canInstall = try {
            updateInstaller.canRequestPackageInstalls()
        } catch (_: Throwable) {
            true
        }

        postMain {
            if (expectedGen != updateGeneration) return@postMain
            canInstallUpdates = canInstall
            result.fold(
                onSuccess = { update ->
                    if (update != null) {
                        val changedVersion = availableUpdate?.version != update.version
                        availableUpdate = update
                        if (changedVersion) {
                            updateDownloadState = UpdateDownloadState.Idle
                        }
                        if (userInitiated) {
                            updateDismissedForSession = false
                            showUpdateSheet = true
                            manualUpdateCheckState = ManualUpdateCheckState.Idle
                        }
                    } else {
                        availableUpdate = null
                        updateDownloadState = UpdateDownloadState.Idle
                        if (userInitiated) {
                            manualUpdateCheckState = ManualUpdateCheckState.UpToDate
                        }
                    }
                },
                onFailure = { err ->
                    if (userInitiated) {
                        val reason = err.message?.takeIf { it.isNotBlank() }
                            ?: "Could not check for updates."
                        manualUpdateCheckState = ManualUpdateCheckState.Failed(reason)
                    }
                },
            )
        }
    }

    fun openUpdateSheet() {
        if (!selfUpdateEnabled || availableUpdate == null) return
        refreshCanInstallUpdates()
        showUpdateSheet = true
    }

    fun closeUpdateSheet() {
        showUpdateSheet = false
    }

    fun dismissUpdateLater() {
        updateDismissedForSession = true
        showUpdateSheet = false
    }

    fun startUpdateDownloadOrInstall() {
        if (!selfUpdateEnabled) return
        val update = availableUpdate ?: return
        val existing = updateDownloadState
        if (existing is UpdateDownloadState.Downloading) return
        if (existing is UpdateDownloadState.ReadyToInstall && existing.apkFile.exists()) {
            triggerInstall(existing.apkFile)
            return
        }

        val gen = updateGeneration
        val transport = updateTransport
        val destFile = java.io.File(
            java.io.File(appContext.cacheDir, "updates"),
            UpdatePolicy.expectedApkName(update.version),
        )
        updateDownloadState = UpdateDownloadState.Downloading(0L, -1L)
        updateWorker.enqueue {
            if (gen != updateGeneration) return@enqueue
            try {
                transport.downloadFile(update.apkUrl, destFile) { downloaded, total ->
                    postMain {
                        if (gen == updateGeneration) {
                            updateDownloadState = UpdateDownloadState.Downloading(downloaded, total)
                        }
                    }
                }
                postMain {
                    if (gen != updateGeneration) return@postMain
                    triggerInstall(destFile)
                }
            } catch (t: Throwable) {
                val reason = t.message?.takeIf { it.isNotBlank() }
                    ?: "Could not download the update."
                postMain {
                    if (gen == updateGeneration) {
                        updateDownloadState = UpdateDownloadState.Failed(reason)
                    }
                }
            }
        }
    }

    private fun triggerInstall(apkFile: java.io.File) {
        val installer = updateInstaller
        val allowed = try {
            installer.canRequestPackageInstalls()
        } catch (_: Throwable) {
            true
        }
        canInstallUpdates = allowed
        if (!allowed) {
            updateDownloadState = UpdateDownloadState.ReadyToInstall(
                apkFile = apkFile,
                awaitingPermission = true,
            )
            installer.requestInstallPermission()
            return
        }
        val err = installer.launchInstaller(apkFile)
        updateDownloadState = if (err != null) {
            UpdateDownloadState.Failed(err)
        } else {
            UpdateDownloadState.ReadyToInstall(apkFile = apkFile, awaitingPermission = false)
        }
    }

    fun openWhatsNewFromSettings() {
        val gen = updateGeneration
        updateWorker.enqueue {
            val bundled = loadBundledChangelog()
            postMain {
                if (gen == updateGeneration) {
                    whatsNewReleases = bundled
                }
            }
        }
    }

    fun dismissWhatsNew() {
        whatsNewReleases = null
    }

    internal fun configureUpdatesForTest(
        enabled: Boolean = true,
        installedVersion: String = "0.2.0",
        transport: UpdateTransport? = null,
        installer: UpdateInstaller? = null,
        bundledChangelog: List<ChangelogRelease>? = null,
        lastSeenVersion: String? = installedVersion,
    ) {
        updateGeneration += 1L
        selfUpdateEnabled = enabled
        installedVersionName = installedVersion
        if (transport != null) updateTransport = transport
        if (installer != null) updateInstaller = installer
        if (bundledChangelog != null) bundledChangelogCache = bundledChangelog
        availableUpdate = null
        updateDismissedForSession = false
        showUpdateSheet = false
        updateDownloadState = UpdateDownloadState.Idle
        manualUpdateCheckState = ManualUpdateCheckState.Idle
        whatsNewReleases = null
        canInstallUpdates = try {
            updateInstaller.canRequestPackageInstalls()
        } catch (_: Throwable) {
            true
        }
        if (lastSeenVersion != null) {
            prefs.edit().putString(KEY_LAST_SEEN_VERSION, lastSeenVersion).apply()
        } else {
            prefs.edit().remove(KEY_LAST_SEEN_VERSION).apply()
        }
    }

    internal fun runStartupWhatsNewCheckForTest() {
        initializeUpdatesOnStartup()
    }

    internal fun setVoiceRecorderForTest(
        factory: VoiceRecorderFactory,
        permissionGranted: Boolean? = null,
        clockMs: (() -> Long)? = null,
    ) {
        discardVoiceRecording()
        if (permissionGranted != null) {
            voicePermissionChecker = { permissionGranted }
        }
        if (clockMs != null) {
            voiceClockMs = clockMs
        }
        voiceController = VoiceRecordingController(
            recorderFactory = factory,
            clockMs = voiceClockMs,
        )
    }

    internal fun applyTestPatches(patches: List<ConversationPatch>) {
        val result = PatchApplier.applyBatch(conversation, patches)
        if (result is PatchResult.Applied) {
            conversation = result.conversation
        }
    }

    internal fun deliverPatchAsCoreForTest(patch: ConversationPatch) {
        activeListener?.conversationChanged(patch)
    }

    internal fun deliverOpenedAsCoreForTest(snapshot: Conversation) {
        activeListener?.conversationOpened(snapshot)
    }

    internal fun deliverRosterAsCoreForTest(snapshot: Roster) {
        activeListener?.rosterChanged(snapshot)
    }

    internal fun wrapCoreForTest(wrapper: (CoreClient) -> CoreClient) {
        val current = core ?: return
        core = wrapper(current)
    }

    // ---- Push notifications, presence, and settings

    fun refreshPushEnvironment() {
        val prevPermitted = notificationsPermitted
        pushAvailability = pushEnvironment.availability()
        notificationsPermitted = pushEnvironment.notificationsPermitted()
        updatePermissionCardVisibility()
        if (!prevPermitted && notificationsPermitted && sessionMode is SessionMode.Gateway) {
            registerPushDeviceIfReady()
        }
    }

    fun onActivityFront(inFront: Boolean) {
        activityInFront = inFront
        if (inFront) lastInputReportedMs = 0L
        val active = core ?: return
        val gen = coreGeneration
        pushWorker.enqueue {
            if (gen == coreGeneration) safeCore { active.reportFront(inFront) }
        }
    }

    fun onUserInput() {
        hadUserInput = true
        val active = core ?: return
        val now = try {
            SystemClock.elapsedRealtime()
        } catch (_: Throwable) {
            0L
        }
        val prev = lastInputReportedMs
        if (prev != 0L && now >= prev && now - prev < INPUT_REPORT_THROTTLE_MS) {
            return
        }
        lastInputReportedMs = now
        val gen = coreGeneration
        pushWorker.enqueue {
            if (gen == coreGeneration) safeCore { active.reportInput() }
        }
    }

    fun openConversationFromPush(conversationId: String) {
        if (conversationId.isBlank()) return
        pendingPushConversationId = conversationId
        PushNotifications.clearConversation(appContext, conversationId)
        tryOpenPendingPushConversation()
    }

    private fun tryOpenPendingPushConversation() {
        val target = pendingPushConversationId ?: return
        if (core == null || sessionMode == SessionMode.Restoring || sessionMode == SessionMode.Disconnected) {
            return
        }
        val currentRoster = roster ?: return
        val ready = sessionMode is SessionMode.Demo ||
            listed(target) ||
            (currentRoster.connection?.state == ConnectionState.ONLINE && currentRoster.bots.isNotEmpty())
        if (!ready) return
        pendingPushConversationId = null
        searchOpen = false
        allSessions = null
        activeDraft = null
        showModelSheet = false
        showControlsSheet = false
        openConversation(target)
    }

    fun dismissPushPermissionCard() {
        pushPermissionDismissed = true
        prefs.edit().putBoolean(KEY_PUSH_PERMISSION_DISMISSED, true).apply()
        showPushPermissionCard = false
    }

    fun onNotificationPermissionResult(granted: Boolean) {
        pushPermissionDismissed = true
        prefs.edit().putBoolean(KEY_PUSH_PERMISSION_DISMISSED, true).apply()
        showPushPermissionCard = false
        refreshPushEnvironment()
        if (granted && sessionMode is SessionMode.Gateway) {
            registerPushDeviceIfReady()
        }
    }

    private fun updatePermissionCardVisibility() {
        showPushPermissionCard = sessionMode is SessionMode.Gateway &&
            !pushPermissionDismissed &&
            pushEnvironment.needsRuntimePermission() &&
            !notificationsPermitted &&
            effectivePushAvailability == PushAvailability.READY
    }

    private fun syncPushForCore(afterSignIn: Boolean) {
        val active = core ?: return
        val gen = coreGeneration
        val addr = pushAddress.trim().takeIf { it.isNotEmpty() }
        val inFront = activityInFront
        val hadInput = hadUserInput
        val openId = openConversationId
        val keyStore = pushKeyStore
        refreshPushEnvironment()
        if (afterSignIn) {
            updatePermissionCardVisibility()
        }
        pushWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            val identity = try {
                keyStore.getOrCreate()
            } catch (_: Throwable) {
                return@enqueue
            }
            safeCore { active.configurePush(addr, identity.deviceId, PushApp.PHONE) }
            if (inFront) safeCore { active.reportFront(true) }
            if (hadInput) safeCore { active.reportInput() }
            if (openId != null) safeCore { active.reportOpen(openId) }
        }
        if (addr != null) {
            registerPushDeviceIfReady()
        }
    }

    fun updatePushAddress(raw: String) {
        hadUserInput = true
        val trimmed = raw.trim()
        pushAddress = trimmed
        prefs.edit().putString(KEY_PUSH_ADDRESS, trimmed).apply()
        if (sessionMode is SessionMode.Demo) {
            pushStatusLine = null
            pushStatusIsError = false
            return
        }
        val active = core ?: return
        val gen = coreGeneration
        val pushGen = ++pushGeneration
        val keyStore = pushKeyStore
        if (trimmed.isEmpty()) {
            pushSettings = null
            pushStatusLine = null
            pushStatusIsError = false
            pushLoading = false
            pushWorker.enqueue {
                if (gen != coreGeneration) return@enqueue
                val devId = try {
                    keyStore.load()?.deviceId.orEmpty()
                } catch (_: Throwable) {
                    ""
                }
                safeCore { active.configurePush(null, devId, PushApp.PHONE) }
            }
            return
        }
        pushLoading = true
        pushStatusLine = null
        pushStatusIsError = false
        pushWorker.enqueue {
            if (gen != coreGeneration || pushGen != pushGeneration) return@enqueue
            val identity = try {
                keyStore.getOrCreate()
            } catch (_: Throwable) {
                postMain {
                    if (gen == coreGeneration && pushGen == pushGeneration) {
                        pushLoading = false
                        pushStatusLine = "Could not create device keys"
                        pushStatusIsError = true
                    }
                }
                return@enqueue
            }
            safeCore { active.configurePush(trimmed, identity.deviceId, PushApp.PHONE) }
            if (activityInFront) safeCore { active.reportFront(true) }
            if (hadUserInput) safeCore { active.reportInput() }
            openConversationId?.let { id -> safeCore { active.reportOpen(id) } }

            val statusErr = try {
                active.pushStatus(trimmed)
                null
            } catch (e: OrtziException) {
                exceptionMessage(e)
            }
            val view = active.refreshPushSettings()
            postMain {
                if (gen != coreGeneration || pushGen != pushGeneration) return@postMain
                pushLoading = false
                pushSettings = view
                if (statusErr != null) {
                    pushStatusLine = statusErr
                    pushStatusIsError = true
                } else {
                    pushStatusLine = null
                    pushStatusIsError = false
                    registerPushDeviceIfReady()
                }
            }
        }
    }

    fun togglePushOnThisPhone(enabled: Boolean) {
        pushOnThisPhone = enabled
        prefs.edit().putBoolean(KEY_PUSH_ON_THIS_PHONE, enabled).apply()
        if (sessionMode is SessionMode.Demo) return
        if (enabled) {
            registerPushDeviceIfReady()
        } else {
            unregisterPushDeviceNow()
        }
    }

    fun refreshPushSettings() {
        val active = core ?: return
        if (sessionMode is SessionMode.Demo) {
            pushSettings = active.pushSettings()
            return
        }
        val addr = pushAddress.trim()
        if (addr.isEmpty()) {
            pushSettings = null
            pushStatusLine = null
            pushStatusIsError = false
            return
        }
        val gen = coreGeneration
        val pushGen = ++pushGeneration
        pushLoading = true
        pushWorker.enqueue {
            if (gen != coreGeneration || pushGen != pushGeneration) return@enqueue
            val statusErr = try {
                active.pushStatus(addr)
                null
            } catch (e: OrtziException) {
                exceptionMessage(e)
            }
            val view = active.refreshPushSettings()
            postMain {
                if (gen != coreGeneration || pushGen != pushGeneration) return@postMain
                pushLoading = false
                pushSettings = view
                if (statusErr != null) {
                    pushStatusLine = statusErr
                    pushStatusIsError = true
                } else {
                    pushStatusLine = null
                    pushStatusIsError = false
                }
            }
        }
    }

    fun toggleBotPushSetting(botId: String, switch: PushSwitch, enabled: Boolean) {
        val active = core ?: return
        val gen = coreGeneration
        pushWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            val updated = active.setBotPushSetting(botId, switch, enabled)
            postMain {
                if (gen == coreGeneration) {
                    pushSettings = updated
                }
            }
        }
    }

    fun onNewFcmToken(token: String) {
        if (token.isBlank()) return
        postMain {
            if (sessionMode is SessionMode.Gateway) {
                registerPushDeviceIfReady(tokenOverride = token.trim())
            }
        }
    }

    private fun registerPushDeviceIfReady(tokenOverride: String? = null) {
        if (sessionMode !is SessionMode.Gateway) return
        val active = core ?: return
        val addr = pushAddress.trim()
        if (addr.isEmpty() || !pushOnThisPhone || !notificationsPermitted) return
        if (effectivePushAvailability != PushAvailability.READY) return
        val relayUrl = pushEnvironment.relayUrl()
        if (relayUrl.isBlank()) return

        val gen = coreGeneration
        val seq = ++pushRegistrationSeq
        val keyStore = pushKeyStore
        val modelName = pushEnvironment.deviceModel()

        val performRegister: (String) -> Unit = { fcmToken ->
            pushWorker.enqueue {
                if (gen != coreGeneration || seq != pushRegistrationSeq) return@enqueue
                try {
                    keyStore.saveFcmToken(fcmToken)
                } catch (_: Throwable) {
                }
                val identity = try {
                    keyStore.getOrCreate()
                } catch (_: Throwable) {
                    postMain {
                        if (gen == coreGeneration && seq == pushRegistrationSeq) {
                            pushStatusLine = "Could not load device keys"
                            pushStatusIsError = true
                        }
                    }
                    return@enqueue
                }
                val error = try {
                    val endpoint = registerPushRelay(relayUrl, fcmToken)
                    active.registerPushDevice(
                        daemonUrl = addr,
                        deviceId = identity.deviceId,
                        endpoint = endpoint,
                        p256dh = identity.p256dh,
                        auth = identity.auth,
                        name = modelName,
                    )
                    null
                } catch (e: OrtziException) {
                    exceptionMessage(e)
                }
                postMain {
                    if (gen != coreGeneration || seq != pushRegistrationSeq) return@postMain
                    if (error != null) {
                        pushStatusLine = error
                        pushStatusIsError = true
                    } else {
                        pushStatusLine = null
                        pushStatusIsError = false
                    }
                }
            }
        }

        if (tokenOverride != null) {
            performRegister(tokenOverride)
            return
        }

        pushEnvironment.fetchFcmToken { token ->
            if (token != null) {
                performRegister(token)
            } else {
                pushWorker.enqueue {
                    val cached = try {
                        keyStore.loadFcmToken()
                    } catch (_: Throwable) {
                        null
                    }
                    if (cached != null) {
                        performRegister(cached)
                    } else {
                        postMain {
                            if (gen == coreGeneration && seq == pushRegistrationSeq) {
                                pushStatusLine = "Could not get a push token from Firebase"
                                pushStatusIsError = true
                            }
                        }
                    }
                }
            }
        }
    }

    private fun unregisterPushDeviceNow() {
        val active = core ?: return
        val addr = pushAddress.trim()
        if (addr.isEmpty()) return
        val gen = coreGeneration
        val seq = ++pushRegistrationSeq
        val keyStore = pushKeyStore
        pushWorker.enqueue {
            if (gen != coreGeneration || seq != pushRegistrationSeq) return@enqueue
            val deviceId = try {
                keyStore.load()?.deviceId
            } catch (_: Throwable) {
                null
            } ?: return@enqueue
            val error = try {
                active.unregisterPushDevice(addr, deviceId)
                null
            } catch (e: OrtziException) {
                exceptionMessage(e)
            }
            postMain {
                if (gen == coreGeneration && seq == pushRegistrationSeq && error != null) {
                    pushStatusLine = error
                    pushStatusIsError = true
                }
            }
        }
    }

    internal fun setPushEnvironmentForTest(
        environment: PushEnvironment,
        keyStore: PushKeyStore? = null,
    ) {
        pushEnvironment = environment
        pushEnvOverriddenForTest = true
        if (keyStore != null) {
            pushKeyStore = keyStore
            (appContext as? OrtziApp)?.pushKeyStore = keyStore
        }
        refreshPushEnvironment()
    }

    internal fun showPushPermissionCardForTest(show: Boolean = true) {
        pushPermissionDismissed = !show
        showPushPermissionCard = show
    }

    internal fun setPushSettingsForTest(view: PushSettingsView?) {
        pushSettings = view
    }

    private fun ensureProjectVisible(botId: String, projectId: String?) {
        if (botId !in openBots) {
            openBots = openBots + botId
            saveSet(KEY_OPEN_BOTS, openBots)
        }
        val key = Formatting.projectKey(botId, projectId)
        if (key in collapsedProjects) {
            collapsedProjects = collapsedProjects - key
            saveSet(KEY_COLLAPSED_PROJECTS, collapsedProjects)
        }
    }

    private fun postMain(block: () -> Unit) {
        try {
            if (Looper.myLooper() == Looper.getMainLooper()) {
                block()
            } else {
                mainHandler.post {
                    try {
                        block()
                    } catch (_: Throwable) {
                    }
                }
            }
        } catch (_: Throwable) {
        }
    }

    private fun enqueueIntent(
        onSuccess: (() -> Unit)? = null,
        onRefused: ((String) -> Unit)? = null,
        block: (CoreClient) -> Unit,
    ) {
        val active = core ?: return
        val gen = coreGeneration
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
            var refusedReason: String? = null
            val ok = try {
                block(active)
                true
            } catch (e: OrtziException.Refused) {
                refusedReason = e.reason
                false
            } catch (_: OrtziException) {
                false
            }
            if (ok) {
                if (onSuccess != null) {
                    postMain {
                        if (gen == coreGeneration) onSuccess()
                    }
                }
            } else {
                val reason = refusedReason
                if (reason != null) {
                    postMain {
                        if (gen != coreGeneration) return@postMain
                        if (onRefused != null) {
                            onRefused(reason)
                        } else {
                            showRefused(reason)
                        }
                    }
                }
            }
        }
    }

    private inline fun safeCore(block: () -> Unit) {
        try {
            block()
        } catch (_: OrtziException) {
            // Non-fatal core error.
        }
    }

    private fun exceptionMessage(e: OrtziException): String = when (e) {
        is OrtziException.Refused -> e.reason
        is OrtziException.Invalid -> e.reason
        is OrtziException.NotFound -> "Not found: ${e.id}"
    }

    private fun closeCoreQuietly(target: CoreClient?) {
        if (target == null) return
        val seeks = sought?.conversationId
        coreWorker.enqueue {
            try {
                // A search for older messages holds the core until it ends.
                if (seeks != null) safeCore { target.closeConversation(seeks) }
                target.close()
            } catch (_: Throwable) {
            }
        }
    }

    private fun loadSet(key: String): Set<String> =
        prefs.getStringSet(key, emptySet())?.toSet().orEmpty()

    private fun saveSet(key: String, values: Set<String>) {
        prefs.edit().putStringSet(key, values.toSet()).apply()
    }

    private fun loadOrderedList(key: String): List<String> =
        PinnedBotsPolicy.decode(prefs.getString(key, null))

    private fun saveOrderedList(key: String, values: List<String>) {
        prefs.edit().putString(key, PinnedBotsPolicy.encode(values)).apply()
    }

    private fun loadModelPrefs(key: String = KEY_MODEL_PREFS): ModelPrefs? =
        ModelPrefsPolicy.decode(prefs.getString(key, null))

    private fun saveModelPrefs(key: String, value: ModelPrefs) {
        prefs.edit().putString(key, ModelPrefsPolicy.encode(value)).apply()
    }

    companion object {
        internal const val PREFS_NAME = "ortzi_ui_state"
        internal const val KEY_DEMO_MODEL_PREFS = "demo_model_prefs"
        private const val KEY_OPEN_BOTS = "open_bots"
        private const val KEY_PINNED_BOTS = "pinned_bots"
        private const val KEY_MODEL_PREFS = "model_prefs"
        private const val KEY_COLLAPSED_PROJECTS = "collapsed_projects"
        private const val KEY_LAST_SEEN_VERSION = "last_seen_version"
        private const val KEY_PUSH_ADDRESS = "push_address"
        private const val KEY_PUSH_ON_THIS_PHONE = "push_on_this_phone"
        private const val KEY_PUSH_PERMISSION_DISMISSED = "push_permission_dismissed"
        internal const val DEMO_PUSH_ADDRESS = "http://devbox.example.ts.net:8788"
        private const val INPUT_REPORT_THROTTLE_MS = 1_000L
    }
}
