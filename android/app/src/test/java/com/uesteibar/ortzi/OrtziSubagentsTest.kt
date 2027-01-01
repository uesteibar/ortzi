package com.uesteibar.ortzi

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTouchHeightIsEqualTo
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Subagent
import uniffi.ortzi_core.SubagentState
import uniffi.ortzi_core.SubagentState.FAILED
import uniffi.ortzi_core.SubagentState.FINISHED
import uniffi.ortzi_core.SubagentState.RUNNING

/** The subagents of a conversation: a row for each until the last is over, and then one line. */
@RunWith(AndroidJUnit4::class)
class OrtziSubagentsTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val goals = listOf("Look at the tides", "Count the boats", "Read the harbour log")

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun onMain(block: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

    private fun open(session: String) {
        onMain { appState().openConversation(session) }
        rule.waitUntil(5_000) { appState().conversation?.id == session && shown("transcript_list") }
        rule.waitForIdle()
    }

    private fun shown(tag: String): Boolean =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    private fun text(tag: String): String =
        rule.onNodeWithTag(tag, useUnmergedTree = true).fetchSemanticsNode()
            .config[SemanticsProperties.Text].joinToString("")

    private fun stateOf(tag: String): String? =
        rule.onNodeWithTag(tag).fetchSemanticsNode().config.getOrNull(SemanticsProperties.StateDescription)

    private fun group(): String = checkNotNull(appState().conversation).items.last { it.body is ItemBody.Subagents }.id

    private fun line(): String = "subagents_line_${group()}"

    private fun lineText(): String =
        rule.onNodeWithTag(line(), useUnmergedTree = true).fetchSemanticsNode().children
            .firstNotNullOf { it.config.getOrNull(SemanticsProperties.Text) }.joinToString("")

    @Test
    fun eachSubagentHasARowUntilTheLastIsOver_andThenTheyAreOneLine() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_sentinel"))
        rule.onNodeWithTag("bot_toggle_sentinel").performClick()
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("session_s_backup"))
        // The turn is over: only the subagents of the chat work.
        assertEquals(listOf("Working"), rule.spokenOn("session_s_backup"))
        rule.onNodeWithTag("session_s_backup").performClick()
        rule.waitUntil(5_000) { shown("subagent_toggle_sa_restore") }
        assertEquals("3 subagents running", lineText())
        assertTrue(!shown("status_line"))
        for (id in listOf("sa_restore", "sa_logs", "sa_space")) {
            rule.onNodeWithTag("subagent_toggle_$id").assertHeightIsAtLeast(48.dp)
        }
        assertTrue(rule.spokenOn("subagent_toggle_sa_space").first().startsWith("Work out the free space, running, 1m 0"))

        rule.waitUntil(8_000) { lineText() == "2 of 3 subagents running" }
        val restored = rule.spokenOn("subagent_toggle_sa_restore").first()
        assertTrue(restored, restored.matches(Regex("Check that the last backups can be restored, finished, 1m \\d\\ds")))
        rule.waitUntil(8_000) { lineText() == "1 of 3 subagents running" }
        assertTrue(text("subagent_time_sa_logs"), text("subagent_time_sa_logs").matches(Regex("Failed · 1m \\d\\ds")))

        rule.waitUntil(8_000) { lineText().startsWith("2 of 3 subagents finished, 1 failed · 1m ") }
        rule.waitUntil(5_000) { !shown("subagent_toggle_sa_space") }
        val answer = "You can move the job to 02:00."
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(answer, substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText(answer, substring = true).assertIsDisplayed()
        assertEquals("Collapsed", stateOf(line()))
        rule.onNodeWithTag(line()).assertTouchHeightIsEqualTo(48.dp).performClick()
        rule.waitForIdle()
        assertEquals("Expanded", stateOf(line()))
        rule.onNodeWithTag("subagent_toggle_sa_space").assertIsDisplayed()
        rule.onNodeWithTag(line()).performClick()
        rule.waitForIdle()
        assertTrue(!shown("subagent_toggle_sa_space"))

        rule.pressBack()
        rule.waitUntil(5_000) { shown("home_list") }
        rule.waitUntil(5_000) { "Working" !in rule.spokenOn("session_s_backup") }
    }

    @Test
    fun anOpenRowShowsTheTaskAndThenWhatItFound_andHoldsTheGroupOpen() {
        open("s_backup")
        rule.onNodeWithTag("subagent_toggle_sa_space").performClick()
        rule.waitForIdle()
        assertEquals("Expanded", stateOf("subagent_toggle_sa_space"))
        rule.onNodeWithText("How many more nights does the disk hold?", substring = true).assertExists()

        rule.waitUntil(20_000) { lineText().startsWith("2 of 3 subagents finished") }
        rule.waitForIdle()
        rule.onNodeWithText("The disk holds 34 more nights at the present size.").assertExists()
        assertEquals("Expanded", stateOf(line()))

        // Closing the row leaves the others where they are: he closes the group himself.
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("subagents_${group()}"))
        rule.onNodeWithTag("subagent_toggle_sa_space").performClick()
        rule.waitForIdle()
        assertTrue(!shown("subagent_body_sa_space") && shown("subagent_toggle_sa_space"))
        rule.onNodeWithTag(line()).performClick()
        rule.waitForIdle()
        assertTrue(!shown("subagent_toggle_sa_space"))
    }

    @Test
    fun aGroupInAHistoryIsClosed_andOneAloneIsARowWithNoLine() {
        open("s_mer357")
        assertEquals("1 of 3 subagents finished, 1 stopped, 1 ended · 2m 05s", lineText())
        assertEquals("Collapsed", stateOf(line()))
        rule.onNodeWithTag(line()).performClick()
        rule.waitForIdle()
        assertEquals("Stopped · 52s", text("subagent_time_sa_clients"))
        assertEquals("Ended", text("subagent_time_sa_count"))
        assertEquals("Count the issues that have a due date, ended", rule.spokenOn("subagent_toggle_sa_count").first())
        // One that says nothing of what it found has its task to show.
        rule.onNodeWithTag("subagent_toggle_sa_count").performClick()
        rule.waitForIdle()
        rule.onNodeWithTag("subagent_body_sa_count").assertExists()

        open("s_keys")
        assertTrue(!shown(line()))
        rule.onNodeWithTag("subagent_toggle_sa_locksmith").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("The stand at the market hall.").assertIsDisplayed()
    }

    private fun reply(id: String) =
        Item(id, 0L, ItemBody.Reply("Short reply $id.\n\nIt has a second paragraph.", streaming = false, to = null))

    private fun subagents(vararg states: SubagentState, found: String = "It is done."): Item {
        val now = System.currentTimeMillis()
        val over = RUNNING !in states
        return Item(
            "group",
            0L,
            ItemBody.Subagents(
                line = if (over) "All of them are over" else "Some of them run",
                tookMs = 60_000L.takeIf { over },
                subagents = states.mapIndexed { i, state ->
                    val runs = state == RUNNING
                    Subagent(
                        "one_$i", goals[i], goals[i] + "\n" + "Look twice.\n".repeat(6), state,
                        now - 60_000L, now.takeIf { !runs }, found.takeIf { !runs },
                    )
                },
            ),
        )
    }

    private fun apply(changes: List<Change>) {
        onMain {
            val conv = checkNotNull(appState().conversation)
            appState().applyTestPatches(
                changes.mapIndexed { i, change ->
                    ConversationPatch(conv.id, conv.revision + (i + 1).toULong(), change)
                },
            )
        }
        rule.waitForIdle()
    }

    /** A quiet conversation that ends with [above] replies, the group and [below] replies. */
    private fun staged(group: Item, above: Int, below: Int) {
        open("s_mer342")
        val before = (1..above).map { reply("before_$it") }
        val after = (1..below).map { reply("after_$it") }
        apply((before + group + after).map { Change.ItemAdded(it) })
    }

    private fun change(group: Item) = apply(listOf(Change.ItemReplaced(group)))

    private fun top(tag: String): Float = rule.onNodeWithTag(tag).fetchSemanticsNode().positionInRoot.y

    private fun listTop(): Float = top("transcript_list")

    /** Moves the messages by [dy] with a finger that rests before it leaves, so nothing glides on. */
    private fun drag(dy: Float) {
        rule.onNodeWithTag("transcript_list").performTouchInput {
            val slop = viewConfiguration.touchSlop * if (dy > 0) 1 else -1
            down(center)
            moveBy(Offset(0f, slop))
            repeat(4) { moveBy(Offset(0f, dy / 4), delayMillis = 40L) }
            advanceEventTime(400L)
            up()
        }
        rule.waitForIdle()
    }

    private fun tapStays(tag: String) {
        val before = top(tag)
        rule.onNodeWithTag(tag).performClick()
        rule.waitForIdle()
        assertEquals("$tag moved", before, top(tag), 1.5f)
    }

    @Test
    fun theViewStaysAtTheEndWhileRowsChangeAndTheGroupCloses() {
        // Longer than the view also once the group is closed, or there is no end to stay at.
        staged(subagents(RUNNING, RUNNING, RUNNING), above = 12, below = 1)
        val end = top("msg_after_1")
        change(subagents(FINISHED, FAILED, RUNNING))
        assertEquals(end, top("msg_after_1"), 1f)
        change(subagents(FINISHED, FAILED, FINISHED))
        assertTrue(!shown("subagent_toggle_one_0"))
        assertEquals(end, top("msg_after_1"), 1f)
        // He is still at the end: what arrives comes into sight.
        apply(listOf(Change.ItemAdded(reply("news"))))
        rule.onNodeWithTag("msg_news").assertIsDisplayed()
    }

    @Test
    fun furtherUpWhatHeReadsStaysWhileTheGroupCloses() {
        staged(subagents(RUNNING, RUNNING, RUNNING), above = 8, below = 12)
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("subagents_group"))
        // The group in the view: what is above it stays, and so does its line.
        drag(listTop() + 500f - top("subagents_group"))
        val line = top("subagents_line_group")
        val above = top("msg_before_8")
        change(subagents(FINISHED, FINISHED, FINISHED))
        assertTrue(!shown("subagent_toggle_one_0"))
        assertEquals(line, top("subagents_line_group"), 1.5f)
        assertEquals(above, top("msg_before_8"), 1.5f)

        // Its line above the view: what follows it stays.
        change(subagents(RUNNING, RUNNING, RUNNING))
        drag(listTop() - 120f - top("subagents_group"))
        assertTrue(top("subagents_group") < listTop())
        val below = top("msg_after_2")
        change(subagents(FINISHED, FINISHED, FINISHED))
        assertEquals(below, top("msg_after_2"), 1.5f)
    }

    @Test
    fun whatHeOpensStaysUnderTheFinger_andStaysOpenOutOfSight() {
        staged(subagents(FINISHED, FINISHED, FINISHED), above = 8, below = 1)
        tapStays("subagents_line_group")
        rule.onNodeWithTag("subagent_toggle_one_0").assertIsDisplayed()
        drag(listTop() + 700f - top("subagents_group"))
        tapStays("subagent_toggle_one_0")
        rule.onNodeWithTag("subagent_body_one_0").assertIsDisplayed()

        // With the line of the group above the view.
        apply((2..12).map { Change.ItemAdded(reply("after_$it")) })
        change(subagents(FINISHED, RUNNING, RUNNING))
        drag(listTop() + 20f - top("subagent_toggle_one_1"))
        assertTrue(top("subagents_group") < listTop())
        tapStays("subagent_toggle_one_1")
        rule.onNodeWithTag("subagent_body_one_1").assertIsDisplayed()
        // What the open row holds changes in place.
        val row = top("subagent_toggle_one_1")
        change(subagents(FINISHED, FINISHED, RUNNING, found = "It is done twice."))
        assertEquals(row, top("subagent_toggle_one_1"), 1.5f)
        tapStays("subagent_toggle_one_1")

        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("msg_after_12"))
        rule.waitForIdle()
        assertTrue(!shown("subagents_group"))
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("subagents_group"))
        rule.onAllNodes(hasText("It is done twice.")).assertCountEquals(1)
    }

    @Test
    fun theEndOfEachIsSaidOnce() {
        staged(subagents(FINISHED, RUNNING, RUNNING), above = 1, below = 12)
        val news = { rule.onNodeWithTag("subagent_news").fetchSemanticsNode().config }
        assertEquals(LiveRegionMode.Polite, news()[SemanticsProperties.LiveRegion])
        // What was over before he came is no news. The row itself is out of sight.
        assertEquals(listOf(""), news()[SemanticsProperties.ContentDescription])
        assertTrue(!shown("subagents_group"))

        change(subagents(FINISHED, FAILED, RUNNING))
        assertEquals(listOf("Subagent failed: Count the boats"), news()[SemanticsProperties.ContentDescription])
        change(subagents(FINISHED, FAILED, FINISHED))
        assertEquals(listOf("Subagent finished: Read the harbour log"), news()[SemanticsProperties.ContentDescription])
    }
}
