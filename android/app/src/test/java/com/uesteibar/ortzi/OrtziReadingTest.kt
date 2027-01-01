package com.uesteibar.ortzi

import android.content.ClipboardManager
import android.os.ParcelFileDescriptor
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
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
import uniffi.ortzi_core.StatusLine

/** Reading a chat, over the fixture's session that runs over several days. */
@RunWith(AndroidJUnit4::class)
class OrtziReadingTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val session = "s_harbor_pub"

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun items(): List<Item> = checkNotNull(appState().conversation).items

    private fun openReadingSession() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().openConversation(session)
        }
        rule.waitUntil(5_000) {
            appState().conversation?.id == session &&
                rule.onAllNodes(hasTestTag("msg_${items().last().id}")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.waitForIdle()
    }

    private fun scrollTo(tag: String) {
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag(tag))
        rule.waitForIdle()
    }

    private fun top(tag: String): Float = rule.onNodeWithTag(tag).fetchSemanticsNode().positionInRoot.y

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun left(words: String): Float =
        rule.onNodeWithText(words, substring = true).fetchSemanticsNode().positionInRoot.x

    /**
     * The fixture dates its messages back from now, so shortly after midnight the last exchange is
     * split between two days. Dated now, the note from the other bot and all after it are today.
     */
    private fun moveLastExchangeToNow() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            val now = System.currentTimeMillis()
            st.applyTestPatches(
                conv.items.takeLast(3).mapIndexed { index, item ->
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = conv.revision + (index + 1).toULong(),
                        change = Change.ItemReplaced(item.copy(timeMs = now)),
                    )
                },
            )
        }
        rule.waitForIdle()
    }

    private fun showAStatusLine() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = conv.revision + 1UL,
                        change = Change.StatusChanged(
                            StatusLine("Working", false, "Working", System.currentTimeMillis(), emptyList()),
                        ),
                    ),
                ),
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun aDragMovesOnlyTheMessageUnderTheFinger_alsoWhileAnotherSlidesBack() {
        openReadingSession()
        moveLastExchangeToNow()
        showAStatusLine()
        val (asked, answered) = items().takeLast(2)

        // TalkBack reads each message's time without a drag. At rest none is drawn, and a tap draws none.
        for (item in listOf(asked, answered)) {
            val node = rule.onNodeWithTag("msg_${item.id}").fetchSemanticsNode()
            assertEquals(Formatting.formatClock(item.timeMs), node.config[SemanticsProperties.StateDescription])
            rule.onAllNodes(hasTestTag("msg_time_${item.id}")).assertCountEquals(0)
        }
        rule.onNodeWithTag("msg_${asked.id}").performClick()
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("msg_time_${asked.id}")).assertCountEquals(0)
        rule.onAllNodes(hasText(Formatting.formatClock(asked.timeMs))).assertCountEquals(0)

        val question = "Publish it, and give me"
        val answer = "Published. To run it again:"
        val day = items().first { it.body is ItemBody.Peer }.id
        val questionAt = left(question)
        val answerAt = left(answer)
        val dayAt = left("Today")

        rule.onNodeWithTag("msg_${asked.id}").performTouchInput {
            down(Offset(width * 0.75f, height * 0.5f))
            moveBy(Offset(-240f, 0f), delayMillis = 50L)
        }
        rule.waitForIdle()
        val pulled = left(question)
        assertTrue("His message moves", pulled < questionAt - 20f)
        assertEquals(answerAt, left(answer), 0.5f)
        assertEquals(dayAt, left("Today"), 0.5f)
        rule.onNodeWithTag("msg_time_${asked.id}").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("msg_time_${answered.id}")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("msg_time_status_line")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("day_$day")).assertCountEquals(1)
        captureScreenshot("reading-one-row-drag.png")

        // Let go, and take the reply before his message is back.
        rule.mainClock.autoAdvance = false
        rule.onNodeWithTag("msg_${asked.id}").performTouchInput { up() }
        rule.mainClock.advanceTimeBy(48)
        rule.onNodeWithTag("msg_${answered.id}").performTouchInput {
            down(Offset(width * 0.75f, 30f))
            moveBy(Offset(-240f, 0f), delayMillis = 50L)
        }
        rule.mainClock.advanceTimeBy(400)
        assertEquals(questionAt, left(question), 0.5f)
        assertTrue("The reply moves", left(answer) < answerAt - 20f)
        rule.onNodeWithTag("msg_${answered.id}").performTouchInput { up() }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()
        assertEquals(answerAt, left(answer), 0.5f)
        // The times leave with the finger.
        rule.onAllNodes(hasTestTag("msg_time_${asked.id}")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("msg_time_${answered.id}")).assertCountEquals(0)

        // A drag on his message that starts at the left edge is Back's, and shows no time.
        rule.onNodeWithTag("msg_${asked.id}").performTouchInput {
            down(Offset(4f, height * 0.5f))
            moveBy(Offset(-240f, 0f), delayMillis = 50L)
        }
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("msg_time_${asked.id}")).assertCountEquals(0)
        rule.onNodeWithTag("msg_${asked.id}").performTouchInput { up() }

        // Nor does a drag down it, which scrolls.
        rule.onNodeWithTag("msg_${asked.id}").performTouchInput {
            down(Offset(width * 0.75f, height * 0.5f))
            moveBy(Offset(0f, 220f), delayMillis = 50L)
        }
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("msg_time_${asked.id}")).assertCountEquals(0)
        rule.onNodeWithTag("transcript_list").performTouchInput { up() }
    }

    private fun replyWith(words: String): Item =
        items().first { (it.body as? ItemBody.Reply)?.markdown?.contains(words) == true }

    private fun copyButtonIn(tag: String) = rule.onNode(
        hasContentDescription("Copy code") and hasAnyAncestor(hasTestTag(tag)),
        useUnmergedTree = true,
    )

    private fun clipboard(): String? {
        var text: String? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val manager = rule.activity.getSystemService(ClipboardManager::class.java)
            text = manager.primaryClip?.getItemAt(0)?.text?.toString()
        }
        return text
    }

    @Test
    fun copyTakesTheCodeAndNothingElse_alsoInAMessageFromAnotherBot() {
        openReadingSession()
        val reply = "msg_${replyWith("harbor publish").id}"
        scrollTo(reply)
        rule.onNodeWithTag(reply).assertExists()

        copyButtonIn(reply).assertHeightIsAtLeast(48.dp).assertWidthIsAtLeast(48.dp).performClick()

        assertEquals(
            "harbor publish --site harbor-web --from main --to production " +
                "--cache-control 'public, max-age=31536000' --wait --timeout 10m",
            clipboard(),
        )
        rule.onNodeWithContentDescription("Copied").assertExists()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasContentDescription("Copied")).fetchSemanticsNodes().isEmpty()
        }

        val peer = items().first { it.body is ItemBody.Peer }.id
        scrollTo("peer_$peer")
        rule.onNodeWithTag("peer_toggle_$peer").performClick()
        rule.waitForIdle()
        scrollTo("peer_body_$peer")
        copyButtonIn("peer_body_$peer").performClick()
        assertEquals("dig +short example.org", clipboard())
    }

    @Test
    fun aDragOnAWideTableOrALongCodeLineScrollsIt_andMovesNoMessage() {
        openReadingSession()
        val command = "harbor publish --site"
        val commandAt = left(command)
        rule.onNodeWithText(command, substring = true).performTouchInput {
            swipeLeft(startX = width * 0.3f, endX = width * 0.05f)
        }
        rule.waitForIdle()
        assertTrue("The code line scrolls", left(command) < commandAt - 20f)
        val coded = replyWith("harbor publish").id
        rule.onNodeWithText(command, substring = true).performTouchInput {
            down(Offset(width * 0.3f, height * 0.5f))
            moveBy(Offset(-100f, 0f), delayMillis = 50L)
        }
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("msg_time_$coded")).assertCountEquals(0)
        rule.onNodeWithText(command, substring = true).performTouchInput { up() }

        val reply = "msg_${replyWith("Three offers").id}"
        scrollTo(reply)
        val name = "Lighthouse"
        val nameAt = left(name)
        rule.onNodeWithText(name).performTouchInput {
            down(center)
            moveBy(Offset(-200f, 0f), delayMillis = 50L)
        }
        rule.waitForIdle()
        assertTrue("The table scrolls", left(name) < nameAt - 20f)
        rule.onAllNodes(hasTestTag("msg_time_${reply.removePrefix("msg_")}")).assertCountEquals(0)
        rule.onNodeWithText(name).performTouchInput { up() }
    }

    @Test
    fun olderRowsOfTheSameDayTakeTheSeparator_andTheReadingPlaceStays() {
        openReadingSession()
        val first = items().first()
        scrollTo("day_${first.id}")
        val before = top("msg_${first.id}")

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            val older = Item(
                id = "older_same_day",
                timeMs = first.timeMs,
                body = ItemBody.User("An earlier question.", false, null, emptyList()),
            )
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = conv.revision + 1UL,
                        change = Change.ItemsInserted(listOf(older), beforeItemId = first.id),
                    ),
                ),
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("day_${first.id}")).fetchSemanticsNodes().isEmpty()
        }

        assertEquals(before, top("msg_${first.id}"), 1f)
        scrollTo("day_older_same_day")
    }
}
