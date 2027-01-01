package com.uesteibar.ortzi

import androidx.compose.ui.text.LinkAnnotation
import com.uesteibar.ortzi.ui.FacePathGeometry
import com.uesteibar.ortzi.ui.formatInlineMarkdown
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.Archive
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationKind
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part
import uniffi.ortzi_core.Place
import uniffi.ortzi_core.Pin
import uniffi.ortzi_core.Queue
import uniffi.ortzi_core.QueuedMessage
import uniffi.ortzi_core.Request
import uniffi.ortzi_core.Roster
import uniffi.ortzi_core.StatusLine
import uniffi.ortzi_core.Step
import uniffi.ortzi_core.Task
import uniffi.ortzi_core.TaskKind
import java.time.ZoneOffset

private val OFFERED = listOf(ApprovalDecision.DENY, ApprovalDecision.ALLOW_ONCE)

class PatchApplierTest {

    private fun sampleConversation(
        id: String = "s_mer378",
        revision: ULong = 5UL,
        items: List<Item> = listOf(
            Item("i1", 1000L, ItemBody.User("Hello", steer = false, voiceSeconds = null, files = emptyList())),
            Item("i2", 2000L, ItemBody.Reply("Working on ", streaming = true, to = null)),
        ),
    ): Conversation = Conversation(
        id = id,
        revision = revision,
        kind = ConversationKind.SESSION,
        botId = "orbit",
        botName = "Orbit",
        face = Face(FaceShape.CIRCLE, "#7a5af5", emptyList(), null),
        projectId = "p_meridian",
        projectName = "Meridian",
        title = "MER-378 · Saved views: server",
        path = "Orbit › Meridian",
        items = items,
        hasOlder = false,
        firstNewItemId = null,
        status = StatusLine("make test", true, "Running a command", 1000L, listOf(step("1", "make test"))),
        queue = Queue(held = false, messages = emptyList()),
        request = null,
        requestFolded = false,
        composer = Composer("anthropic/opus-5.6", "Opus 5.6", Effort.HIGH, turnRunning = true),
        archive = Archive(archived = false, allowed = false, reason = "Working. Stop it first"),
        pin = Pin(pinned = false, allowed = true),
        tasks = emptyList(),
    )

    private fun step(id: String, line: String, endedMs: Long? = null) =
        Step(id, command = true, line, text = null, textCut = false, startedMs = 1000L, endedMs, failed = false)

    @Test
    fun changesTheWordsOfTheStatusLineAndSingleSteps() {
        val conv = sampleConversation(revision = 5UL)
        val over = step("1", "make test", endedMs = 3000L)
        val next = step("2", "make docs")

        val applied = PatchApplier.applyBatch(
            conv,
            listOf(
                ConversationPatch(conv.id, 6UL, Change.StepsChanged(listOf(over, next))),
                ConversationPatch(conv.id, 7UL, Change.StatusSaid("Writing the reply", false, "Writing the reply")),
            ),
        ) as PatchResult.Applied

        assertEquals(
            StatusLine("Writing the reply", false, "Writing the reply", 1000L, listOf(over, next)),
            applied.conversation.status,
        )
    }

    @Test
    fun appliesPinChanged() {
        val conv = sampleConversation(revision = 5UL)
        val pinned = Pin(pinned = true, allowed = true)

        val applied = PatchApplier.apply(
            conv,
            ConversationPatch(conv.id, 6UL, Change.PinChanged(pinned)),
        ) as PatchResult.Applied

        assertEquals(pinned, applied.conversation.pin)
    }

    @Test
    fun ignoresPatchWhenNoConversationOrDifferentId() {
        val patch = ConversationPatch("s_other", 6UL, Change.StatusChanged(null))
        assertEquals(PatchResult.Ignored, PatchApplier.apply(null, patch))
        assertEquals(PatchResult.Ignored, PatchApplier.apply(sampleConversation(), patch))
    }

    @Test
    fun ignoresOldOrDuplicateRevision() {
        val conv = sampleConversation(revision = 5UL)
        val older = ConversationPatch(conv.id, 4UL, Change.StatusChanged(null))
        val same = ConversationPatch(conv.id, 5UL, Change.StatusChanged(null))
        assertEquals(PatchResult.Ignored, PatchApplier.apply(conv, older))
        assertEquals(PatchResult.Ignored, PatchApplier.apply(conv, same))
    }

    @Test
    fun detectsRevisionGap() {
        val conv = sampleConversation(revision = 5UL)
        val skipped = ConversationPatch(conv.id, 7UL, Change.StatusChanged(null))
        assertEquals(PatchResult.Gap, PatchApplier.apply(conv, skipped))
    }

