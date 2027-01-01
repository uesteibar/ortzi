package com.uesteibar.ortzi

import android.app.Activity
import android.content.Intent
import android.view.View
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.test.core.app.ActivityScenario
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpRect
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody

/** Between the time and an edge of what he sees, as the design has it. */
private val GAP = 8.dp

/** Go to bottom draws a circle of 32 dp in a touch target of 48. */
private val GO_TO_BOTTOM_INSET = 8.dp

/** Where the time that a drag uncovers stands on a message that is longer than the screen. */
@RunWith(AndroidJUnit4::class)
class OrtziTimePlaceTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val session = "s_harbor_pub"

    private val state get() = (rule.activity.application as OrtziApp).ortziState

    private fun items(): List<Item> = checkNotNull(state.conversation).items

    /** The chat with its last question and answer as he wrote them, or made longer than the screen. */
    private fun open(long: Boolean): Pair<String, String> {
        InstrumentationRegistry.getInstrumentation().runOnMainSync { state.openConversation(session) }
        rule.waitUntil(5_000) {
            state.conversation?.id == session &&
                rule.onAllNodes(hasTestTag("msg_${items().last().id}")).fetchSemanticsNodes().isNotEmpty()
        }
        val (asked, answered) = items().takeLast(2)
        if (long) {
            val words = (1..70).joinToString("\n\n") { "Line $it of a long message." }
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                val conv = checkNotNull(state.conversation)
                val longer = listOf(
                    asked.copy(body = (asked.body as ItemBody.User).copy(text = words)),
                    answered.copy(
                        body = (answered.body as ItemBody.Reply).copy(markdown = words, parts = emptyList()),
                    ),
                )
                state.applyTestPatches(
                    longer.mapIndexed { index, item ->
                        ConversationPatch(conv.id, conv.revision + (index + 1).toULong(), Change.ItemReplaced(item))
                    },
                )
            }
        }
        rule.waitForIdle()
        return asked.id to answered.id
    }

    private fun bounds(tag: String): DpRect =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot()

    private fun list() = bounds("transcript_list")

    private fun message(id: String) = bounds("msg_$id")

    /** Scrolls until [edge] of the message is [at] under the upper edge of the transcript. */
    private fun scroll(id: String, at: Dp, edge: (DpRect) -> Dp) {
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("msg_$id"))
        rule.waitForIdle()
        fun off() = edge(message(id)) - list().top - at
        repeat(3) {
            if (abs(off().value) < 1f) return
            // The list is reversed: its scroll counts up towards what is older.
            val by = -with(rule.density) { off().toPx() }
            rule.onNodeWithTag("transcript_list")
                .performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, by) }
            rule.waitForIdle()
        }
        assertEquals("scrolled to the message", 0f, off().value, 1f)
    }

    /** Drags the part of the message that he sees, and gives where its time stands while he holds. */
    private fun heldTime(id: String, check: (time: DpRect, message: DpRect, list: DpRect) -> Unit) {
        // Touches are given within the part of the node that is on screen. Its first line: a code
        // block further down takes a drag for its own scroll.
        rule.onNodeWithTag("msg_$id").performTouchInput {
            down(Offset(width * 0.75f, 8.dp.toPx()))
            moveBy(Offset(-240f, 0f), delayMillis = 50L)
        }
        rule.waitForIdle()
        check(bounds("msg_time_$id"), message(id), list())
        rule.onNodeWithTag("msg_$id").performTouchInput { up() }
        rule.waitForIdle()
    }

    private fun assertDp(what: String, expected: Dp, actual: Dp) =
        assertEquals(what, expected.value, actual.value, 1f)

    /** The upper edge of the circle of Go to bottom, which floats over the transcript. */
    private fun goToBottom(): Dp = bounds("go_to_bottom").top + GO_TO_BOTTOM_INSET

    private fun assertOnTop(message: DpRect, time: DpRect) =
        assertDp("the time of a reply stands on its top line", message.top + 4.dp, time.top)

    private fun assertInMiddle(message: DpRect, time: DpRect) = assertDp(
        "the time of his message stands at its middle",
        message.top + (message.height - time.height) / 2,
        time.top,
    )

    @Test
    fun onAMessageThatIsAllOnScreenTheTimeStandsAsAlways() {
        val (asked, answered) = open(long = false)
        heldTime(answered) { time, message, list ->
            assertTrue("the reply is all on screen", message.top > list.top && message.bottom < list.bottom)
            assertOnTop(message, time)
        }
        heldTime(asked) { time, message, list ->
            assertTrue("his message is all on screen", message.top > list.top && message.bottom < list.bottom)
            assertInMiddle(message, time)
        }
    }

    @Test
    fun onAReplyWhoseUpperPartIsOffScreenTheTimeStandsUnderTheUpperEdge() {
        val (_, answered) = open(long = true)
        // At the end of the chat: its top is far up.
        heldTime(answered) { time, message, list ->
            assertTrue(message.top < list.top && message.bottom < list.bottom)
            assertDp("under the upper edge", list.top + GAP, time.top)
        }
        // Read in its middle: both ends are off screen.
        scroll(answered, -(list().bottom - list().top)) { it.top }
        heldTime(answered) { time, message, list ->
            assertTrue(message.top < list.top && message.bottom > list.bottom)
            assertDp("under the upper edge", list.top + GAP, time.top)
        }
    }

    @Test
    fun onAReplyWhoseLowerPartIsOffScreenTheTimeStaysOnItsTopLine() {
        val (_, answered) = open(long = true)
        scroll(answered, 100.dp) { it.top }
        heldTime(answered) { time, message, list ->
            assertTrue(message.top > list.top && message.bottom > list.bottom)
            assertOnTop(message, time)
        }
    }

    @Test
    fun onAReplyWhoseTopLineIsUnderGoToBottomTheTimeIsNotUnderIt() {
        val (_, answered) = open(long = true)
        // The circle starts 44 dp over the end of the list: the top line of the reply reaches into
        // it, and still fits over it.
        val room = list().bottom - list().top
        scroll(answered, room - 61.dp) { it.top }
        heldTime(answered) { time, message, _ ->
            assertTrue("the usual spot is under the button", message.top + 4.dp + time.height > goToBottom())
            assertTrue("the time is not under the button", time.bottom <= goToBottom())
            assertTrue("the time stays on its message", time.top >= message.top)
        }
    }

    @Test
    fun whileANoticeFloatsOverTheChatTheTimeStandsOverIt() {
        val (asked, _) = open(long = true)
        scroll(asked, (list().bottom - list().top) / 4) { it.top }
        // Another chat is archived from under him: the notice says so, over the transcript.
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            state.archiveConversation("s_mer366", "MER-366")
        }
        rule.waitUntil(5_000) { rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty() }
        rule.waitForIdle()
        heldTime(asked) { time, _, _ ->
            assertDp("over the notice", bounds("home_snackbar").top - GAP, time.bottom)
        }
    }

    /** A share from another app starts a second instance, while the first stays composed. */
    @Test
    fun aControlOfAnotherInstanceDoesNotMoveTheTime() {
        val share = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_TEXT, "A line to send")
            .setClass(rule.activity, MainActivity::class.java)
        ActivityScenario.launch<MainActivity>(share).use { shared ->
            lateinit var second: MainActivity
            shared.onActivity { second = it }
            fun of(activity: Activity, tag: String) = rule.onNode(
                hasTestTag(tag) and SemanticsMatcher("in that instance") {
                    (it.root as View).rootView === activity.window.decorView
                },
                useUnmergedTree = true,
            )
            val (asked, answered) = open(long = true)
            // The chat ends on one line of his, so that its time stands low, where the first
            // instance is going to have its Go to bottom.
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                val conv = checkNotNull(state.conversation)
                val (question, reply) = conv.items.takeLast(2)
                val short = (question.body as ItemBody.User).copy(text = "One line")
                state.applyTestPatches(
                    listOf(
                        ConversationPatch(
                            conv.id,
                            conv.revision + 1uL,
                            Change.ItemReplaced(reply.copy(body = short)),
                        ),
                    ),
                )
            }
            rule.waitForIdle()

            // He had read back in the first one, more than a screen. The list is reversed: its
            // scroll counts up towards what is older.
            of(rule.activity, "transcript_list")
                .performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, 3_000f) }
            rule.waitForIdle()
            val button = of(rule.activity, "go_to_bottom").getUnclippedBoundsInRoot()

            of(second, "msg_$answered").performTouchInput {
                down(Offset(width * 0.75f, 8.dp.toPx()))
                moveBy(Offset(-240f, 0f), delayMillis = 50L)
            }
            rule.waitForIdle()
            val message = of(second, "msg_$answered").getUnclippedBoundsInRoot()
            val time = of(second, "msg_time_$answered").getUnclippedBoundsInRoot()
            assertTrue("the first's button is where this time is", time.bottom > button.top + GO_TO_BOTTOM_INSET)
            assertInMiddle(message, time)
        }
    }

    @Test
    fun onHisLongMessageTheTimeComesToTheEdgeNearestItsMiddle() {
        val (asked, _) = open(long = true)
        val room = list().bottom - list().top
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("msg_$asked"))
        val tall = message(asked).height
        assertTrue("his message is more than two screens long", tall > room * 2)

        // Its end, with the middle far up.
        scroll(asked, room / 2) { it.bottom }
        heldTime(asked) { time, message, list ->
            assertTrue(message.top < list.top && message.bottom < list.bottom)
            assertDp("under the upper edge", list.top + GAP, time.top)
        }
        // Its start, with the middle far down: above Go to bottom.
        scroll(asked, room / 2) { it.top }
        heldTime(asked) { time, message, list ->
            assertTrue(message.top > list.top && message.bottom > list.bottom)
            assertDp("over go to bottom", goToBottom() - GAP, time.bottom)
        }
        // Between both ends, with its middle on screen: as always.
        scroll(asked, (room - tall) / 2) { it.top }
        heldTime(asked) { time, message, list ->
            assertTrue(message.top < list.top && message.bottom > list.bottom)
            assertInMiddle(message, time)
        }
    }
}
