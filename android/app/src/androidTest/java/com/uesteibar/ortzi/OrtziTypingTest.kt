package com.uesteibar.ortzi

import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Where what he types goes while a card asks for a value. In the composer a key or a password would
 * go to the bot, so these tests press keys and never say into which field.
 */
@RunWith(AndroidJUnit4::class)
class OrtziTypingTest : TypingScreen() {
    @Test
    fun closedKeyboard_staysClosedAndOpensWithATap() {
        rule.onNodeWithTag("composer_input").performClick()
        rule.closeKeyboard()
        cardComesBeside(draft = "")
        rule.onNodeWithTag("secret_input").assertIsFocused()
        Thread.sleep(800) // A keyboard that opens needs a moment.
        assertFalse("the keyboard stays closed", rule.keyboardIsOpen())
        type(VALUE) // A keyboard with real keys.
        theComposerHasNothing()

        rule.onNodeWithTag("secret_input").performClick()
        rule.closeKeyboard()

        // The card goes, the cursor comes back to the composer, and the keyboard is still closed.
        enter()
        receipt("Key sent")
        rule.onNodeWithTag("composer_input").assertIsFocused()
        Thread.sleep(800)
        assertFalse("the keyboard stays closed", rule.keyboardIsOpen())
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitUntil(5_000) { rule.keyboardIsOpen() }
    }
}