    @Test
    fun appliesItemAddedAndTextAppendedAndItemReplaced() {
        val conv0 = sampleConversation(revision = 5UL)

        val appended = PatchApplier.apply(
            conv0,
            ConversationPatch(conv0.id, 6UL, Change.TextAppended("i2", "it now.")),
        ) as PatchResult.Applied
        assertEquals(6UL, appended.conversation.revision)
        assertEquals(
            ItemBody.Reply("Working on it now.", streaming = true, to = null),
            appended.conversation.items[1].body,
        )

        val closed = Item("i2", 2000L, ItemBody.Reply("Working on it now.", streaming = false, to = null))
        val replaced = PatchApplier.apply(
            appended.conversation,
            ConversationPatch(conv0.id, 7UL, Change.ItemReplaced(closed)),
        ) as PatchResult.Applied
        assertEquals(closed, replaced.conversation.items[1])

        val steer = Item("i3", 3000L, ItemBody.User("Change plan", steer = true, voiceSeconds = null, files = emptyList()))
        val added = PatchApplier.apply(
            replaced.conversation,
            ConversationPatch(conv0.id, 8UL, Change.ItemAdded(steer)),
        ) as PatchResult.Applied
        assertEquals(3, added.conversation.items.size)
        assertEquals(steer, added.conversation.items[2])
    }

    @Test
    fun returnsGapWhenTextAppendedOrReplacedTargetsMissingItem() {
        val conv = sampleConversation(revision = 5UL)
        val missingAppend = ConversationPatch(conv.id, 6UL, Change.TextAppended("missing", "x"))
        val nonReplyAppend = ConversationPatch(conv.id, 6UL, Change.TextAppended("i1", "x"))
        val missingReplace = ConversationPatch(
            conv.id,
            6UL,
            Change.ItemReplaced(Item("missing", 0L, ItemBody.Receipt("Done"))),
        )
        assertEquals(PatchResult.Gap, PatchApplier.apply(conv, missingAppend))
        assertEquals(PatchResult.Gap, PatchApplier.apply(conv, nonReplyAppend))
        assertEquals(PatchResult.Gap, PatchApplier.apply(conv, missingReplace))
    }

    @Test
    fun appliesFieldReplacementsInOrder() {
        var conv = sampleConversation(revision = 0UL)
        val nextQueue = Queue(held = true, messages = listOf(QueuedMessage("q1", "Ship it")))
        val nextReq = Request.Approval("r1", "Run git push", "git push", "Remote behind", OFFERED, 5000L)
        val nextComposer = Composer("anthropic/opus-5.6", "Opus 5.6", Effort.LOW, turnRunning = false)
        val nextArchive = Archive(archived = false, allowed = true, reason = null)

        val patches = listOf(
            ConversationPatch(conv.id, 1UL, Change.StatusChanged(null)),
            ConversationPatch(conv.id, 2UL, Change.QueueChanged(nextQueue)),
            ConversationPatch(conv.id, 3UL, Change.RequestChanged(nextReq, folded = true)),
            ConversationPatch(conv.id, 4UL, Change.ComposerChanged(nextComposer)),
            ConversationPatch(conv.id, 5UL, Change.ArchiveChanged(nextArchive)),
        )
        for (p in patches) {
            conv = (PatchApplier.apply(conv, p) as PatchResult.Applied).conversation
        }
        assertEquals(5UL, conv.revision)
        assertNull(conv.status)
        assertEquals(nextQueue, conv.queue)
        assertEquals(nextReq, conv.request)
        assertTrue(conv.requestFolded)
        assertEquals(nextComposer, conv.composer)
        assertEquals(nextArchive, conv.archive)
    }

    @Test
    fun appendedTextGrowsTheLastPartToo() {
        val picture = Part.Unloaded("f1", "Picture from a.example", reason = null, loads = false)
        val reply = ItemBody.Reply(
            "One. Tw",
            parts = listOf(Part.Markdown("One."), picture, Part.Markdown("Tw")),
            streaming = true,
            to = null,
        )
        val conv = sampleConversation(revision = 5UL, items = listOf(Item("r1", 1000L, reply)))

        val applied = PatchApplier.apply(
            conv,
            ConversationPatch(conv.id, 6UL, Change.TextAppended("r1", "o.")),
        ) as PatchResult.Applied

        val body = applied.conversation.items.single().body as ItemBody.Reply
        assertEquals(listOf(Part.Markdown("One."), picture, Part.Markdown("Two.")), body.parts)
    }

