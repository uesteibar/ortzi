package com.uesteibar.ortzi

import android.content.Context
import android.content.SharedPreferences
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.ortzi_core.ApprovalDecision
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

data class ActiveDraft(
    val draft: Draft,
    val modelId: String,
    val modelName: String,
    val effort: Effort,
    val returnToConversationId: String? = null,
)

data class SnackbarNotice(
    val id: Long,
    val label: String,
    val title: String,
    val undoConversationId: String?,
)

/**
 * Owns the single [OrtziCore] instance, applies patches on the main thread, and persists the small
 * screen-only state (which bots are open, which projects are collapsed).
 */
class OrtziState(context: Context) {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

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

    private var closedForBackground = false
    private var creatingSession = false

    private val listener = object : CoreListener {
        override fun rosterChanged(roster: Roster) {
            postMain {
                if (PatchApplier.shouldAcceptRoster(this@OrtziState.roster, roster)) {
                    this@OrtziState.roster = roster
                }
            }
        }

        override fun conversationOpened(conversation: Conversation) {
            postMain {
                if (creatingSession || openConversationId == conversation.id) {
                    openConversationId = conversation.id
                    this@OrtziState.conversation = conversation
                    if (conversation.kind == ConversationKind.SESSION) {
                        ensureProjectVisible(conversation.botId, conversation.projectId)
                    }
                }
            }
        }

        override fun conversationChanged(patch: ConversationPatch) {
            postMain {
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
                        if (id != null && id == patch.conversationId) {
                            safeCore { core.openConversation(id) }
                        }
                    }
                }
            }
        }
    }

    private val core: OrtziCore = OrtziCore.fixture(listener)

    init {
        safeCore {
            val initial = core.roster()
            if (PatchApplier.shouldAcceptRoster(roster, initial)) {
                roster = initial
            }
        }
    }

    fun openSearch() {
        searchOpen = true
    }

    fun closeSearch() {
        searchOpen = false
    }

    fun search(query: String): SearchResults = core.search(query)

    fun openPlaceSheet() {
        showPlaceSheet = true
    }

    fun closePlaceSheet() {
        showPlaceSheet = false
    }

    fun places(query: String): Places = core.places(query)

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

    fun models(query: String): ModelList = core.models(query)

    fun selectModel(model: ModelOption) {
        showModelSheet = false
        val convId = openConversationId
        if (convId != null) {
            safeCore { core.setModel(convId, model.id) }
        } else if (activeDraft != null) {
            setDraftModel(model.id, model.name)
        }
    }

    fun selectEffort(effort: Effort) {
        val convId = openConversationId
        if (convId != null) {
            safeCore { core.setEffort(convId, effort) }
        } else if (activeDraft != null) {
            setDraftEffort(effort)
        }
    }

    fun dismissSnackbar() {
        snackbar = null
    }

    fun archiveConversation(conversationId: String, title: String): Boolean {
        return try {
            core.archive(conversationId)
            showSnackbar(
                label = "Archived",
                title = title,
                undoConversationId = conversationId,
            )
            true
        } catch (e: OrtziException.Refused) {
            showSnackbar(
                label = e.reason,
                title = "",
                undoConversationId = null,
            )
            false
        } catch (_: OrtziException) {
            false
        }
    }

    fun undoArchive() {
        val id = snackbar?.undoConversationId ?: return
        snackbar = null
        safeCore { core.restore(id) }
    }

    fun toggleUnread(conversationId: String, currentlyUnread: Boolean) {
        safeCore {
            if (currentlyUnread) {
                core.markRead(conversationId)
            } else {
                core.markUnread(conversationId)
            }
        }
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
        val previous = openConversationId
        if (previous != null) {
            safeCore { core.closeConversation(previous) }
        }
        val fetched = try {
            core.draft(place)
        } catch (_: OrtziException) {
            return
        }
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
        val fetched = try {
            core.draft(place)
        } catch (_: OrtziException) {
            return
        }
        val oldKey = Formatting.draftPlaceKey(current.draft.place.botId, current.draft.place.projectId)
        val newKey = Formatting.draftPlaceKey(fetched.place.botId, fetched.place.projectId)
        if (oldKey != newKey) {
            val typed = draftFor(oldKey)
            drafts = drafts - oldKey + (newKey to typed)
        }
        activeDraft = current.copy(draft = fetched)
    }

    fun closeDraft() {
        val current = activeDraft ?: return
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
        activeDraft = current.copy(modelId = modelId, modelName = modelName)
    }

    fun setDraftEffort(effort: Effort) {
        val current = activeDraft ?: return
        activeDraft = current.copy(effort = effort)
    }

    fun sendDraft() {
        val current = activeDraft ?: return
        val place = current.draft.place
        val placeKey = Formatting.draftPlaceKey(place.botId, place.projectId)
        val text = draftFor(placeKey).trim()
        if (text.isEmpty()) return

        creatingSession = true
        val newId = try {
            core.createSession(
                place = PlaceRef(botId = place.botId, projectId = place.projectId),
                text = text,
                modelId = current.modelId,
                effort = current.effort,
            )
        } catch (_: OrtziException) {
            null
        } finally {
            creatingSession = false
        }

        if (newId != null) {
            drafts = drafts - placeKey
            activeDraft = null
            searchOpen = false
            closedForBackground = false
            editingQueuedId = null
            openConversationId = newId
            if (conversation?.id != newId) {
                safeCore {
                    conversation = core.conversation(newId)
                }
            }
            ensureProjectVisible(place.botId, place.projectId)
        }
    }

    fun openConversation(conversationId: String) {
        val previous = openConversationId
        if (previous != null && previous != conversationId) {
            safeCore { core.closeConversation(previous) }
        }
        searchOpen = false
        activeDraft = null
        closedForBackground = false
        editingQueuedId = null
        openConversationId = conversationId
        conversation = null
        safeCore { core.openConversation(conversationId) }
    }

    fun closeConversation() {
        val current = openConversationId ?: return
        editingQueuedId = null
        openConversationId = null
        conversation = null
        closedForBackground = false
        safeCore { core.closeConversation(current) }
    }

    fun onBackground() {
        val current = openConversationId ?: return
        if (!closedForBackground) {
            closedForBackground = true
            safeCore { core.closeConversation(current) }
        }
    }

    fun onForeground() {
        if (closedForBackground) {
            closedForBackground = false
            val current = openConversationId ?: return
            safeCore { core.openConversation(current) }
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
        val text = draftFor(conversationId).trim()
        val editingId = editingQueuedId
        if (editingId != null) {
            if (text.isEmpty()) {
                safeCore { core.removeQueued(conversationId, editingId) }
            } else {
                safeCore { core.editQueued(conversationId, editingId, text) }
            }
            editingQueuedId = null
            updateDraft(conversationId, "")
            return
        }
        val running = conversation?.composer?.turnRunning == true
        if (text.isEmpty()) {
            if (running) {
                safeCore { core.stop(conversationId) }
            }
            return
        }
        updateDraft(conversationId, "")
        safeCore { core.send(conversationId, text) }
    }

    fun queueComposer(conversationId: String) {
        val text = draftFor(conversationId).trim()
        if (text.isEmpty()) return
        editingQueuedId = null
        updateDraft(conversationId, "")
        safeCore { core.queue(conversationId, text) }
    }

    fun removeQueued(conversationId: String, messageId: String) {
        if (editingQueuedId == messageId) {
            editingQueuedId = null
            updateDraft(conversationId, "")
        }
        safeCore { core.removeQueued(conversationId, messageId) }
    }

    fun resumeQueue(conversationId: String) {
        safeCore { core.resumeQueue(conversationId) }
    }

    fun answerApproval(conversationId: String, requestId: String, decision: ApprovalDecision) {
        safeCore { core.answerApproval(conversationId, requestId, decision) }
    }

    fun answerQuestion(conversationId: String, requestId: String, answer: String) {
        val trimmed = answer.trim()
        if (trimmed.isEmpty()) return
        safeCore { core.answerQuestion(conversationId, requestId, trimmed) }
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

    private inline fun safeCore(block: () -> Unit) {
        try {
            block()
        } catch (_: OrtziException) {
            // Fixture / core refusals are non-fatal here.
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
