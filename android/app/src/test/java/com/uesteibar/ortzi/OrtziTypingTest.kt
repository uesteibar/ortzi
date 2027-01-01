package com.uesteibar.ortzi

import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Where what he types goes while a card asks for a value. In the composer a key or a password would
 * go to the bot, so these tests press keys and never say into which field.
 */
@RunWith(AndroidJUnit4::class)
class OrtziTypingTest : TypingScreen() {
    /** He taps the composer, types and sends, as he does. */
    private fun ask(what: String) {
        rule.onNodeWithTag("composer_input").performClick()
        rule.awaitKeyboard("composer_input")
        type("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        cardComes()
    }

    private fun whatHeTypesIsTheAnswer(kind: String, receipt: String) {
        ask(kind)
        type(VALUE)
        theComposerHasNothing()
        // That a card leaves a closed keyboard closed:
        // OrtziTypingTest.closedKeyboard_staysClosedAndOpensWithATap, on the emulator. No test proves that
        // an open keyboard stays up when the card takes the cursor, and when the card goes.
        enter()
        receipt(receipt)
        theComposerHasNothing()
        rule.onNodeWithTag("composer_input").assertIsFocused()
    }

    @Test
    fun key_takesWhatHeTypesWhenItsCardComes() = whatHeTypesIsTheAnswer("key", "Key sent")

    @Test
    fun login_takesTheNameFirst() {
        ask("login")
        type("someone@example.com")
        theComposerHasNothing()
        rule.onNodeWithText("someone@example.com").assertIsFocused()
        rule.onNodeWithTag("login_password").performClick()
        type(VALUE)
        enter()
        receipt("Login sent")
        theComposerHasNothing()
        rule.onNodeWithTag("composer_input").assertIsFocused()
    }

    @Test
    fun withoutTheCursor_nothingTakesItAndNoKeyboardOpens() {
        cardComesBeside(draft = "")
        rule.giveTime(800)
        rule.onNodeWithTag("secret_input").assertIsNotFocused()
        // That no keyboard opens: OrtziTypingTest.closedKeyboard_staysClosedAndOpensWithATap.
    }

    @Test
    fun textInTheComposer_keepsTheCursorUntilItIsSent() {
        rule.onNodeWithTag("composer_input").performClick()
        cardComesBeside(draft = "And tell me")
        rule.onNodeWithTag("composer_input").assertIsFocused()
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { state.conversation!!.queue.messages.any { it.text == "And tell me" } }

        type(VALUE)
        assertEquals("", state.draftFor(CIVIC))
        enter()
        receipt("Key sent")
        assertEquals(listOf("And tell me"), state.conversation!!.queue.messages.map { it.text })
    }

    @Test
    fun comingBackFromAnotherApp_putsTheCursorIntoTheField() {
        ask("key")
        rule.onNodeWithTag("composer_input").performClick()
        rule.onNodeWithTag("composer_input").assertIsFocused()
        // Where he copies the key.
        rule.activityRule.scenario.moveToState(Lifecycle.State.STARTED)
        rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        type(VALUE)
        theComposerHasNothing()
        enter()
        receipt("Key sent")
    }

    @Test
    fun composer_takesAMessageWhenHeTapsItUnderACard() {
        ask("sudo")
        rule.onNodeWithTag("composer_input").performClick()
        type("wait")
        assertEquals("wait", state.draftFor(CIVIC))
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { state.conversation!!.queue.messages.any { it.text == "wait" } }
        assertTrue(shown("request_card"))
    }
}
