package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAppTest : AppScreen() {
    @Test
    fun queue_inTrayNotTranscript_stopHoldsAndResumeTurnsIntoBubble() {
        openSession("orbit", "s_mer378")

        val queuedText = "When it is green, open the pull request."
        // Visible in queue tray and NOT in transcript items
        rule.onNodeWithTag("queue_tray").assertIsDisplayed()
        rule.onNodeWithText(queuedText).assertIsDisplayed()
        val transcriptNode = rule.onNodeWithTag("transcript_list").fetchSemanticsNode()
        val hasInTranscript = transcriptNode.children.any { child ->
            child.config.getOrElseNullable(SemanticsProperties.Text) { null }
                ?.any { it.text.contains(queuedText) } == true
        }
        assertTrue("Queued message must not be in transcript", !hasInTranscript)

        // With empty composer while turn runs, action button is Stop
        rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed().performClick()

        // Queue is now held with Resume button, and status line is gone
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Queue held")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("status_line")).assertCountEquals(0)
        rule.onNodeWithTag("resume_queue_button").assertIsDisplayed().performClick()

        // Queue tray disappears and the queued message becomes a user bubble in the transcript
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("queue_tray")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText(queuedText).assertIsDisplayed()
    }

    @Test
    fun approval_allowOnceDismissesCardShowsReceiptAndRemovesFromNeedsYou() {
        // Home first. Orbit's mark says its unread reply, not the work of its sessions.
        rule.onNodeWithTag("bot_row_orbit").assertIsDisplayed()
        assertEquals(listOf("Unread"), rule.spokenOn("bot_hit_orbit"))
        // The number in place of the chevron says the work of the sessions, and all of it aloud.
        assertEquals(
            listOf("Sessions of Orbit, 1 needs you, 2 working, 1 unread"),
            rule.spokenOn("bot_toggle_orbit"),
        )

        // Needs you has both rows, and the approval's row opens its conversation with the card.
        rule.onNodeWithTag("need_c_juno").assertIsDisplayed()
        rule.onNodeWithTag("need_s_mer377").assertIsDisplayed().performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Orbit wants to run a command").assertIsDisplayed()
        rule.onNodeWithText("git push --force-with-lease origin mer-377").assertIsDisplayed()

        rule.onNodeWithText("Allow once").assertIsDisplayed().performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Allowed once ·", substring = true).assertIsDisplayed()

        // Navigate back to home: Needs you now has only Juno (one row less)
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("need_c_juno").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("need_s_mer377")).assertCountEquals(0)
    }

    @Test
    fun questionWaiting_composerIsCalmAndCardFieldAnswersWithReceipt() {
        rule.onNodeWithTag("need_c_juno").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }

        // The row opened the question's own conversation, with its card
        rule.onNodeWithText("Which slot do I book for the car inspection?").assertIsDisplayed()
        rule.onNodeWithText("Thu 31 Dec, 10:30").assertIsDisplayed()
        rule.onNodeWithText("Fri 8 Jan, 12:00").assertIsDisplayed()

        // Calm composer with normal placeholder: mic shown, no Send/Stop/Steer/Queue while empty
        rule.onAllNodes(hasTestTag("status_line")).assertCountEquals(0)
        rule.onAllNodes(hasText("Steer", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Stop the turn")).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Send as a steer")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("queue_button")).assertCountEquals(0)
        rule.onNodeWithText("Message Juno").assertIsDisplayed()
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onAllNodes(hasContentDescription("Send")).assertCountEquals(0)

        // The question card holds the "Another answer" field and sends the typed answer
        rule.onNodeWithText("Another answer").assertIsDisplayed()
        val answer = "Tuesday morning at 9"
        rule.onNodeWithTag("question_input").performTextInput(answer)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Send the answer").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Answered: $answer ·", substring = true).assertIsDisplayed()

        // The turn continues after the answer, so the composer returns to steer/stop state
        rule.onNodeWithTag("status_line").assertIsDisplayed()
        rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed()
        rule.onNodeWithText("Steer Juno").assertIsDisplayed()
    }
}