    @Test
    fun appliesItemsInsertedAndOlderChangedAndDetectsMissingAnchor() {
        val conv0 = sampleConversation(revision = 5UL)
        val olderPage = listOf(
            Item("old_1", 100L, ItemBody.User("Older 1", steer = false, voiceSeconds = null, files = emptyList())),
            Item("old_2", 200L, ItemBody.Reply("Older reply 1", streaming = false, to = null)),
        )
        val prepended = PatchApplier.apply(
            conv0,
            ConversationPatch(conv0.id, 6UL, Change.ItemsInserted(olderPage, beforeItemId = "i1")),
        ) as PatchResult.Applied
        assertEquals(listOf("old_1", "old_2", "i1", "i2"), prepended.conversation.items.map { it.id })

        val middle = listOf(Item("mid_1", 1500L, ItemBody.Receipt("Approved")))
        val insertedMid = PatchApplier.apply(
            prepended.conversation,
            ConversationPatch(conv0.id, 7UL, Change.ItemsInserted(middle, beforeItemId = "i2")),
        ) as PatchResult.Applied
        assertEquals(listOf("old_1", "old_2", "i1", "mid_1", "i2"), insertedMid.conversation.items.map { it.id })

        val tail = listOf(
            Item("new_1", 3000L, ItemBody.User("Tail 1", steer = false, voiceSeconds = null, files = emptyList())),
            Item("new_2", 4000L, ItemBody.Reply("Tail 2", streaming = false, to = null)),
        )
        val appended = PatchApplier.apply(
            insertedMid.conversation,
            ConversationPatch(conv0.id, 8UL, Change.ItemsInserted(tail, beforeItemId = null)),
        ) as PatchResult.Applied
        assertEquals(
            listOf("old_1", "old_2", "i1", "mid_1", "i2", "new_1", "new_2"),
            appended.conversation.items.map { it.id },
        )

        val olderTrue = PatchApplier.apply(
            appended.conversation,
            ConversationPatch(conv0.id, 9UL, Change.OlderChanged(hasOlder = true)),
        ) as PatchResult.Applied
        assertTrue(olderTrue.conversation.hasOlder)

        val olderFalse = PatchApplier.apply(
            olderTrue.conversation,
            ConversationPatch(conv0.id, 10UL, Change.OlderChanged(hasOlder = false)),
        ) as PatchResult.Applied
        assertFalse(olderFalse.conversation.hasOlder)

        val missingAnchor = ConversationPatch(
            conv0.id,
            11UL,
            Change.ItemsInserted(olderPage, beforeItemId = "does_not_exist"),
        )
        assertEquals(PatchResult.Gap, PatchApplier.apply(olderFalse.conversation, missingAnchor))
    }

    @Test
    fun applyBatchAppliesHundredsOfPatchesInOnePassAndDetectsGaps() {
        val conv0 = sampleConversation(revision = 0UL, items = emptyList())
        val patches = ArrayList<ConversationPatch>(605)
        var rev = 0UL
        for (i in 1..600) {
            rev += 1UL
            patches.add(
                ConversationPatch(
                    conv0.id,
                    rev,
                    Change.ItemAdded(
                        Item("m_$i", i * 1000L, ItemBody.Reply("Part $i", streaming = i == 600, to = null)),
                    ),
                ),
            )
        }
        // Stale duplicate and wrong-conversation patch should be ignored inside the batch
        patches.add(ConversationPatch(conv0.id, 50UL, Change.OlderChanged(true)))
        patches.add(ConversationPatch("s_other", rev + 1UL, Change.OlderChanged(true)))
        rev += 1UL
        patches.add(ConversationPatch(conv0.id, rev, Change.TextAppended("m_600", " + streamed")))
        rev += 1UL
        patches.add(
            ConversationPatch(
                conv0.id,
                rev,
                Change.ItemsInserted(
                    listOf(Item("m_0", 0L, ItemBody.User("Earliest", steer = false, voiceSeconds = null, files = emptyList()))),
                    beforeItemId = "m_1",
                ),
            ),
        )
        rev += 1UL
        patches.add(ConversationPatch(conv0.id, rev, Change.OlderChanged(hasOlder = true)))

        val result = PatchApplier.applyBatch(conv0, patches) as PatchResult.Applied
        assertEquals(603UL, result.conversation.revision)
        assertEquals(601, result.conversation.items.size)
        assertEquals("m_0", result.conversation.items.first().id)
        assertEquals("m_600", result.conversation.items.last().id)
        assertEquals(
            ItemBody.Reply("Part 600 + streamed", streaming = true, to = null),
            result.conversation.items.last().body,
        )
        assertTrue(result.conversation.hasOlder)

        val gapBatch = listOf(
            ConversationPatch(conv0.id, 604UL, Change.OlderChanged(false)),
            ConversationPatch(conv0.id, 606UL, Change.StatusChanged(null)),
        )
        assertEquals(PatchResult.Gap, PatchApplier.applyBatch(result.conversation, gapBatch))
    }

