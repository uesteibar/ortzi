package com.uesteibar.ortzi

import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.espresso.Espresso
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
    private fun keyboardIsOpen(): Boolean = rule.runOnUiThread {
        ViewCompat.getRootWindowInsets(rule.activity.window.decorView)!!
            .isVisible(WindowInsetsCompat.Type.ime())
    }

    @Test
    fun closedKeyboard_staysClosedAndOpensWithATap() {
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
        Espresso.closeSoftKeyboard()
        rule.waitUntil(5_000) { !keyboardIsOpen() }
        cardComesBeside(draft = "")
        rule.onNodeWithTag("secret_input").assertIsFocused()
        Thread.sleep(800) // A keyboard that opens needs a moment.
        assertFalse("the keyboard stays closed", keyboardIsOpen())
        type(VALUE) // A keyboard with real keys.
        theComposerHasNothing()

        rule.onNodeWithTag("secret_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
        Espresso.closeSoftKeyboard()
        rule.waitUntil(5_000) { !keyboardIsOpen() }

        // The card goes, the cursor comes back to the composer, and the keyboard is still closed.
        enter()
        receipt("Key sent")
        rule.onNodeWithTag("composer_input").assertIsFocused()
        Thread.sleep(800)
        assertFalse("the keyboard stays closed", keyboardIsOpen())
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
    }
}
