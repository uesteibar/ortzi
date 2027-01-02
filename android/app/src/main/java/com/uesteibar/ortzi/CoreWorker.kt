package com.uesteibar.ortzi

import com.uesteibar.ortzi.ui.PictureSource
import uniffi.ortzi_core.Approval
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelList
import uniffi.ortzi_core.ModelPrefs
import uniffi.ortzi_core.OrtziCore
import uniffi.ortzi_core.PictureContent
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.Places
import uniffi.ortzi_core.PushApp
import uniffi.ortzi_core.PushSettingsView
import uniffi.ortzi_core.PushStatus
import uniffi.ortzi_core.PushSwitch
import uniffi.ortzi_core.Roster
import uniffi.ortzi_core.SearchResults
import uniffi.ortzi_core.SlashList
import uniffi.ortzi_core.TextRange
import uniffi.ortzi_core.TakenBack
import uniffi.ortzi_core.VoiceNote
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.Future

/**
 * Single-threaded FIFO worker that keeps core calls off the main thread while preserving
 * submission order (e.g. two sends made one after the other reach the core in that order).
 */
internal class CoreCommandWorker(
    private val threadName: String = "ortzi-core-worker",
) {
    private val executor: ExecutorService = Executors.newSingleThreadExecutor { runnable ->
        Thread(runnable, threadName).apply {
            isDaemon = true
        }
    }

    fun enqueue(task: () -> Unit): Future<*> = executor.submit {
        try {
            task()
        } catch (_: Throwable) {
            // Keep the single worker alive even if a task throws unexpectedly.
        }
    }

    fun shutdown() {
        executor.shutdown()
    }
}

/**
 * Thin seam over [OrtziCore] so tests can wrap or substitute a slow core double without touching
 * production core logic.
 */
internal interface CoreClient : PictureSource {
    /** From any thread: pictures are not read on the worker, behind what it has to do. */
    override fun picture(id: String): PictureContent

    /** From a thread of its own: it blocks until the file is whole. */
    fun getFile(conversationId: String, itemId: String, fileId: String, path: String)
    fun stopFile(fileId: String)
    fun showPicture(conversationId: String, itemId: String, fileId: String)
    fun wake()
    fun retryConnection()
    fun pause()
    fun resume()
    fun refreshQuota()
    fun roster(): Roster
    fun conversation(conversationId: String): Conversation
    fun search(query: String): SearchResults
    fun searchMessages(query: String)
    fun findOlder(conversationId: String, text: String): String?
    fun findMarks(text: String, words: String): List<TextRange>
    fun places(query: String): Places
    fun slash(text: String, conversationId: String? = null, botId: String? = null): SlashList
    fun models(
        query: String,
        botId: String? = null,
        conversationId: String? = null,
        all: Boolean = false,
        inUse: String? = null,
    ): ModelList
    fun keepModel(modelId: String, kept: Boolean)
    fun draft(place: PlaceRef): Draft
    fun openConversation(conversationId: String)
    fun loadOlder(conversationId: String)
    fun closeConversation(conversationId: String)
    fun send(
        conversationId: String,
        text: String,
        voice: VoiceNote? = null,
        attachments: List<Attachment> = emptyList(),
    )
    /** A message that did not go: it goes again, goes away, or goes back into the composer. */
    fun retry(conversationId: String, itemId: String)
    fun discard(conversationId: String, itemId: String)
    /** What a widget of a reply asks the bot, in a turn with no bubble. */
    fun widgetSend(conversationId: String, itemId: String, text: String)
    fun takeBack(conversationId: String, itemId: String, filesInComposer: UInt): TakenBack

