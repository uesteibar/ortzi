package com.uesteibar.ortzi

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** The list of skills at a "/", and the quiet line of a command, over the fixture. */
@RunWith(AndroidJUnit4::class)
class OrtziSlashTest : SlashScreen() {
    private fun keyboardIsOpen(): Boolean = rule.runOnUiThread {
        ViewCompat.getRootWindowInsets(rule.activity.window.decorView)!!
            .isVisible(WindowInsetsCompat.Type.ime())
    }

    /** The system's Back, which the keyboard sees before the app does. */
    private fun back() {
        pressSystemBack()
        rule.waitForIdle()
    }

    @Test
    fun backClosesTheListFirstAndThenTheKeyboard() {
        openById(IDLE)
        tapField()
        slash()

        back()
        rule.waitUntil(5_000) { !rule.shows(LIST) }
        Thread.sleep(500) // A keyboard that closes needs a moment.
        assertTrue("the keyboard is still open", keyboardIsOpen())
        assertEquals("/", written())

        // It stays closed until he starts a new "/".
        write("/meet")
        assertFalse(rule.shows(LIST))

        back()
        rule.waitUntil(5_000) { !keyboardIsOpen() }
        assertTrue(rule.shows("chat_screen"))

        write("")
        tapField()
        slash()
    }

    @Test
    @Phone(height = 560, fontScale = 2f)
    fun inASmallWindowTheFieldStaysInSight() {
        openById(IDLE)
        tapField()
        write("/")
        rule.waitUntil(5_000) { rule.shows(LIST) }
        rule.awaitStill()
        assertTrue(keyboardIsOpen())

        val field = bounds(INPUT)
        assertTrue("the field has no height", field.height > 0.dp)
        rule.onNodeWithTag(INPUT).assertIsDisplayed()
        assertTrue("the list covers the field", bounds(LIST).bottom <= bounds("composer_box").top)
        assertTrue("the list leaves the window", bounds(LIST).top >= 0.dp)
    }
}