    @Test
    fun appliesTitleChangedAndHandlesPeerAndReplyToItems() {
        val conv0 = sampleConversation(
            revision = 5UL,
            items = listOf(
                Item("p1", 1000L, ItemBody.Peer(from = "Juno", markdown = "Move the review?")),
                Item("r1", 2000L, ItemBody.Reply(markdown = "Yes, ", streaming = true, to = "Juno")),
            ),
        )
        val batch = listOf(
            ConversationPatch(conv0.id, 6UL, Change.TextAppended("r1", "moved to 15:00.")),
            ConversationPatch(conv0.id, 7UL, Change.TitleChanged("Afternoon review")),
        )
        val applied = PatchApplier.applyBatch(conv0, batch) as PatchResult.Applied
        assertEquals(7UL, applied.conversation.revision)
        assertEquals("Afternoon review", applied.conversation.title)
        assertEquals(
            ItemBody.Reply(markdown = "Yes, moved to 15:00.", streaming = true, to = "Juno"),
            applied.conversation.items[1].body,
        )
        // Appending text to a Peer item is invalid and signals a Gap
        val invalidPeerAppend = ConversationPatch(conv0.id, 8UL, Change.TextAppended("p1", "extra"))
        assertEquals(PatchResult.Gap, PatchApplier.apply(applied.conversation, invalidPeerAppend))
    }

    @Test
    fun appliesTasksChangedAndFormatsTaskCountAndPinnedBotsOrder() {
        val conv0 = sampleConversation(revision = 5UL)
        val t1 = Task("t1", TaskKind.PROCESS, "cargo test --workspace", "cargo test --workspace", false, 1000L, canStop = false)
        val t2 = Task("t2", TaskKind.SUBAGENT, "Review filters", "Review filters", false, 2000L, canStop = true)

        val added = PatchApplier.apply(
            conv0,
            ConversationPatch(conv0.id, 6UL, Change.TasksChanged(listOf(t1, t2))),
        ) as PatchResult.Applied
        assertEquals(listOf(t1, t2), added.conversation.tasks)
        assertEquals("2 tasks running", Formatting.formatRunningTasksLabel(added.conversation.tasks.size))

        val oneLeft = PatchApplier.apply(
            added.conversation,
            ConversationPatch(conv0.id, 7UL, Change.TasksChanged(listOf(t2))),
        ) as PatchResult.Applied
        assertEquals(listOf(t2), oneLeft.conversation.tasks)
        assertEquals("1 task running", Formatting.formatRunningTasksLabel(oneLeft.conversation.tasks.size))

        val cleared = PatchApplier.apply(
            oneLeft.conversation,
            ConversationPatch(conv0.id, 8UL, Change.TasksChanged(emptyList())),
        ) as PatchResult.Applied
        assertTrue(cleared.conversation.tasks.isEmpty())

        // Pinned bots order preservation and round-trip encoding
        val p1 = PinnedBotsPolicy.toggle(emptyList(), "civic")
        val p2 = PinnedBotsPolicy.toggle(p1, "juno")
        assertEquals(listOf("civic", "juno"), p2)
        val encoded = PinnedBotsPolicy.encode(p2)
        assertEquals(listOf("civic", "juno"), PinnedBotsPolicy.decode(encoded))
        val unpinned = PinnedBotsPolicy.toggle(p2, "civic")
        assertEquals(listOf("juno"), unpinned)
        assertEquals(emptyList<String>(), PinnedBotsPolicy.decode(null))
    }

    @Test
    fun rosterAcceptsOnlyEqualOrHigherRevision() {
        val r2 = Roster(revision = 2UL, needsYou = emptyList(), bots = emptyList())
        val r1 = Roster(revision = 1UL, needsYou = emptyList(), bots = emptyList())
        val r3 = Roster(revision = 3UL, needsYou = emptyList(), bots = emptyList())
        assertTrue(PatchApplier.shouldAcceptRoster(null, r2))
        assertFalse(PatchApplier.shouldAcceptRoster(r2, r1))
        assertTrue(PatchApplier.shouldAcceptRoster(r2, r2))
        assertTrue(PatchApplier.shouldAcceptRoster(r2, r3))
    }