    fun queue(conversationId: String, text: String)
    fun editQueued(conversationId: String, messageId: String, text: String)
    fun removeQueued(conversationId: String, messageId: String)
    fun stop(conversationId: String)
    fun stopTask(conversationId: String, taskId: String)
    fun resumeQueue(conversationId: String)
    fun answerApproval(conversationId: String, requestId: String, decision: ApprovalDecision)
    fun answerQuestion(conversationId: String, requestId: String, answer: String)
    fun answerChoices(conversationId: String, requestId: String, choices: List<String>)
    fun answerSecret(conversationId: String, requestId: String, value: String)
    fun answerLogin(conversationId: String, requestId: String, identifier: String, password: String)
    fun answerConnection(conversationId: String, requestId: String, values: Map<String, String>)
    fun skipRequest(conversationId: String, requestId: String)
    fun foldRequest(conversationId: String, requestId: String, folded: Boolean)
    fun setModel(conversationId: String, modelId: String)
    fun setEffort(conversationId: String, effort: Effort)
    fun confirmModel(conversationId: String)
    fun setApproval(conversationId: String, approval: Approval)
    fun archive(conversationId: String)
    fun restore(conversationId: String)
    fun renameSession(conversationId: String, title: String)
    fun setPinnedBots(botIds: List<String>)
    fun setSessionPinned(conversationId: String, pinned: Boolean)
    fun setModelPrefs(prefs: ModelPrefs)
    fun markUnread(conversationId: String)
    fun markRead(conversationId: String)
    fun createSession(
        place: PlaceRef,
        text: String,
        modelId: String?,
        effort: Effort?,
        voice: VoiceNote? = null,
        attachments: List<Attachment> = emptyList(),
        approval: Approval? = null,
    ): String

    fun forgetRoster()
    fun configurePush(daemonUrl: String?, deviceId: String, app: PushApp)
    fun pushStatus(daemonUrl: String): PushStatus
    fun registerPushDevice(
        daemonUrl: String,
        deviceId: String,
        endpoint: String,
        p256dh: String,
        auth: String,
        name: String,
    )
    fun unregisterPushDevice(daemonUrl: String, deviceId: String)
    fun reportFront(inFront: Boolean)
    fun reportInput()
    fun reportOpen(conversationId: String?)
    fun othersActive(): Boolean
    fun pushSettings(): PushSettingsView
    fun refreshPushSettings(): PushSettingsView
    fun setBotPushSetting(botId: String, switch: PushSwitch, enabled: Boolean): PushSettingsView
    fun close()
}

