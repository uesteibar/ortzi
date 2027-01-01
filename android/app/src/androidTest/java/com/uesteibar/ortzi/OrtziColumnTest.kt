package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpRect
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.junit.runners.model.Statement
import uniffi.ortzi_core.ItemBody
import kotlin.math.roundToInt

private const val WIDE = 1200
private const val NARROW = 411

/** The column of the chat, as the design and the Mac have it, and the margins inside and beside it. */
private val COLUMN = 760.dp
private val TEXT_MARGIN = 18.dp
private val FOOT_MARGIN = 12.dp

/** The queue tray hangs on the composer, a step in from it. */
private val TRAY_INSET = 12.dp

/** The chat on a wide screen and on a phone, against the fixture backend. */
@RunWith(AndroidJUnit4::class)
class OrtziColumnTest {

    private annotation class Screen(val width: Int)

    /** The screen takes the test's size before the activity starts, and is given back after. */
    @get:Rule(order = 0)
    val screen = TestRule { base, description ->
        object : Statement() {
            override fun evaluate() {
                val density = InstrumentationRegistry.getInstrumentation()
                    .targetContext.resources.displayMetrics.density
                val width = description.getAnnotation(Screen::class.java).width
                shell("wm size ${(width * density).roundToInt()}x${(600 * density).roundToInt()}")
                try {
                    base.evaluate()
                } finally {
                    shell("wm size reset")
                }
            }
        }
    }

    @get:Rule(order = 1)
    val rule = createDemoComposeRule()

    private val state get() = (rule.activity.application as OrtziApp).ortziState

    private fun shell(command: String) {
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun openById(conversationId: String) {
        rule.awaitShown("home_list")
        rule.runOnUiThread { state.openConversation(conversationId) }
        rule.waitUntil(5_000) { state.conversation?.id == conversationId }
        rule.awaitShown("chat_screen")
        rule.awaitStill()
    }

    private fun bounds(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot()

    private fun tagsStarting(prefix: String): List<String> = rule
        .onAllNodes(
            SemanticsMatcher("tag starts with $prefix") {
                it.config.getOrNull(SemanticsProperties.TestTag)?.startsWith(prefix) == true
            },
            useUnmergedTree = true,
        )
        .fetchSemanticsNodes()
        .map { it.config[SemanticsProperties.TestTag] }

    /** The message rows that are on the screen. A row holds its margins, as on a phone. */
    private fun messageRows() = tagsStarting("msg_").filterNot { it.startsWith("msg_time_") }

    private fun assertDp(what: String, expected: Dp, actual: Dp) =
        assertEquals(what, expected.value, actual.value, 1f)

    /** [tag] spans the column, with [margin] more at each side, in the middle of a wide screen. */
    private fun assertIsTheColumn(tag: String, margin: Dp = 0.dp) {
        val box = bounds(tag)
        val screen = bounds(if (rule.shows("chat_screen")) "chat_screen" else "draft_screen")
        assertDp("width of $tag", COLUMN + margin * 2, box.width)
        assertDp("centre of $tag", (screen.left + screen.right) / 2, (box.left + box.right) / 2)
    }

    /** [tag] is no further out than [margin] beside the column. */
    private fun assertInColumn(tag: String, margin: Dp = 0.dp) {
        val box = bounds(tag)
        val screen = bounds(if (rule.shows("chat_screen")) "chat_screen" else "draft_screen")
        val left = (screen.width - COLUMN) / 2 - margin
        assertTrue("$tag leaves the column on the left: $box", box.left >= left - 1.dp)
        assertTrue("$tag leaves the column on the right: $box", box.right <= left + COLUMN + margin * 2 + 1.dp)
    }

    private fun column(): DpRect = bounds("composer_box")

    @Test
    @Screen(WIDE)
    fun onAWideScreenWhatIsReadAndTypedStandsInTheColumn() {
        openById("s_mer378")

        assertIsTheColumn("composer_box")
        assertIsTheColumn("queue_tray", -TRAY_INSET)
        val rows = messageRows()
        assertTrue("no message on the screen", rows.isNotEmpty())
        rows.forEach { assertIsTheColumn(it, TEXT_MARGIN) }
        // The header is as it was, from edge to edge.
        assertTrue(bounds("chat_up").left < 20.dp)
    }

    @Test
    @Screen(WIDE)
    fun aMessageFromABotStandsInTheColumn() {
        openById("c_orbit")
        val peer = checkNotNull(state.conversation).items.first { it.body is ItemBody.Peer }.id
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("peer_toggle_$peer"))
        rule.onNodeWithTag("peer_toggle_$peer").performClick()
        rule.awaitShown("peer_body_$peer")

        assertInColumn("peer_body_$peer")
    }

    @Test
    @Screen(WIDE)
    fun subagentRowsStandInTheColumn() {
        openById("s_backup")
        rule.awaitShown("subagent_toggle_sa_restore")
        val rows = tagsStarting("subagent_toggle_")

        // A row is touched a little outside its words, as on a phone.
        rows.forEach { assertInColumn(it, TEXT_MARGIN) }
    }

    @Test
    @Screen(WIDE)
    fun theStepsOfATurnStandInTheColumn() {
        openById("s_mer378")
        rule.onNodeWithTag("status_line").performClick()
        rule.awaitShown("steps_list")
        rule.awaitStill()

        // Each is touched a little outside its words, as the rows of subagents.
        for (tag in listOf("status_line", "steps_list")) assertInColumn(tag, TEXT_MARGIN)
    }

    @Test
    @Screen(WIDE)
    fun aRequestCardStandsInTheColumn() {
        openById("c_civic")
        rule.onNodeWithTag("composer_input").performTextInput("ask many")
        rule.onNodeWithTag("composer_input").performClick()
        rule.runOnUiThread { state.submitComposer("c_civic") }
        rule.awaitShown("request_card")
        Espresso.closeSoftKeyboard()
        rule.awaitStill()

        assertIsTheColumn("request_card")
    }

    @Test
    @Screen(WIDE)
    fun aNewSessionHasTheSameColumn() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_civic"))
        rule.onNodeWithTag("bot_toggle_civic").performClick()
        rule.awaitShown("new_session_civic")
        rule.onNodeWithTag("new_session_civic").performClick()
        rule.awaitShown("draft_sentence")
        rule.awaitStill()

        assertIsTheColumn("composer_box")
        assertInColumn("draft_sentence")
    }