    @Test
    fun formattingHelpersMatchMockConventions() {
        assertEquals(
            SessionTitleParts("MER-378", "Saved views: server"),
            Formatting.splitSessionTitle("MER-378 · Saved views: server"),
        )
        assertEquals(
            SessionTitleParts(null, "Protocol audit"),
            Formatting.splitSessionTitle("Protocol audit"),
        )
        assertEquals(listOf("Orbit", "Meridian"), Formatting.splitPath("Orbit › Meridian"))
        assertEquals("11m 02s", Formatting.formatElapsed(0L, (11 * 60 + 2) * 1000L))
        assertEquals("45s", Formatting.formatElapsed(0L, 45_000L))
        assertEquals("now", Formatting.formatWaiting(1000L, 20_000L))
        assertEquals("6 min", Formatting.formatWaiting(0L, 6 * 60_000L))
        assertEquals("23:41", Formatting.formatClock((23 * 3600 + 41 * 60) * 1000L, ZoneOffset.UTC))
        assertEquals("", Formatting.formatRelativeTime(0L, 1_000_000L, ZoneOffset.UTC))
    }

    @Test
    fun transcriptEmptyPolicyShowsLoadingBeforeItemsOnGatewayAndEmptyForPlaceholdersOrDemo() {
        // Items present or turn running -> neither loading nor empty
        assertEquals(
            TranscriptEmptyState.NONE,
            TranscriptEmptyPolicy.resolve(
                itemCount = 1,
                hasStatus = false,
                isGateway = true,
                conversationId = "s_123",
                settledEmpty = false,
            ),
        )
        assertEquals(
            TranscriptEmptyState.NONE,
            TranscriptEmptyPolicy.resolve(
                itemCount = 0,
                hasStatus = true,
                isGateway = true,
                conversationId = "s_123",
                settledEmpty = false,
            ),
        )
        // Demo mode -> immediately empty
        assertEquals(
            TranscriptEmptyState.EMPTY,
            TranscriptEmptyPolicy.resolve(
                itemCount = 0,
                hasStatus = false,
                isGateway = false,
                conversationId = "c_orbit",
                settledEmpty = false,
            ),
        )
        // Gateway placeholder bot chat -> immediately empty
        assertEquals(
            TranscriptEmptyState.EMPTY,
            TranscriptEmptyPolicy.resolve(
                itemCount = 0,
                hasStatus = false,
                isGateway = true,
                conversationId = "chat:default",
                settledEmpty = false,
            ),
        )
        // Gateway real conversation with no items yet -> quiet loading line, not empty
        assertEquals(
            TranscriptEmptyState.LOADING,
            TranscriptEmptyPolicy.resolve(
                itemCount = 0,
                hasStatus = false,
                isGateway = true,
                conversationId = "20261229_abc",
                settledEmpty = false,
            ),
        )
        // Gateway real conversation settled empty -> empty
        assertEquals(
            TranscriptEmptyState.EMPTY,
            TranscriptEmptyPolicy.resolve(
                itemCount = 0,
                hasStatus = false,
                isGateway = true,
                conversationId = "20261229_abc",
                settledEmpty = true,
            ),
        )
    }