internal class RealCoreClient(
    private val raw: OrtziCore,
) : CoreClient {
    override fun picture(id: String): PictureContent = raw.picture(id)
    override fun getFile(conversationId: String, itemId: String, fileId: String, path: String) =
        raw.getFile(conversationId, itemId, fileId, path)
    override fun stopFile(fileId: String) = raw.stopFile(fileId)
    override fun showPicture(conversationId: String, itemId: String, fileId: String) =
        raw.showPicture(conversationId, itemId, fileId)
    override fun wake() = raw.wake()
    override fun retryConnection() = raw.retryConnection()
    override fun pause() = raw.pause()
    override fun resume() = raw.resume()
    override fun refreshQuota() = raw.refreshQuota()
    override fun roster(): Roster = raw.roster()
    override fun conversation(conversationId: String): Conversation = raw.conversation(conversationId)
    override fun search(query: String): SearchResults = raw.search(query)
    override fun searchMessages(query: String) = raw.searchMessages(query)
    override fun findOlder(conversationId: String, text: String): String? =
        raw.findOlder(conversationId, text)
    override fun findMarks(text: String, words: String): List<TextRange> =
        raw.findMarks(listOf(text), words).single()
    override fun places(query: String): Places = raw.places(query)
    override fun slash(text: String, conversationId: String?, botId: String?): SlashList =
        raw.slash(text, conversationId, botId)
    override fun models(
        query: String,
        botId: String?,
        conversationId: String?,
        all: Boolean,
        inUse: String?,
    ): ModelList = raw.models(query, botId, conversationId, all, inUse)
    override fun keepModel(modelId: String, kept: Boolean) = raw.keepModel(modelId, kept)
    override fun draft(place: PlaceRef): Draft = raw.draft(place)
    override fun openConversation(conversationId: String) = raw.openConversation(conversationId)
    override fun loadOlder(conversationId: String) = raw.loadOlder(conversationId)
    override fun closeConversation(conversationId: String) = raw.closeConversation(conversationId)
    override fun send(
        conversationId: String,
        text: String,
        voice: VoiceNote?,
        attachments: List<Attachment>,
    ) = raw.send(conversationId, text, voice, attachments)

    override fun retry(conversationId: String, itemId: String) = raw.retry(conversationId, itemId)
    override fun discard(conversationId: String, itemId: String) = raw.discard(conversationId, itemId)
    override fun widgetSend(conversationId: String, itemId: String, text: String) =
        raw.widgetSend(conversationId, itemId, text)
    override fun takeBack(conversationId: String, itemId: String, filesInComposer: UInt): TakenBack =
        raw.takeBack(conversationId, itemId, filesInComposer)

    override fun queue(conversationId: String, text: String) = raw.queue(conversationId, text)
    override fun editQueued(conversationId: String, messageId: String, text: String) =
        raw.editQueued(conversationId, messageId, text)

    override fun removeQueued(conversationId: String, messageId: String) =
        raw.removeQueued(conversationId, messageId)

    override fun stop(conversationId: String) = raw.stop(conversationId)
    override fun stopTask(conversationId: String, taskId: String) =
        raw.stopTask(conversationId, taskId)
    override fun resumeQueue(conversationId: String) = raw.resumeQueue(conversationId)
    override fun answerApproval(conversationId: String, requestId: String, decision: ApprovalDecision) =
        raw.answerApproval(conversationId, requestId, decision)

    override fun answerQuestion(conversationId: String, requestId: String, answer: String) =
        raw.answerQuestion(conversationId, requestId, answer)

    override fun answerChoices(conversationId: String, requestId: String, choices: List<String>) =
        raw.answerChoices(conversationId, requestId, choices)

    override fun answerSecret(conversationId: String, requestId: String, value: String) =
        raw.answerSecret(conversationId, requestId, value)

    override fun answerLogin(
        conversationId: String,
        requestId: String,
        identifier: String,
        password: String,
    ) = raw.answerLogin(conversationId, requestId, identifier, password)

    override fun answerConnection(
        conversationId: String,
        requestId: String,
        values: Map<String, String>,
    ) = raw.answerConnection(conversationId, requestId, values)

    override fun foldRequest(conversationId: String, requestId: String, folded: Boolean) =
        raw.foldRequest(conversationId, requestId, folded)

    override fun skipRequest(conversationId: String, requestId: String) =
        raw.skipRequest(conversationId, requestId)

    override fun setModel(conversationId: String, modelId: String) = raw.setModel(conversationId, modelId)
    override fun setEffort(conversationId: String, effort: Effort) = raw.setEffort(conversationId, effort)
    override fun confirmModel(conversationId: String) = raw.confirmModel(conversationId)
    override fun setApproval(conversationId: String, approval: Approval) =
        raw.setApproval(conversationId, approval)
    override fun archive(conversationId: String) = raw.archive(conversationId)
    override fun restore(conversationId: String) = raw.restore(conversationId)
    override fun renameSession(conversationId: String, title: String) =
        raw.renameSession(conversationId, title)

    override fun setPinnedBots(botIds: List<String>) = raw.setPinnedBots(botIds)
    override fun setSessionPinned(conversationId: String, pinned: Boolean) =
        raw.setSessionPinned(conversationId, pinned)
    override fun setModelPrefs(prefs: ModelPrefs) = raw.setModelPrefs(prefs)
    override fun markUnread(conversationId: String) = raw.markUnread(conversationId)
    override fun markRead(conversationId: String) = raw.markRead(conversationId)
    override fun createSession(
        place: PlaceRef,
        text: String,
        modelId: String?,
        effort: Effort?,
        voice: VoiceNote?,
        attachments: List<Attachment>,
        approval: Approval?,
    ): String = raw.createSession(place, text, modelId, effort, voice, attachments, approval)

    override fun forgetRoster() = raw.forgetRoster()
    override fun configurePush(daemonUrl: String?, deviceId: String, app: PushApp) =
        raw.configurePush(daemonUrl, deviceId, app)
    override fun pushStatus(daemonUrl: String): PushStatus = raw.pushStatus(daemonUrl)
    override fun registerPushDevice(
        daemonUrl: String,
        deviceId: String,
        endpoint: String,
        p256dh: String,
        auth: String,
        name: String,
    ) = raw.registerPushDevice(daemonUrl, deviceId, endpoint, p256dh, auth, name)
    override fun unregisterPushDevice(daemonUrl: String, deviceId: String) =
        raw.unregisterPushDevice(daemonUrl, deviceId)
    override fun reportFront(inFront: Boolean) = raw.reportFront(inFront)
    override fun reportInput() = raw.reportInput()
    override fun reportOpen(conversationId: String?) = raw.reportOpen(conversationId)
    override fun othersActive(): Boolean = raw.othersActive()
    override fun pushSettings(): PushSettingsView = raw.pushSettings()
    override fun refreshPushSettings(): PushSettingsView = raw.refreshPushSettings()
    override fun setBotPushSetting(
        botId: String,
        switch: PushSwitch,
        enabled: Boolean,
    ): PushSettingsView = raw.setBotPushSetting(botId, switch, enabled)
    override fun close() = raw.close()
}