    @Test
    @Screen(WIDE)
    fun besideTheColumnTheTranscriptStillScrollsAndShowsTheTime() {
        openById("s_long")
        Espresso.closeSoftKeyboard()
        rule.awaitStill()
        val column = column()
        val row = messageRows().first()
        val top = bounds(row).top

        // The time: a drag to the left that starts right of the column, level with a message.
        val list = bounds("transcript_list")
        rule.onNodeWithTag("transcript_list").performTouchInput {
            val y = (bounds(row).top - list.top + 30.dp).toPx()
            down(Offset((column.right - list.left + 100.dp).toPx(), y))
            moveBy(Offset(-40.dp.toPx(), 0f))
            moveBy(Offset(-60.dp.toPx(), 0f))
        }
        val time = row.replace("msg_", "msg_time_")
        rule.awaitShown(time)
        assertTrue("the time is beside the column", bounds(time).right <= column.right + TEXT_MARGIN + 1.dp)
        rule.onNodeWithTag("transcript_list").performTouchInput { up() }
        rule.awaitNotShown(time)

        // A scroll that starts left of the column.
        fun scrollBack() {
            rule.onNodeWithTag("transcript_list").performTouchInput {
                val x = (column.left - list.left - 100.dp).toPx()
                down(Offset(x, height * 0.1f))
                moveTo(Offset(x, height * 0.5f))
                moveTo(Offset(x, height * 0.95f))
                up()
            }
            rule.awaitStill()
        }
        scrollBack()
        assertNotEquals(top, if (rule.shows(row)) bounds(row).top else null)
        // The button comes after a screenful.
        scrollBack()
        scrollBack()

        // And the way back down stands at the column's edge.
        rule.awaitShown("go_to_bottom")
        val back = bounds("go_to_bottom")
        assertTrue("$back is not at the column's edge", back.right <= column.right + TEXT_MARGIN)
        assertTrue("$back is not at the column's edge", back.right > column.right - TEXT_MARGIN * 3)
    }

    @Test
    @Screen(NARROW)
    fun onAPhoneNothingIsNarrower() {
        openById("s_mer378")
        val screen = bounds("chat_screen")

        for ((tag, margin) in listOf("composer_box" to FOOT_MARGIN, "queue_tray" to FOOT_MARGIN + TRAY_INSET)) {
            assertDp("left of $tag", margin, bounds(tag).left)
            assertDp("width of $tag", screen.width - margin * 2, bounds(tag).width)
        }
        val rows = messageRows()
        assertTrue("no message on the screen", rows.isNotEmpty())
        rows.forEach {
            assertDp("left of $it", 0.dp, bounds(it).left)
            assertDp("width of $it", screen.width, bounds(it).width)
        }
    }
}