    @Test
    fun composerPolicyFollowsFiveSlotRulesAndStaysCalmUnderWaitingRequest() {
        val approval = Request.Approval("r1", "Orbit wants to run a command", "git push", "Force push", OFFERED, 1000L)
        val question = Request.Question("r2", "Which colour?", listOf("red", "blue"), false, null, 1000L)

        // 1. No turn runs, composer empty: microphone only, no send button
        val idleEmpty = ComposerPolicy.resolve(
            botName = "Civic",
            turnRunning = false,
            request = null,
            isEditingQueued = false,
            hasText = false,
        )
        assertEquals(ComposerActionMode.SEND, idleEmpty.mode)
        assertEquals("Message Civic", idleEmpty.placeholder)
        assertFalse(idleEmpty.showQueueButton)
        assertTrue(idleEmpty.showMicButton)
        assertFalse(idleEmpty.showActionButton)
        assertFalse(idleEmpty.actionEnabled)

        // 2. No turn runs, text typed: send button in microphone's place, no microphone
        val idleTyped = ComposerPolicy.resolve(
            botName = "Civic",
            turnRunning = false,
            request = null,
            isEditingQueued = false,
            hasText = true,
        )
        assertEquals(ComposerActionMode.SEND, idleTyped.mode)
        assertFalse(idleTyped.showQueueButton)
        assertFalse(idleTyped.showMicButton)
        assertTrue(idleTyped.showActionButton)
        assertTrue(idleTyped.actionEnabled)

        // 3. Turn runs, composer empty: microphone and Stop
        val steerEmpty = ComposerPolicy.resolve(
            botName = "Orbit",
            turnRunning = true,
            request = null,
            isEditingQueued = false,
            hasText = false,
        )
        assertEquals(ComposerActionMode.STOP, steerEmpty.mode)
        assertEquals("Steer Orbit", steerEmpty.placeholder)
        assertFalse(steerEmpty.showQueueButton)
        assertTrue(steerEmpty.showMicButton)
        assertTrue(steerEmpty.showActionButton)
        assertTrue(steerEmpty.actionEnabled)

        // 4. Turn runs, text typed: Steer and Queue, no microphone
        val steerTyped = ComposerPolicy.resolve(
            botName = "Orbit",
            turnRunning = true,
            request = null,
            isEditingQueued = false,
            hasText = true,
        )
        assertEquals(ComposerActionMode.STEER, steerTyped.mode)
        assertEquals("Steer Orbit", steerTyped.placeholder)
        assertTrue(steerTyped.showQueueButton)
        assertFalse(steerTyped.showMicButton)
        assertTrue(steerTyped.showActionButton)
        assertTrue(steerTyped.actionEnabled)

        // 5. Waiting approval or question follows rules 1 (empty -> mic, no send) and 2 (typed -> send, no mic)
        val approvalEmpty = ComposerPolicy.resolve(
            botName = "Orbit",
            turnRunning = true,
            request = approval,
            isEditingQueued = false,
            hasText = false,
        )
        assertEquals(ComposerActionMode.SEND, approvalEmpty.mode)
        assertEquals("Message Orbit", approvalEmpty.placeholder)
        assertFalse(approvalEmpty.showQueueButton)
        assertTrue(approvalEmpty.showMicButton)
        assertFalse(approvalEmpty.showActionButton)
        assertFalse(approvalEmpty.actionEnabled)

        val approvalTyped = ComposerPolicy.resolve(
            botName = "Orbit",
            turnRunning = true,
            request = approval,
            isEditingQueued = false,
            hasText = true,
        )
        assertEquals(ComposerActionMode.SEND, approvalTyped.mode)
        assertFalse(approvalTyped.showQueueButton)
        assertFalse(approvalTyped.showMicButton)
        assertTrue(approvalTyped.showActionButton)
        assertTrue(approvalTyped.actionEnabled)

        val questionEmpty = ComposerPolicy.resolve(
            botName = "Juno",
            turnRunning = true,
            request = question,
            isEditingQueued = false,
            hasText = false,
        )
        assertEquals(ComposerActionMode.SEND, questionEmpty.mode)
        assertEquals("Message Juno", questionEmpty.placeholder)
        assertFalse(questionEmpty.showQueueButton)
        assertTrue(questionEmpty.showMicButton)
        assertFalse(questionEmpty.showActionButton)
        assertFalse(questionEmpty.actionEnabled)

        val questionTyped = ComposerPolicy.resolve(
            botName = "Juno",
            turnRunning = true,
            request = question,
            isEditingQueued = false,
            hasText = true,
        )
        assertEquals(ComposerActionMode.SEND, questionTyped.mode)
        assertEquals("Message Juno", questionTyped.placeholder)
        assertFalse(questionTyped.showQueueButton)
        assertFalse(questionTyped.showMicButton)
        assertTrue(questionTyped.showActionButton)
        assertTrue(questionTyped.actionEnabled)

        // Editing queued message takes precedence even under a waiting request
        val editing = ComposerPolicy.resolve(
            botName = "Orbit",
            turnRunning = true,
            request = approval,
            isEditingQueued = true,
            hasText = true,
        )
        assertEquals(ComposerActionMode.SAVE, editing.mode)
        assertEquals("Edit queued message", editing.placeholder)
        assertFalse(editing.showQueueButton)
        assertFalse(editing.showMicButton)
        assertTrue(editing.showActionButton)
        assertTrue(editing.actionEnabled)
    }

