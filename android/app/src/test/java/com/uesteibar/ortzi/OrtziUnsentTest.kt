package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.VoiceNote

/**
 * A message that did not go. The fixture does not take a message that begins with "unsent" the
 * first time; what "Send again" does with one is the core's, and is tested there.
 */
@RunWith(AndroidJUnit4::class)
class OrtziUnsentTest : AttachMenuScreen() {
    private fun messages(text: String) = state.conversation?.items.orEmpty()
        .filter { (it.body as? ItemBody.User)?.text == text }

    private fun type(text: String) {
        rule.onNodeWithTag(INPUT).performTextReplacement(text)
        rule.waitForIdle()
    }

    /** Sends [text] and gives the id of its bubble once the line is under it. */
    private fun sendAndFail(text: String): String {
        type(text)
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(10_000) {
            messages(text).singleOrNull()?.let { rule.shows("not_sent_${it.id}") } == true
        }
        return messages(text).single().id
    }

    private fun says(tag: String): String = rule.onNodeWithTag(tag, useUnmergedTree = true)
        .fetchSemanticsNode().config.getOrNull(SemanticsProperties.Text).orEmpty()
        .joinToString("") { it.text }

    private fun written(): String = state.draftFor(IDLE)

    private fun attachPicture(name: String) {
        answer = { picked(listOf(picture(name))) }
        choose(FILES)
        rule.waitUntil(10_000) { name in names() }
    }

    @Test
    fun theBubbleStaysAndSaysWhy_andSendAgainSendsIt() {
        openById(IDLE)

        val id = sendAndFail("unsent words")

        assertEquals("Not sent · Hermes is restarting", says("not_sent_$id"))
        rule.onNodeWithTag("user_bubble_$id").assertIsDisplayed()
        rule.onNodeWithText("Send again").assertIsDisplayed().assertHeightIsAtLeast(48.dp)
        rule.onNodeWithText("Discard").assertIsDisplayed().assertHeightIsAtLeast(48.dp)
        assertFalse("no Edit for words alone", rule.shows("unsent_edit_$id"))
        assertEquals("the composer stays empty", "", written())

        rule.onNodeWithText("Send again").performClick()

        rule.waitUntil(10_000) { !rule.shows("not_sent_$id") }
        assertEquals(1, messages("unsent words").size)
    }

    @Test
    fun discardTakesItAway() {
        openById(IDLE)
        val id = sendAndFail("unsent and dropped")

        rule.onNodeWithText("Discard").performClick()

        rule.waitUntil(10_000) { messages("unsent and dropped").isEmpty() }
        assertFalse(rule.shows("not_sent_$id"))
    }

    @Test
    fun editPutsItsWordsAndFilesBackAfterWhatIsTyped() {
        openById(IDLE)
        attachPicture("board.png")
        val id = sendAndFail("unsent with a picture")
        type("Typed since.")

        rule.onNodeWithTag("unsent_edit_$id").performClick()

        rule.waitUntil(10_000) { names() == listOf("board.png") }
        assertEquals("Typed since.\nunsent with a picture", written())
        assertTrue(messages("unsent with a picture").isEmpty())
        rule.awaitShown("composer_attachments")
        assertTrue("it has its picture", state.attachedFilesFor(IDLE).single().thumbnail != null)
    }

    @Test
    fun editLeavesTheMessageWhereItsFilesWouldBeTooMany() {
        openById(IDLE)
        attachPicture("board.png")
        val id = sendAndFail("unsent and too many")
        answer = { picked((1..10).map { picture("p$it.png") }) }
        choose(FILES)
        rule.waitUntil(10_000) { names().size == 10 }

        rule.onNodeWithTag("unsent_edit_$id").performClick()

        rule.awaitShown("home_snackbar")
        rule.onNodeWithText("A message takes at most 10 files").assertIsDisplayed()
        assertEquals(1, messages("unsent and too many").size)
        assertEquals(10, names().size)
    }

    /** What the app still holds, because the gateway did not take a file of it, says the same. */
    @Test
    fun aRowThatTheAppHoldsSaysWhy_andEditPutsItBack() {
        openById(IDLE)
        rule.runOnUiThread {
            state.wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun send(
                        conversationId: String,
                        text: String,
                        voice: VoiceNote?,
                        attachments: List<Attachment>,
                    ): Unit = throw OrtziException.Refused("The gateway could not take board.png")
                }
            }
        }
        attachPicture("board.png")
        type("The board")
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(10_000) {
            state.pendingSendsForConversation(IDLE).singleOrNull()?.status is PendingSendStatus.Failed
        }
        val id = state.pendingSendsForConversation(IDLE).single().id

        rule.awaitShown("not_sent_$id")
        assertEquals("Not sent · The gateway could not take board.png", says("not_sent_$id"))
        rule.onNodeWithText("Send again").assertIsDisplayed()
        rule.onNodeWithText("Discard").assertIsDisplayed()
        rule.onNodeWithTag("unsent_edit_$id").performClick()

        rule.waitUntil(10_000) { state.pendingSendsForConversation(IDLE).isEmpty() }
        assertEquals(listOf("board.png"), names())
        assertEquals("The board", written())
    }
}
