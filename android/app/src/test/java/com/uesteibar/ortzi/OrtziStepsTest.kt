package com.uesteibar.ortzi

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTouchHeightIsEqualTo
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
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
import uniffi.ortzi_core.StatusLine
import uniffi.ortzi_core.Step

/** What a turn does: the status line, every step over it, and the small line that stays. */
@RunWith(AndroidJUnit4::class)
class OrtziStepsTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val density get() = rule.activity.resources.displayMetrics.density

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun onMain(block: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

    private fun open(session: String) {
        onMain { appState().openConversation(session) }
        rule.waitUntil(5_000) { appState().conversation?.id == session && shown("transcript_list") }
        rule.waitForIdle()
    }

    private fun shown(tag: String): Boolean =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    private fun stateOf(tag: String): String? =
        rule.onNodeWithTag(tag).fetchSemanticsNode().config.getOrNull(SemanticsProperties.StateDescription)

    private fun textIn(tag: String): String =
        rule.onAllNodes(
            hasAnyAncestor(hasTestTag(tag)) and SemanticsMatcher.keyIsDefined(SemanticsProperties.Text),
            useUnmergedTree = true,
        ).fetchSemanticsNodes().first().config[SemanticsProperties.Text].joinToString("")

    private fun worked(): String =
        "worked_" + checkNotNull(appState().conversation).items.last { it.body is ItemBody.Worked }.id

    private fun ran(number: Int, more: Step.() -> Step = { this }): Step {
        val from = System.currentTimeMillis() - 600_000L + number * 1_000L
        return Step(
            "call_$number", command = true, line = "make part-$number", text = null, textCut = false,
            startedMs = from, endedMs = from + 12_000L, failed = false,
        ).more()
    }

    private fun many(count: Int) = (0 until count).map { ran(it) }

    /** A running turn: so many steps are over, and one more runs. */
    private fun running(over: Int): StatusLine {
        val now = ran(over) { copy(startedMs = System.currentTimeMillis() - 5_000L, endedMs = null) }
        return StatusLine(now.line, true, "Running a command", System.currentTimeMillis() - 65_000L, many(over) + now)
    }

    private fun kept(steps: List<Step>) =
        Item("kept", 0L, ItemBody.Worked("Worked for 2m 18s · ${steps.size} steps", steps))

    private fun reply(id: String) =
        Item(id, 0L, ItemBody.Reply("Short reply $id.\n\nIt has a second paragraph.", streaming = false, to = null))

    private fun apply(vararg changes: Change) {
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

    /** A quiet conversation of so many replies, with [kept] steps between those above and below. */
    private fun staged(above: Int, kept: List<Step>? = null, below: Int = 0, status: StatusLine? = null) {
        open("s_mer342")
        val items = (1..above).map { reply("before_$it") } +
            listOfNotNull(kept?.let(::kept)) + (1..below).map { reply("after_$it") }
        apply(*(items.map { Change.ItemAdded(it) } + Change.StatusChanged(status)).toTypedArray())
    }

    private fun bounds(tag: String): Rect = rule.onNodeWithTag(tag).fetchSemanticsNode().run {
        Rect(positionInRoot, Offset(positionInRoot.x + size.width, positionInRoot.y + size.height))
    }

    private fun top(tag: String): Float = bounds(tag).top

    private fun tapStays(tag: String) {
        val before = top(tag)
        rule.onNodeWithTag(tag).performClick()
        rule.waitForIdle()
        assertEquals("$tag moved", before, top(tag), 1.5f)
    }

    /** The steps and their line are inside the view of the chat. */
    private fun insideTheView(line: String) {
        val view = bounds("transcript_list")
        assertTrue("${bounds("steps_list")} in $view", bounds("steps_list").top >= view.top - 1.5f)
        assertTrue("${bounds(line)} in $view", bounds(line).bottom <= view.bottom + 1.5f)
    }

    /** Moves the messages by [dy] with a finger that rests before it leaves, so nothing glides on. */
    private fun drag(tag: String, dy: Float) {
        rule.onNodeWithTag(tag).performTouchInput {
            val slop = viewConfiguration.touchSlop * if (dy > 0) 1 else -1
            down(center)
            moveBy(Offset(0f, slop))
            repeat(4) { moveBy(Offset(0f, dy / 4), delayMillis = 40L) }
            advanceEventTime(400L)
            up()
        }
        rule.waitForIdle()
    }

    /** Puts the line that stays so far under the upper edge of the chat. */
    private fun leaveOver(room: Float) {
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("worked_kept"))
        rule.waitForIdle()
        repeat(4) {
            val by = top("transcript_list") + room - top("worked_kept")
            if (kotlin.math.abs(by) > 2f) drag("transcript_list", by.coerceIn(-600f, 600f))
        }
        assertEquals(room, top("worked_kept") - top("transcript_list"), 3f)
    }

    @Test
    fun theLineSaysWhatRunsNow_andOneTapShowsAllThatTheTurnDid() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { appState().conversation?.id == "c_civic" }
        rule.onNodeWithTag("composer_input").performTextInput("work")
        rule.onNodeWithTag("composer_action").performClick()
        Espresso.closeSoftKeyboard()
        rule.waitUntil(10_000) { shown("status_line") && textIn("status_line") == "cargo test views::order" }
        rule.onNodeWithTag("status_line").assertHeightIsEqualTo(48.dp)
        assertEquals("Collapsed", stateOf("status_line"))
        rule.onNodeWithTag("status_line").performClick()
        rule.waitForIdle()
        assertEquals("Expanded", stateOf("status_line"))
        rule.waitUntil(10_000) { textIn("status_line") == "Running a command" }
        rule.onNodeWithTag("status_line").assertHeightIsEqualTo(48.dp)

        // The answer is there, and the list that he opened stays open over its line.
        rule.waitUntil(25_000) { appState().conversation?.items?.any { it.body is ItemBody.Worked } == true }
        rule.waitForIdle()
        rule.waitUntil(5_000) { !shown("status_line") }
        assertEquals("Worked for 12s · 8 steps", textIn(worked()))
        assertEquals("Expanded", stateOf(worked()))
        rule.onNodeWithTag(worked()).assertTouchHeightIsEqualTo(48.dp)
        val failed = SemanticsMatcher("says that it failed") { node ->
            node.config.getOrNull(SemanticsProperties.ContentDescription)?.singleOrNull()
                ?.matches(Regex("cargo test views::order, failed, \\ds")) == true
        }
        rule.onNodeWithTag("steps_list").performScrollToNode(failed)
        rule.onNode(failed).assertHeightIsAtLeast(48.dp)

        rule.onNodeWithTag(worked()).performClick()
        rule.waitForIdle()
        assertEquals("Collapsed", stateOf(worked()))
        assertTrue(!shown("steps_list"))
    }

    @Test
    fun aLineOfTheHistoryOpens_andACommandIsThereToCopy() {
        open("s_harbor_bug")
        assertEquals("Worked for 2m 18s · 9 steps", textIn(worked()))
        rule.onNodeWithTag(worked()).performClick()
        rule.waitForIdle()
        val steps = (checkNotNull(appState().conversation).items.last { it.body is ItemBody.Worked }.body
            as ItemBody.Worked).steps
        val wide = steps.last()
        assertEquals(listOf("${wide.line}, 55s"), rule.spokenOn("step_${wide.id}"))
        assertEquals("Collapsed", stateOf("step_${wide.id}"))
        rule.onNodeWithTag("step_${wide.id}").performClick()
        rule.waitForIdle()
        assertEquals("Expanded", stateOf("step_${wide.id}"))
        rule.onNodeWithTag("step_text_${wide.id}").assertIsDisplayed()

        val clipboard = rule.activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        onMain { clipboard.setPrimaryClip(ClipData.newPlainText("clear", "")) }
        rule.onNodeWithText(checkNotNull(wide.text), useUnmergedTree = true).performTouchInput { longClick(center) }
        rule.waitUntil(5_000) { clickSystemAction("Copy") }
        var copied = ""
        rule.waitUntil(5_000) {
            onMain { copied = clipboard.primaryClip?.getItemAt(0)?.text?.toString().orEmpty() }
            copied.isNotEmpty()
        }
        assertTrue(copied, copied in checkNotNull(wide.text))
    }

    @Test
    fun sixtySteps_openOverTheLine_stayInTheView_andFollowWhatComes() {
        staged(above = 12, status = running(59))
        tapStays("status_line")
        insideTheView("status_line")
        val window = rule.activity.window.decorView.height
        val height = bounds("steps_list").height
        assertEquals(minOf(340f * density, window * 0.42f), height, 2f)
        rule.onNodeWithTag("step_call_59").assertIsDisplayed()

        // It follows what comes while he is at its end, and the line stays.
        val line = top("status_line")
        apply(Change.StepsChanged(listOf(ran(60))))
        rule.onNodeWithTag("step_call_60").assertIsDisplayed()
        assertEquals(line, top("status_line"), 1f)

        // He reads further up in it: what comes does not move him.
        drag("steps_list", 500f)
        val read = (0..60).first { shown("step_call_$it") } + 2
        val at = top("step_call_$read")
        apply(Change.StepsChanged(listOf(ran(61))))
        assertEquals(at, top("step_call_$read"), 1f)

        tapStays("status_line")
        assertTrue(!shown("steps_list"))
        // He is still at the end: what arrives comes into sight.
        apply(Change.ItemAdded(reply("news")))
        rule.onNodeWithTag("msg_news").assertIsDisplayed()
    }

    /** Opens and closes the line that stays, and looks at it in each frame. */
    private fun staysInEachFrame() {
        val before = top("worked_kept")
        for (state in listOf("Expanded", "Collapsed")) {
            rule.mainClock.autoAdvance = false
            rule.onNodeWithTag("worked_kept").performClick()
            repeat(30) {
                rule.mainClock.advanceTimeByFrame()
                assertEquals("$state, frame $it", before, top("worked_kept"), 1.5f)
            }
            rule.mainClock.autoAdvance = true
            rule.waitForIdle()
            assertEquals(state, stateOf("worked_kept"))
            assertEquals(before, top("worked_kept"), 1.5f)
        }
    }

    @Test
    fun atTheEnd_theLineMovesInNoFrame() {
        staged(above = 12, kept = many(20))
        staysInEachFrame()
    }

    @Test
    fun furtherUp_theLineMovesInNoFrame() {
        staged(above = 12, kept = many(20), below = 12)
        leaveOver(420f * density)
        staysInEachFrame()
    }

    @Test
    fun withLittleRoomOverTheLine_theListIsLower_andNothingLeavesTheView() {
        staged(above = 12, kept = many(60), below = 14)
        for (room in listOf(300f, 160f)) {
            leaveOver(room * density)
            tapStays("worked_kept")
            insideTheView("worked_kept")
            assertTrue(bounds("steps_list").height <= room * density + 2f)
            rule.onNodeWithTag("step_call_59").assertIsDisplayed()
            tapStays("worked_kept")
        }
        // Under the edge of the view the line gives way, for three steps.
        leaveOver(20f * density)
        rule.onNodeWithTag("worked_kept").performClick()
        rule.waitForIdle()
        insideTheView("worked_kept")
        assertEquals(3 * 48f * density, bounds("steps_list").height, 2f)
    }

    @Test
    fun aShortChatStandsAtTheTop_andTheListTakesTheFreePartUnderIt() {
        staged(above = 1, status = running(20))
        val first = top("msg_before_1")
        rule.onNodeWithTag("status_line").performClick()
        rule.waitForIdle()
        insideTheView("status_line")
        assertEquals(first, top("msg_before_1"), 1.5f)
        rule.onNodeWithTag("step_call_20").assertIsDisplayed()
        rule.onNodeWithTag("status_line").performClick()
        rule.waitForIdle()
        assertEquals(first, top("msg_before_1"), 1.5f)
    }

    @Test
    fun theWholeTextOfAStepOpensUnderTheFinger_andTheLineDoesNotLeave() {
        val long = (0 until 80).joinToString("\n") { "echo $it" }
        val steps = many(6) + ran(6) { copy(text = long, textCut = true) }
        staged(above = 12, kept = steps, below = 14)
        leaveOver(380f * density)
        tapStays("worked_kept")
        tapStays("step_call_1")
        assertEquals("make part-1", textIn("step_text_call_1"))
        insideTheView("worked_kept")
        tapStays("step_call_1")
        assertTrue(!shown("step_text_call_1"))

        // The last one opens where the list has no room under it: the list moves.
        rule.onNodeWithTag("step_call_6").performClick()
        rule.waitForIdle()
        insideTheView("worked_kept")
        rule.onNodeWithText("Only the start is shown").assertIsDisplayed()
        assertEquals(240f * density, bounds("step_text_call_6").height, 2f)
    }

    @Test
    fun whatHeOpenedStaysOpen_whenTheAnswerComes_andOutOfSight() {
        // Enough above that the turn can go far out of sight: a row just below the view stays composed.
        staged(above = 60, status = running(8))
        tapStays("status_line")
        rule.onNodeWithTag("step_call_7").performClick()
        rule.waitForIdle()

        val over = many(9)
        val first = checkNotNull(appState().conversation?.status).steps.first()
        val answer = Change.ItemAdded(reply("answer"))
        val worked = Change.ItemsInserted(listOf(kept(listOf(first) + over.drop(1))), "answer")
        apply(answer, worked)
        // Never two lists of one turn, also before the status line goes.
        assertTrue(!shown("status_line"))
        rule.onAllNodes(hasTestTag("steps_list")).assertCountEquals(1)
        apply(Change.StatusChanged(null))
        assertEquals("Expanded", stateOf("worked_kept"))
        rule.onNodeWithTag("msg_answer").assertIsDisplayed()
        rule.onNodeWithTag("steps_list").performScrollToNode(hasTestTag("step_text_call_7"))

        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("msg_before_1"))
        rule.waitForIdle()
        assertTrue(!shown("worked_kept"))
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("worked_kept"))
        assertEquals("Expanded", stateOf("worked_kept"))
        assertTrue(shown("step_text_call_7"))
    }

    @Test
    fun aScreenReaderHearsTheLineAndNotItsTime() {
        staged(above = 3, status = running(2))
        val line = rule.onNodeWithTag("status_line").fetchSemanticsNode().config
        assertEquals("make part-2", line[SemanticsProperties.Text].joinToString(" "))
        assertEquals("Collapsed", line[SemanticsProperties.StateDescription])
        rule.onNodeWithTag("status_line").performClick()
        rule.waitForIdle()
        assertEquals(listOf("make part-2, running"), rule.spokenOn("step_call_2"))
        apply(Change.StepsChanged(listOf(ran(3) { copy(failed = true) })))
        assertEquals(listOf("make part-3, failed, 12s"), rule.spokenOn("step_call_3"))
        // Nothing here is read as it comes.
        val live = SemanticsMatcher.keyIsDefined(SemanticsProperties.LiveRegion)
        rule.onAllNodes(live and hasAnyAncestor(hasTestTag("transcript_list")), useUnmergedTree = true)
            .assertCountEquals(0)
        rule.onAllNodes(hasText("make part-3")).assertCountEquals(1)
    }

    @Test
    fun aTurnWithNoStepsYetHasNothingToOpen() {
        staged(above = 3, status = StatusLine("Working", false, "Working", System.currentTimeMillis(), emptyList()))
        rule.onNodeWithTag("status_line").assertHeightIsEqualTo(48.dp)
        assertEquals(null, stateOf("status_line"))
    }
}
