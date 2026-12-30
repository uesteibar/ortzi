package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performScrollToNode
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody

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

    private fun rowTag(item: Item): String = when (item.body) {
        is ItemBody.Peer -> "peer_${item.id}"
        is ItemBody.Receipt -> "receipt_${item.id}"
        else -> "msg_${item.id}"
    }

    private fun top(tag: String): Float = rule.onNodeWithTag(tag).fetchSemanticsNode().positionInRoot.y

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    @Test
    fun theFirstMessageOfEachDayHasItsDayAboveIt() {
        openReadingSession()
        val zone = ZoneId.systemDefault()
        val today = Formatting.localDay(System.currentTimeMillis(), zone)
        val items = items()
        val days = items.map { Formatting.localDay(it.timeMs, zone) }
        assertTrue("The session runs over several days", days.distinct().size >= 4)

        items.forEachIndexed { index, item ->
            scrollTo(rowTag(item))
            if (index == 0 || days[index] != days[index - 1]) {
                scrollTo("day_${item.id}")
                rule.onNodeWithTag("day_${item.id}")
                    .assertTextEquals(Formatting.formatDay(item.timeMs, today, zone))
                assertTrue(top("day_${item.id}") < top(rowTag(item)))
            } else {
                rule.onAllNodes(hasTestTag("day_${item.id}")).assertCountEquals(0)
            }
        }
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
