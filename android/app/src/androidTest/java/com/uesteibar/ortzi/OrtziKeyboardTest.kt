package com.uesteibar.ortzi

import android.view.KeyEvent
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.onNodeWithTag
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** What the fields that take his words ask of a soft keyboard, and what a real keyboard does in them. */
@RunWith(AndroidJUnit4::class)
class OrtziKeyboardTest : KeyboardScreen() {
    @Test
    fun enterOfASoftKeyboard_addsALine() {
        openCivic()
        type("One")
        press(KeyEvent.KEYCODE_ENTER, flags = KeyEvent.FLAG_SOFT_KEYBOARD or KeyEvent.FLAG_KEEP_TOUCH_MODE)
        type("Two")
        val (keyboard) = keyboardOn("composer_input")
        rule.runOnUiThread { keyboard.commitText("\n", 1) }
        rule.waitForIdle()
        assertEquals("One\nTwo\n", state.draftFor(CIVIC))
        assertTrue(said().none { it.text.startsWith("One") })
    }

    @Test
    fun enterWhileTheKeyboardComposes_doesNotSend() {
        openCivic()
        val (keyboard) = keyboardOn("composer_input")
        val window = (rule.onNodeWithTag("composer_input").fetchSemanticsNode().root as ViewRootForTest).view
        var taken = true
        // In one go: the real keyboard ends a composition that it did not start itself.
        rule.runOnUiThread {
            keyboard.setComposingText("にほ", 1)
            taken = window.dispatchKeyEventPreIme(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER))
        }
        assertFalse("the press is the keyboard's", taken)
        Thread.sleep(500)
        assertTrue(said().none { "にほ" in it.text })
        assertEquals("にほ", state.draftFor(CIVIC))
        // Once the words are in, the next press sends them.
        rule.runOnUiThread { keyboard.finishComposingText() }
        rule.waitForIdle()
        enter()
        awaitSent("にほ")
    }
}
