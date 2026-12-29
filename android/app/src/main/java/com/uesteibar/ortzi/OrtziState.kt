package com.uesteibar.ortzi

import android.Manifest
import android.content.Context
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationKind
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.CoreListener
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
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

    var scrollToBottomNonce: Long by mutableStateOf(0L)
        private set

    private var voiceController = VoiceRecordingController(
        recorderFactory = voiceRecorderFactory,
        clockMs = voiceClockMs,
    )
    private var voiceSendGeneration = 0L
    private val voiceTickRunnable = object : Runnable {
        override fun run() {
            val running = voiceController.tick()
            voiceRecording = voiceController.state
            if (running) {
                mainHandler.postDelayed(this, VoiceNoteDefaults.SAMPLE_INTERVAL_MS)
            }
        }
    }

    private var closedForBackground = false
    private var creatingSession = false
    private var coreGeneration = 0L
    private var core: OrtziCore? = null
    private var pendingCore: OrtziCore? = null
    private var pendingGateway: StoredGateway? = null

    init {
        AndroidVoiceRecorderFactory.cleanupOrphanedFiles(appContext)
        val stored = credentialsStore.load()
        if (stored != null) {
            startStoredGateway(stored)
        }
    }

    private fun createGatewayCore(listener: CoreListener, gateway: StoredGateway): OrtziCore =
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
        }

    private fun startStoredGateway(stored: StoredGateway) {
        val gen = ++coreGeneration
        val created = try {
            createGatewayCore(listenerFor(gen), stored)
        } catch (_: OrtziException) {
            credentialsStore.clear()
            sessionMode = SessionMode.Disconnected
            return
        }
        core = created
        sessionMode = SessionMode.Gateway(stored.address)
        safeCore {
            val initial = created.roster()
            if (PatchApplier.shouldAcceptRoster(roster, initial)) {
                roster = initial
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
                pendingGateway = gateway
                val gen = ++coreGeneration
                val candidate = try {
                    createGatewayCore(listenerFor(gen), gateway)
                } catch (e: OrtziException) {
                    pendingGateway = null
                    connectState = connectState.failed(exceptionMessage(e))
                    return
                }
                pendingCore = candidate

                val initial = try {
                    candidate.roster()
                } catch (_: OrtziException) {
                    null
                }
                if (initial != null) {
                    handleConnectRoster(gen, initial)
                }
            }
        }
    }

    fun enterDemoMode() {
        if (connectState.inProgress) return
        resetSessionUi()
        closeActiveCores()
        val gen = ++coreGeneration
        val created = OrtziCore.fixture(listenerFor(gen))
        core = created
        sessionMode = SessionMode.Demo
        connectState = connectState.clearNotices()
        safeCore {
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
        closeActiveCores()
    }

    private fun closeActiveCores() {
        coreGeneration += 1L
        closeCoreQuietly(core)
        core = null
        closeCoreQuietly(pendingCore)
        pendingCore = null
        pendingGateway = null
    }

    private fun resetSessionUi() {
        discardVoiceRecording()
        roster = null
        openConversationId = null
        conversation = null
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
            postMain {
                if (generation != coreGeneration) return@postMain
                when (val result = PatchApplier.apply(conversation, patch)) {
                    is PatchResult.Applied -> {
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
                        if (id != null && id == patch.conversationId && active != null) {
                            safeCore { active.openConversation(id) }
                        }
                    }
                }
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
                credentialsStore.save(gateway)
                closeCoreQuietly(core)
                core = promoted
                pendingCore = null
                pendingGateway = null
                resetSessionUi()
                connectState = connectState.connected()
                roster = incoming
                sessionMode = SessionMode.Gateway(gateway.address)
            }

            ConnectionState.OFFLINE -> {
                coreGeneration += 1L
                closeCoreQuietly(pendingCore)
                pendingCore = null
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
            val active = core ?: return
            runIntent { active.setModel(convId, model.id) }
        } else if (activeDraft != null) {
            setDraftModel(model.id, model.name)
        }
    }

    fun selectEffort(effort: Effort) {
        val convId = openConversationId
        if (convId != null) {
            val active = core ?: return
            if (!runIntent { active.setEffort(convId, effort) }) {
                showModelSheet = false
            }
        } else if (activeDraft != null) {
            setDraftEffort(effort)
        }
    }

    fun dismissSnackbar() {
        snackbar = null
    }

    fun archiveConversation(conversationId: String, title: String): Boolean {
        val active = core ?: return false
        return try {
            active.archive(conversationId)
            showSnackbar(
                label = "Archived",
                title = title,
                undoConversationId = conversationId,
            )
            true
        } catch (e: OrtziException.Refused) {
            showRefused(e.reason)
            false
        } catch (_: OrtziException) {
            false
        }
    }

    fun undoArchive() {
        val id = snackbar?.undoConversationId ?: return
        snackbar = null
        val active = core ?: return
        runIntent { active.restore(id) }
    }

    fun toggleUnread(conversationId: String, currentlyUnread: Boolean) {
        val active = core ?: return
        runIntent {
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
            safeCore { active.closeConversation(previous) }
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

        fun finishCreate(newId: String?, refusedReason: String?) {
            creatingSession = false
            draftSending = false
            if (newId != null) {
                drafts = drafts - placeKey
                activeDraft = null
                searchOpen = false
                closedForBackground = false
                editingQueuedId = null
                openConversationId = newId
                if (conversation?.id != newId) {
                    safeCore {
                        conversation = active.conversation(newId)
                    }
                }
                ensureProjectVisible(place.botId, place.projectId)
            } else if (refusedReason != null) {
                showRefused(refusedReason)
            }
        }

        creatingSession = true
        if (sessionMode !is SessionMode.Gateway) {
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
            finishCreate(newId, refusedReason)
            return
        }

        draftSending = true
        val gen = coreGeneration
        Thread(
            {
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
                postMain {
                    if (gen != coreGeneration) return@postMain
                    finishCreate(newId, refusedReason)
                }
            },
            "ortzi-create-session",
        ).apply {
            isDaemon = true
            start()
        }
    }

    fun openConversation(conversationId: String) {
        val active = core ?: return
        val previous = openConversationId
        if (previous != null && previous != conversationId) {
            safeCore { active.closeConversation(previous) }
        }
        discardVoiceRecording()
        searchOpen = false
        activeDraft = null
        closedForBackground = false
        editingQueuedId = null
        openConversationId = conversationId
        conversation = null
        if (snackbar?.undoConversationId == null) {
            snackbar = null
        }
        if (!runIntent { active.openConversation(conversationId) }) {
            openConversationId = null
        }
    }

    fun closeConversation() {
        val current = openConversationId ?: return
        discardVoiceRecording()
        editingQueuedId = null
        openConversationId = null
        conversation = null
        closedForBackground = false
        if (snackbar?.undoConversationId == null) {
            snackbar = null
        }
        val active = core ?: return
        safeCore { active.closeConversation(current) }
    }

    fun onBackground() {
        pauseVoiceRecording()
        val current = openConversationId ?: return
        val active = core ?: return
        if (!closedForBackground) {
            closedForBackground = true
            safeCore { active.closeConversation(current) }
        }
    }

    fun onForeground() {
        if (closedForBackground) {
            closedForBackground = false
            val current = openConversationId ?: return
            val active = core ?: return
            safeCore { active.openConversation(current) }
        }
    }

    fun toggleBot(botId: String, open: Boolean? = null) {
        val want = open ?: (botId !in openBots)
        openBots = if (want) openBots + botId else openBots - botId
        saveSet(KEY_OPEN_BOTS, openBots)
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
        val active = core ?: return
        val text = draftFor(conversationId).trim()
        val editingId = editingQueuedId
        if (editingId != null) {
            val ok = if (text.isEmpty()) {
                runIntent { active.removeQueued(conversationId, editingId) }
            } else {
                runIntent { active.editQueued(conversationId, editingId, text) }
            }
            if (ok) {
                editingQueuedId = null
                updateDraft(conversationId, "")
            }
            return
        }
        val conv = conversation
        val steering = conv?.request == null && conv?.composer?.turnRunning == true
        if (text.isEmpty()) {
            if (steering) {
                runIntent { active.stop(conversationId) }
            }
            return
        }
        if (runIntent { active.send(conversationId, text) }) {
            updateDraft(conversationId, "")
            scrollToBottomNonce += 1L
        }
    }

    fun queueComposer(conversationId: String) {
        val active = core ?: return
        val text = draftFor(conversationId).trim()
        if (text.isEmpty()) return
        if (runIntent { active.queue(conversationId, text) }) {
            editingQueuedId = null
            updateDraft(conversationId, "")
        }
    }

    fun removeQueued(conversationId: String, messageId: String) {
        val active = core ?: return
        if (runIntent { active.removeQueued(conversationId, messageId) }) {
            if (editingQueuedId == messageId) {
                editingQueuedId = null
                updateDraft(conversationId, "")
            }
        }
    }

    fun resumeQueue(conversationId: String) {
        val active = core ?: return
        if (runIntent { active.resumeQueue(conversationId) }) {
            scrollToBottomNonce += 1L
        }
    }

    fun answerApproval(conversationId: String, requestId: String, decision: ApprovalDecision) {
        val active = core ?: return
        runIntent { active.answerApproval(conversationId, requestId, decision) }
    }

    fun answerQuestion(conversationId: String, requestId: String, answer: String): Boolean {
        val active = core ?: return false
        val trimmed = answer.trim()
        if (trimmed.isEmpty()) return false
        return runIntent { active.answerQuestion(conversationId, requestId, trimmed) }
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
        voiceSendGeneration += 1L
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
        voiceSendGeneration += 1L
        voiceController.discard()
        voiceRecording = null
    }

    fun sendVoiceRecording() {
        val active = core ?: return
        mainHandler.removeCallbacks(voiceTickRunnable)
        val prepared = when (val result = voiceController.prepareForSend()) {
            is VoicePrepareSendResult.Ready -> {
                voiceRecording = voiceController.state
                result
            }

            is VoicePrepareSendResult.Failed -> {
                voiceRecording = voiceController.state
                showRefused(result.message)
                return
            }
        }

        val gen = coreGeneration
        val sendGen = ++voiceSendGeneration

        when (val target = prepared.target) {
            is VoiceTarget.Conversation -> {
                val convId = target.conversationId
                Thread(
                    {
                        var refusedReason: String? = null
                        val ok = try {
                            active.send(
                                conversationId = convId,
                                text = "",
                                voice = prepared.voiceNote,
                            )
                            true
                        } catch (e: OrtziException) {
                            refusedReason = exceptionMessage(e)
                            false
                        }
                        postMain {
                            if (gen != coreGeneration || sendGen != voiceSendGeneration) return@postMain
                            if (ok) {
                                voiceController.onSendSucceeded()
                                voiceRecording = null
                                scrollToBottomNonce += 1L
                            } else {
                                voiceController.onSendFailed()
                                voiceRecording = voiceController.state
                                if (refusedReason != null) {
                                    showRefused(refusedReason)
                                }
                            }
                        }
                    },
                    "ortzi-send-voice",
                ).apply {
                    isDaemon = true
                    start()
                }
            }

            is VoiceTarget.Draft -> {
                val current = activeDraft
                if (current == null) {
                    voiceController.onSendFailed()
                    voiceRecording = voiceController.state
                    return
                }
                val place = current.draft.place
                val placeKey = Formatting.draftPlaceKey(place.botId, place.projectId)
                val placeRef = PlaceRef(botId = place.botId, projectId = place.projectId)
                val modelId = current.modelId.takeIf { it.isNotBlank() }
                val effort = current.effort
                creatingSession = true
                Thread(
                    {
                        var refusedReason: String? = null
                        val newId = try {
                            active.createSession(
                                place = placeRef,
                                text = "",
                                modelId = modelId,
                                effort = effort,
                                voice = prepared.voiceNote,
                            )
                        } catch (e: OrtziException) {
                            refusedReason = exceptionMessage(e)
                            null
                        }
                        postMain {
                            if (gen != coreGeneration || sendGen != voiceSendGeneration) {
                                creatingSession = false
                                return@postMain
                            }
                            creatingSession = false
                            if (newId != null) {
                                voiceController.onSendSucceeded()
                                voiceRecording = null
                                drafts = drafts - placeKey
                                activeDraft = null
                                searchOpen = false
                                closedForBackground = false
                                editingQueuedId = null
                                openConversationId = newId
                                if (conversation?.id != newId) {
                                    safeCore {
                                        conversation = active.conversation(newId)
                                    }
                                }
                                ensureProjectVisible(place.botId, place.projectId)
                            } else {
                                voiceController.onSendFailed()
                                voiceRecording = voiceController.state
                                if (refusedReason != null) {
                                    showRefused(refusedReason)
                                }
                            }
                        }
                    },
                    "ortzi-send-voice-draft",
                ).apply {
                    isDaemon = true
                    start()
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
        var current = conversation ?: return
        for (patch in patches) {
            val result = PatchApplier.apply(current, patch)
            if (result is PatchResult.Applied) {
                current = result.conversation
            }
        }
        conversation = current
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

    private inline fun runIntent(block: () -> Unit): Boolean {
        return try {
            block()
            true
        } catch (e: OrtziException.Refused) {
            showRefused(e.reason)
            false
        } catch (_: OrtziException) {
            false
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

    private fun closeCoreQuietly(target: OrtziCore?) {
        if (target == null) return
        try {
            target.close()
        } catch (_: Throwable) {
        }
    }

    private fun loadSet(key: String): Set<String> =
        prefs.getStringSet(key, emptySet())?.toSet().orEmpty()

    private fun saveSet(key: String, values: Set<String>) {
        prefs.edit().putStringSet(key, values.toSet()).apply()
    }

    companion object {
        private const val PREFS_NAME = "ortzi_ui_state"
        private const val KEY_OPEN_BOTS = "open_bots"
        private const val KEY_COLLAPSED_PROJECTS = "collapsed_projects"
    }
}