    @Test
    fun draftRefreshPolicyLearnsListedModelAndPreservesUserChoices() {
        val place = Place(
            botId = "alpha",
            botName = "alpha",
            face = Face(FaceShape.CIRCLE, "#7a5af5", emptyList(), null),
            projectId = "p-atlas",
            projectName = "Atlas",
            label = "alpha › Atlas",
        )
        val beforeModels = Draft(
            place = place,
            composer = Composer(modelId = "", modelName = "", effort = Effort.HIGH, turnRunning = false),
        )
        val afterModels = Draft(
            place = place,
            composer = Composer(
                modelId = "custom/fake-model",
                modelName = "fake-model",
                effort = Effort.HIGH,
                turnRunning = false,
            ),
        )

        // 1. Draft opened before models were listed learns the model when roster arrives
        val initial = ActiveDraft(
            draft = beforeModels,
            modelId = "",
            modelName = "",
            effort = Effort.HIGH,
            returnToConversationId = "s_prev",
        )
        val learned = DraftRefreshPolicy.merge(initial, afterModels)
        assertEquals("custom/fake-model", learned.modelId)
        assertEquals("fake-model", learned.modelName)
        assertEquals(Effort.HIGH, learned.effort)
        assertEquals("s_prev", learned.returnToConversationId)
        assertFalse(learned.modelPicked)
        assertFalse(learned.effortPicked)

        // 2. If the user already picked an effort before models arrived, the model is learned and effort stays
        val pickedEffort = initial.copy(effort = Effort.LOW, effortPicked = true)
        val learnedWithEffort = DraftRefreshPolicy.merge(pickedEffort, afterModels)
        assertEquals("custom/fake-model", learnedWithEffort.modelId)
        assertEquals("fake-model", learnedWithEffort.modelName)
        assertEquals(Effort.LOW, learnedWithEffort.effort)
        assertTrue(learnedWithEffort.effortPicked)

        // 3. If the user already picked a model, a later roster refresh does not overwrite it
        val pickedModel = learned.copy(
            modelId = "anthropic/sonnet-5.6",
            modelName = "Sonnet 5.6",
            modelPicked = true,
        )
        val keptModel = DraftRefreshPolicy.merge(pickedModel, afterModels)
        assertEquals("anthropic/sonnet-5.6", keptModel.modelId)
        assertEquals("Sonnet 5.6", keptModel.modelName)
        assertTrue(keptModel.modelPicked)

        // 4. A refresh with an empty model does not erase an already known model
        val keptOnEmpty = DraftRefreshPolicy.merge(learned, beforeModels)
        assertEquals("custom/fake-model", keptOnEmpty.modelId)
        assertEquals("fake-model", keptOnEmpty.modelName)
    }

