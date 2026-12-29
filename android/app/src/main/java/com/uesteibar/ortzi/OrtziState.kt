package com.uesteibar.ortzi

import android.Manifest
import android.content.Context
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Choreographer
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationKind
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.CoreListener
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.ModelList
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.OrtziCore
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.Place
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.Places
import uniffi.ortzi_core.Roster
import uniffi.ortzi_core.SearchResults
import uniffi.ortzi_core.VoiceNote

sealed interface SessionMode {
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
    val returnToConversationId: String? = null,
)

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
        )
    }
}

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

    val connectError: String?
        get() = connectState.error

    val connectProgressMessage: String?
        get() = connectState.progressMessage

    var roster: Roster? by mutableStateOf(null)
        private set

    var openConversationId: String? by mutableStateOf(null)
        private set

    var conversation: Conversation? by mutableStateOf(null)
        private set

    var searchOpen: Boolean by mutableStateOf(false)
        private set

    var activeDraft: ActiveDraft? by mutableStateOf(null)
        private set

    var showPlaceSheet: Boolean by mutableStateOf(false)
        private set

    var showModelSheet: Boolean by mutableStateOf(false)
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

    var expandedProjectsAll: Set<String> by mutableStateOf(emptySet())
        private set

    var drafts: Map<String, String> by mutableStateOf(emptyMap())
        private set

    var editingQueuedId: String? by mutableStateOf(null)
        private set

    var draftSending: Boolean by mutableStateOf(false)
        private set

    var voiceRecording: VoiceRecordingUiState? by mutableStateOf(null)
        private set

    var pendingVoiceNotes: List<PendingVoiceNote> by mutableStateOf(emptyList())
        private set

    var scrollToBottomNonce: Long by mutableStateOf(0L)
        private set

    var loadingOlderConversationId: String? by mutableStateOf(null)
        private set

    @Volatile
    internal var loadOlderGateForTest: (() -> Unit)? = null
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
    private var pendingVoiceSeq = 0L
    private val settledPendingVoiceFiles = mutableMapOf<String, RecordedVoiceFile>()
    @Volatile
    internal var voiceSendGateForTest: (() -> Unit)? = null
    private val voiceTickRunnable = object : Runnable {
        override fun run() {
            val running = voiceController.tick()
            voiceRecording = voiceController.state
            if (running) {
                mainHandler.postDelayed(this, VoiceNoteDefaults.SAMPLE_INTERVAL_MS)
            }
        }
    }

    private val coreWorker = CoreCommandWorker("ortzi-core-worker")
    private val voiceWorker = CoreCommandWorker("ortzi-voice-worker")

    private var closedForBackground = false
    private var creatingSession = false
    @Volatile
    private var coreGeneration = 0L
    private var core: CoreClient? = null
    private var activeListener: CoreListener? = null
    private var pendingCore: CoreClient? = null
    private var pendingListener: CoreListener? = null
    private var pendingGateway: StoredGateway? = null

    init {
        coreWorker.enqueue {
            AndroidVoiceRecorderFactory.cleanupOrphanedFiles(appContext)
        }
        val stored = credentialsStore.load()
        if (stored != null) {
            startStoredGateway(stored)
        }
    }

    private fun createGatewayCore(listener: CoreListener, gateway: StoredGateway): CoreClient =
        RealCoreClient(
            when (val auth = gateway.auth) {
                is GatewayAuth.Password -> OrtziCore.gatewayWithPassword(
                    listener,
                    gateway.address,
                    auth.username,
                    auth.password,
                )

                is GatewayAuth.Token -> OrtziCore.gateway(
                    listener,
                    gateway.address,
                    auth.token,
                )
            },
        )

    private fun startStoredGateway(stored: StoredGateway) {
        val gen = ++coreGeneration
        val listener = listenerFor(gen)
        val initialPins = pinnedBots
        sessionMode = SessionMode.Gateway(stored.address)
        coreWorker.enqueue {
            if (gen != coreGeneration) return@enqueue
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
            val initial = try {
                created.roster()
            } catch (_: OrtziException) {
                null
            }
            postMain {
                if (gen != coreGeneration) {
                    closeCoreQuietly(created)
                    return@postMain
                }
                core = created
                activeListener = listener
                if (initial != null && PatchApplier.shouldAcceptRoster(roster, initial)) {
                    roster = initial
                }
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
                    val initial = try {
                        candidate.roster()
                    } catch (_: OrtziException) {
                        null
                    }
                    postMain {
                        if (gen != coreGeneration) {
                            closeCoreQuietly(candidate)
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
            val initial = created.roster()
            if (PatchApplier.shouldAcceptRoster(roster, initial)) {
                roster = initial
            }
        }
    }

    fun enterDemoModeIfDisconnected() {
        if (sessionMode == SessionMode.Disconnected && !connectState.inProgress) {
            enterDemoMode()
        }
    }

    fun disconnect() {
        credentialsStore.clear()
        closeActiveCores()
        resetSessionUi()
        connectState = connectState.reset()
        sessionMode = SessionMode.Disconnected
    }

    fun shutdown() {
        discardVoiceRecording()
        clearPendingVoiceNotes()
        closeActiveCores()
        coreWorker.shutdown()
        voiceWorker.shutdown()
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
        clearPendingVoiceNotes()
        clearPendingPatches()
        roster = null
        openConversationId = null
        conversation = null
        loadingOlderConversationId = null
        searchOpen = false
        activeDraft = null
        showPlaceSheet = false
        showModelSheet = false
        snackbar = null
        drafts = emptyMap()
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
                    this@OrtziState.roster = roster
                    refreshActiveDraft()
                }
            }
        }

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
                settlePendingVoicesFromBatch(batch)
                if (hadOlderUpdate && loadingOlderConversationId == result.conversation.id) {
                    loadingOlderConversationId = null
                }
                conversation = result.conversation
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

    private fun settlePendingVoicesFromBatch(batch: List<ConversationPatch>) {
        if (pendingVoiceNotes.isEmpty()) return
        for (patch in batch) {
            when (val change = patch.change) {
                is Change.ItemAdded -> settlePendingVoiceForItem(patch.conversationId, change.item)
                is Change.ItemsInserted -> {
                    for (item in change.items) {
                        settlePendingVoiceForItem(patch.conversationId, item)
                    }
                }
                else -> Unit
            }
        }
    }

    private fun settlePendingVoiceForItem(conversationId: String, item: uniffi.ortzi_core.Item) {
        val voiceSec = (item.body as? ItemBody.User)?.voiceSeconds ?: return
        val (nextPending, matched) = PendingVoiceList.settleMatching(
            notes = pendingVoiceNotes,
            conversationId = conversationId,
            voiceSeconds = voiceSec.toInt(),
        )
        if (matched != null) {
            pendingVoiceNotes = nextPending
            settledPendingVoiceFiles[matched.id] = matched.recordedFile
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
                sessionMode = SessionMode.Gateway(gateway.address)
                val pinsToSync = pinnedBots
                if (pinsToSync.isNotEmpty()) {
                    enqueueIntent { it.setPinnedBots(pinsToSync) }
                }
            }

            ConnectionState.OFFLINE -> {
                coreGeneration += 1L
                closeCoreQuietly(pendingCore)
                pendingCore = null
                pendingListener = null
                pendingGateway = null
                connectState = connectState.failed(conn.message)
            }

            ConnectionState.CONNECTING -> {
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

    fun search(query: String): SearchResults =
        core?.search(query) ?: SearchResults(emptyList(), emptyList(), emptyList(), emptyList())

    fun openPlaceSheet() {
        showPlaceSheet = true
    }

    fun closePlaceSheet() {
        showPlaceSheet = false
    }

    fun places(query: String): Places =
        core?.places(query) ?: Places(emptyList(), emptyList())

    fun pickPlace(place: Place) {
        showPlaceSheet = false
        val ref = PlaceRef(botId = place.botId, projectId = place.projectId)
        if (activeDraft != null) {
            changeDraftPlace(ref)
        } else {
            openDraft(ref)
        }
    }

    fun openModelSheet() {
        showModelSheet = true
    }

    fun closeModelSheet() {
        showModelSheet = false
    }

    fun models(query: String): ModelList =
        core?.models(query) ?: ModelList(emptyList(), emptyList(), emptyList())

    fun selectModel(model: ModelOption) {
        showModelSheet = false
        val convId = openConversationId
        if (convId != null) {
            enqueueIntent { it.setModel(convId, model.id) }
        } else if (activeDraft != null) {
            setDraftModel(model.id, model.name)
        }
    }

    fun selectEffort(effort: Effort) {
        val convId = openConversationId
        if (convId != null) {
            enqueueIntent(
                onRefused = { reason ->
                    showRefused(reason)
                    showModelSheet = false
                },
            ) { it.setEffort(convId, effort) }
        } else if (activeDraft != null) {
            setDraftEffort(effort)
        }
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

    fun openDraft(place: PlaceRef, returnToConversationId: String? = null) {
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
        searchOpen = false
        closedForBackground = false
        editingQueuedId = null
        openConversationId = null
        conversation = null
        activeDraft = ActiveDraft(
            draft = fetched,
            modelId = fetched.composer.modelId,
            modelName = fetched.composer.modelName,
            effort = fetched.composer.effort,
            returnToConversationId = returnToConversationId,
        )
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
        val current = activeDraft ?: return
        discardVoiceRecording()
        activeDraft = null
        val returnId = current.returnToConversationId
        if (returnId != null) {
            openConversation(returnId)
        }
    }

    fun draftTextForPlace(place: Place): String =
        draftFor(Formatting.draftPlaceKey(place.botId, place.projectId))

    fun updateDraftForPlace(place: Place, text: String) {
        updateDraft(Formatting.draftPlaceKey(place.botId, place.projectId), text)
    }

    fun setDraftModel(modelId: String, modelName: String) {
        val current = activeDraft ?: return
        activeDraft = current.copy(
            modelId = modelId,
            modelName = modelName,
            modelPicked = true,
        )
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
        if (text.isEmpty()) return

        val placeRef = PlaceRef(botId = place.botId, projectId = place.projectId)
        val modelId = current.modelId.takeIf { it.isNotBlank() }
        val effort = current.effort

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
        clearPendingPatches()
        loadingOlderConversationId = null
        searchOpen = false
        activeDraft = null
        closedForBackground = false
        editingQueuedId = null
        openConversationId = conversationId
        conversation = null
        if (snackbar?.undoConversationId == null) {
            snackbar = null
        }
        val gen = coreGeneration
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
        loadingOlderConversationId = null
        editingQueuedId = null
        openConversationId = null
        conversation = null
        closedForBackground = false
        if (snackbar?.undoConversationId == null) {
            snackbar = null
        }
        val active = core ?: return
        val gen = coreGeneration
        coreWorker.enqueue {
            if (gen == coreGeneration) {
                safeCore { active.closeConversation(current) }
            }
        }
    }

    fun onBackground() {
        pauseVoiceRecording()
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

    fun onForeground() {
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

    fun toggleProjectShowAll(botId: String, projectId: String?) {
        val key = Formatting.projectKey(botId, projectId)
        expandedProjectsAll = if (key in expandedProjectsAll) {
            expandedProjectsAll - key
        } else {
            expandedProjectsAll + key
        }
    }

    fun isProjectShowingAll(botId: String, projectId: String?): Boolean =
        Formatting.projectKey(botId, projectId) in expandedProjectsAll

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

    fun submitComposer(conversationId: String) {
        if (core == null) return
        val rawText = draftFor(conversationId)
        val text = rawText.trim()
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
            ) { active ->
                if (text.isEmpty()) {
                    active.removeQueued(conversationId, editingId)
                } else {
                    active.editQueued(conversationId, editingId, text)
                }
            }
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

    private fun restoreDraftText(conversationId: String, previousText: String) {
        val current = draftFor(conversationId)
        val restored = if (current.isEmpty()) previousText else "$previousText\n$current"
        updateDraft(conversationId, restored)
    }

    fun hasRecordAudioPermission(): Boolean = voicePermissionChecker()

    fun onVoicePermissionDenied() {
        showRefused(VoiceNoteDefaults.PERMISSION_DENIED_MESSAGE)
    }

    fun startVoiceRecordingForConversation(conversationId: String) {
        startVoiceRecording(VoiceTarget.Conversation(conversationId))
    }

    fun startVoiceRecordingForDraft(place: Place) {
        startVoiceRecording(
            VoiceTarget.Draft(Formatting.draftPlaceKey(place.botId, place.projectId)),
        )
    }

    private fun startVoiceRecording(target: VoiceTarget) {
        mainHandler.removeCallbacks(voiceTickRunnable)
        when (val result = voiceController.start(target)) {
            VoiceStartResult.Started -> {
                voiceRecording = voiceController.state
                mainHandler.postDelayed(voiceTickRunnable, VoiceNoteDefaults.SAMPLE_INTERVAL_MS)
            }

            is VoiceStartResult.Failed -> {
                voiceRecording = voiceController.state
                showRefused(result.message)
            }
        }
    }

    private fun pauseVoiceRecording() {
        mainHandler.removeCallbacks(voiceTickRunnable)
        voiceController.pauseToStopped()
        voiceRecording = voiceController.state
    }

    fun discardVoiceRecording() {
        mainHandler.removeCallbacks(voiceTickRunnable)
        voiceController.discard()
        voiceRecording = null
    }

    fun pendingVoicesForConversation(conversationId: String): List<PendingVoiceNote> =
        pendingVoiceNotes.filter { it.target == VoiceTarget.Conversation(conversationId) }

    fun pendingVoicesForDraft(placeKey: String): List<PendingVoiceNote> =
        pendingVoiceNotes.filter { it.target == VoiceTarget.Draft(placeKey) }

    fun sendVoiceRecording() {
        val active = core ?: return
        mainHandler.removeCallbacks(voiceTickRunnable)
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

        val id = "pv_${++pendingVoiceSeq}"
        when (val target = taken.target) {
            is VoiceTarget.Conversation -> {
                drafts = drafts - target.conversationId
                val note = PendingVoiceNote(
                    id = id,
                    target = target,
                    seconds = taken.seconds,
                    voiceNote = taken.voiceNote,
                    recordedFile = taken.recordedFile,
                    status = PendingVoiceStatus.Transcribing,
                )
                pendingVoiceNotes = pendingVoiceNotes + note
                scrollToBottomNonce += 1L
                dispatchPendingVoice(active, note)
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
                val note = PendingVoiceNote(
                    id = id,
                    target = target,
                    seconds = taken.seconds,
                    voiceNote = taken.voiceNote,
                    recordedFile = taken.recordedFile,
                    status = PendingVoiceStatus.Transcribing,
                    draftPlace = placeRef,
                    draftModelId = current.modelId.takeIf { it.isNotBlank() },
                    draftEffort = current.effort,
                )
                pendingVoiceNotes = pendingVoiceNotes + note
                dispatchPendingVoice(active, note)
            }
        }
    }

    fun retryPendingVoice(pendingId: String) {
        val active = core ?: return
        val existing = pendingVoiceNotes.firstOrNull { it.id == pendingId } ?: return
        if (existing.status !is PendingVoiceStatus.Failed) return
        val updated = existing.copy(status = PendingVoiceStatus.Transcribing)
        pendingVoiceNotes = PendingVoiceList.markTranscribing(pendingVoiceNotes, pendingId)
        dispatchPendingVoice(active, updated)
    }

    fun discardPendingVoice(pendingId: String) {
        val (next, removed) = PendingVoiceList.removeById(pendingVoiceNotes, pendingId)
        pendingVoiceNotes = next
        removed?.recordedFile?.delete()
        settledPendingVoiceFiles.remove(pendingId)?.delete()
    }

    private fun clearPendingVoiceNotes() {
        for (note in pendingVoiceNotes) {
            note.recordedFile.delete()
        }
        for (file in settledPendingVoiceFiles.values) {
            file.delete()
        }
        settledPendingVoiceFiles.clear()
        pendingVoiceNotes = emptyList()
    }

    private fun dispatchPendingVoice(active: CoreClient, note: PendingVoiceNote) {
        val gen = coreGeneration
        val gate = voiceSendGateForTest

        when (val target = note.target) {
            is VoiceTarget.Conversation -> {
                val convId = target.conversationId
                voiceWorker.enqueue {
                    if (gen != coreGeneration) {
                        note.recordedFile.delete()
                        return@enqueue
                    }
                    gate?.invoke()
                    var refusedReason: String? = null
                    val ok = try {
                        active.send(
                            conversationId = convId,
                            text = "",
                            voice = note.voiceNote,
                        )
                        true
                    } catch (e: OrtziException) {
                        refusedReason = exceptionMessage(e)
                        false
                    }
                    postMain {
                        if (gen != coreGeneration) {
                            note.recordedFile.delete()
                            return@postMain
                        }
                        val preSettled = settledPendingVoiceFiles.remove(note.id)
                        if (ok) {
                            val (next, removed) = PendingVoiceList.removeById(pendingVoiceNotes, note.id)
                            pendingVoiceNotes = next
                            (removed?.recordedFile ?: preSettled ?: note.recordedFile).delete()
                        } else {
                            if (pendingVoiceNotes.any { it.id == note.id }) {
                                pendingVoiceNotes = PendingVoiceList.markFailed(
                                    pendingVoiceNotes,
                                    note.id,
                                    refusedReason ?: "Could not transcribe voice note.",
                                )
                            } else {
                                (preSettled ?: note.recordedFile).delete()
                            }
                        }
                    }
                }
            }

            is VoiceTarget.Draft -> {
                val placeRef = note.draftPlace ?: return
                creatingSession = true
                voiceWorker.enqueue {
                    if (gen != coreGeneration) {
                        note.recordedFile.delete()
                        return@enqueue
                    }
                    gate?.invoke()
                    var refusedReason: String? = null
                    val newId = try {
                        active.createSession(
                            place = placeRef,
                            text = "",
                            modelId = note.draftModelId,
                            effort = note.draftEffort,
                            voice = note.voiceNote,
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
                            note.recordedFile.delete()
                            return@postMain
                        }
                        creatingSession = false
                        if (newId != null) {
                            val (next, removed) = PendingVoiceList.removeById(pendingVoiceNotes, note.id)
                            pendingVoiceNotes = next
                            (removed?.recordedFile ?: note.recordedFile).delete()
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
                            if (pendingVoiceNotes.any { it.id == note.id }) {
                                pendingVoiceNotes = PendingVoiceList.markFailed(
                                    pendingVoiceNotes,
                                    note.id,
                                    refusedReason ?: "Could not transcribe voice note.",
                                )
                            } else {
                                note.recordedFile.delete()
                            }
                        }
                    }
                }
            }
        }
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

    internal fun wrapCoreForTest(wrapper: (CoreClient) -> CoreClient) {
        val current = core ?: return
        core = wrapper(current)
    }

    internal fun restoreForTest(conversationId: String) {
        enqueueIntent { it.restore(conversationId) }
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
        coreWorker.enqueue {
            try {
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

    companion object {
        private const val PREFS_NAME = "ortzi_ui_state"
        private const val KEY_OPEN_BOTS = "open_bots"
        private const val KEY_PINNED_BOTS = "pinned_bots"
        private const val KEY_COLLAPSED_PROJECTS = "collapsed_projects"
    }
}