    @Test
    fun transcriptScrollPolicyComputesAtBottomDistanceAndGoToBottomThreshold() {
        assertTrue(TranscriptScrollPolicy.isAtBottom(0, 0, slopPx = 40))
        assertTrue(TranscriptScrollPolicy.isAtBottom(0, 30, slopPx = 40))
        assertFalse(TranscriptScrollPolicy.isAtBottom(0, 60, slopPx = 40))
        assertFalse(TranscriptScrollPolicy.isAtBottom(1, 0, slopPx = 40))

        val keys = listOf<Any>("status_line", "m5", "m4", "m3", "m2", "m1")
        val heights = mapOf<Any, Int>("status_line" to 120, "m5" to 400, "m4" to 600)

        assertEquals(
            80,
            TranscriptScrollPolicy.distanceFromBottomPx(
                firstVisibleItemIndex = 0,
                firstVisibleItemScrollOffset = 80,
                itemKeysInLayoutOrder = keys,
                knownItemHeightsByKey = heights,
                averageVisibleItemHeightPx = 250,
            ),
        )
        // index 3 -> sums status_line(120) + m5(400) + m4(600) + offset(150) = 1270
        assertEquals(
            1270,
            TranscriptScrollPolicy.distanceFromBottomPx(
                firstVisibleItemIndex = 3,
                firstVisibleItemScrollOffset = 150,
                itemKeysInLayoutOrder = keys,
                knownItemHeightsByKey = heights,
                averageVisibleItemHeightPx = 250,
            ),
        )
        // index 4 uses fallback average height (250) for unknown key "m3" -> 1120 + 250 + 0 = 1370
        assertEquals(
            1370,
            TranscriptScrollPolicy.distanceFromBottomPx(
                firstVisibleItemIndex = 4,
                firstVisibleItemScrollOffset = 0,
                itemKeysInLayoutOrder = keys,
                knownItemHeightsByKey = heights,
                averageVisibleItemHeightPx = 250,
            ),
        )

        assertFalse(TranscriptScrollPolicy.shouldShowGoToBottom(distanceFromBottomPx = 1199, viewportHeightPx = 1200))
        assertTrue(TranscriptScrollPolicy.shouldShowGoToBottom(distanceFromBottomPx = 1200, viewportHeightPx = 1200))
        assertFalse(TranscriptScrollPolicy.shouldShowGoToBottom(distanceFromBottomPx = 500, viewportHeightPx = 0))

        // Distance from top and loadOlder threshold (~2 screens)
        val topKeys = listOf<Any>("m5", "m4", "m3", "m2", "m1")
        val topHeights = mapOf<Any, Int>("m2" to 500, "m1" to 700)
        // Last visible is index 2 ("m3") with offset=900, size=400, viewportEnd=1200 -> 100px above viewport + m2(500) + m1(700) = 1300
        val distFromTop = TranscriptScrollPolicy.distanceFromTopPx(
            lastVisibleItemIndex = 2,
            lastVisibleItemOffset = 900,
            lastVisibleItemSize = 400,
            viewportEndOffset = 1200,
            lastContentItemIndex = 4,
            keyAtLayoutIndex = { idx -> topKeys[idx] },
            knownItemHeightsByKey = topHeights,
            averageVisibleItemHeightPx = 300,
        )
        assertEquals(1300, distFromTop)
        assertTrue(
            TranscriptScrollPolicy.shouldLoadOlder(
                hasOlder = true,
                isLoadingOlder = false,
                distanceFromTopPx = 2400,
                viewportHeightPx = 1200,
            ),
        )
        assertFalse(
            TranscriptScrollPolicy.shouldLoadOlder(
                hasOlder = true,
                isLoadingOlder = false,
                distanceFromTopPx = 2401,
                viewportHeightPx = 1200,
            ),
        )
        assertFalse(
            TranscriptScrollPolicy.shouldLoadOlder(
                hasOlder = false,
                isLoadingOlder = false,
                distanceFromTopPx = 0,
                viewportHeightPx = 1200,
            ),
        )
        assertFalse(
            TranscriptScrollPolicy.shouldLoadOlder(
                hasOlder = true,
                isLoadingOlder = true,
                distanceFromTopPx = 0,
                viewportHeightPx = 1200,
            ),
        )

        // firstUnreadScrollDeltaPx: short reply at bottom (offset=0, size=300, topEdge=1800) -> -1500f (scroll toward newer)
        assertEquals(
            -1500f,
            TranscriptScrollPolicy.firstUnreadScrollDeltaPx(
                targetItemOffsetPx = 0,
                targetItemSizePx = 300,
                viewportTopEdgePx = 1800,
            ),
            0.01f,
        )
        // Tall reply exceeding viewport (offset=0, size=2400, topEdge=1800) -> +600f (scroll toward older so its top shows)
        assertEquals(
            600f,
            TranscriptScrollPolicy.firstUnreadScrollDeltaPx(
                targetItemOffsetPx = 0,
                targetItemSizePx = 2400,
                viewportTopEdgePx = 1800,
            ),
            0.01f,
        )
    }

    @Test
    fun facePathGeometryReadsHexColours() {
        assertEquals(0xFFF2701DL, FacePathGeometry.parseHexColorArgb("#f2701d"))
        assertEquals(0xFFFFFFFFL, FacePathGeometry.parseHexColorArgb("#ffffff"))
        assertEquals(0xFF9B9BA1L, FacePathGeometry.parseHexColorArgb("invalid"))
    }

    @Test
    fun formatInlineMarkdownLinksPlainHttpAndHttpsAddressesOnly() {
        val text = "See https://example.org/a/b/1 and (http://example.org/x?y=2). Ignore ftp://example.org/f and javascript:alert(1) and `https://code.example.org`."
        val annotated = formatInlineMarkdown(text)
        val links = annotated.getLinkAnnotations(0, annotated.length)
        assertEquals(2, links.size)
        assertEquals("https://example.org/a/b/1", (links[0].item as LinkAnnotation.Url).url)
        assertEquals("http://example.org/x?y=2", (links[1].item as LinkAnnotation.Url).url)
        assertEquals("https://example.org/a/b/1", annotated.text.substring(links[0].start, links[0].end))
        assertEquals("http://example.org/x?y=2", annotated.text.substring(links[1].start, links[1].end))

        val balanced = formatInlineMarkdown("Read https://example.org/wiki/Item_(one) now")
        val balancedLinks = balanced.getLinkAnnotations(0, balanced.length)
        assertEquals(1, balancedLinks.size)
        assertEquals("https://example.org/wiki/Item_(one)", (balancedLinks[0].item as LinkAnnotation.Url).url)
    }
}
