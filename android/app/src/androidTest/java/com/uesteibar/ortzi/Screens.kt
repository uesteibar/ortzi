package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import android.view.accessibility.AccessibilityWindowInfo
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.espresso.Espresso
import androidx.test.platform.app.InstrumentationRegistry
import kotlin.math.roundToInt

private fun shell(command: String) {
    val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
    ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
}

/** Runs [test] on a screen of this size and system font, and gives the screen back. */
fun onScreen(widthDp: Int, heightDp: Int, fontScale: Float, test: () -> Unit) {
    val density = InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics.density
    shell("wm size ${(widthDp * density).roundToInt()}x${(heightDp * density).roundToInt()}")
    shell("settings put system font_scale $fontScale")
    try {
        test()
    } finally {
        shell("wm size reset")
        shell("settings put system font_scale 1.0")
    }
}

/** Back where no keyboard is up. */
fun ComposeTestRule.pressBack() {
    Espresso.pressBack()
}

/** The system's Back, which the keyboard sees before the app does. */
fun pressSystemBack() = shell("input keyevent KEYCODE_BACK")

/** After a tap on a field: waits until the soft keyboard is up. */
fun AndroidComposeTestRule<*, MainActivity>.awaitKeyboard(fieldTag: String) = awaitKeyboardUp()

/** What the app is told: true from when the keyboard is asked for until it has slid away. */
fun AndroidComposeTestRule<*, MainActivity>.keyboardIsOpen(): Boolean = runOnUiThread {
    ViewCompat.getRootWindowInsets(activity.window.decorView)!!.isVisible(WindowInsetsCompat.Type.ime())
}

/**
 * Waits for a keyboard that has come up. It is a window of its own, outside Compose's clock: until
 * that window is there and the composer stands on it, what is measured or tapped is still moving.
 */
fun AndroidComposeTestRule<*, MainActivity>.awaitKeyboardUp() {
    waitUntil(10_000) { keyboardHasAWindow() && composerStandsOnTheKeyboard() }
    awaitStill()
}

/**
 * Closes the keyboard that a tap or a screen has asked for. A close that is asked before the keyboard
 * is up can be lost, and the keyboard then comes up in the middle of what the test does next.
 */
fun AndroidComposeTestRule<*, MainActivity>.closeKeyboard() {
    awaitKeyboardUp()
    Espresso.closeSoftKeyboard()
    awaitKeyboardGone()
    awaitStill()
}

fun AndroidComposeTestRule<*, MainActivity>.awaitKeyboardGone() {
    waitUntil(10_000) { !keyboardIsOpen() && !keyboardHasAWindow() }
}

/** A draft opens its keyboard by itself, a moment after it shows. */
fun AndroidComposeTestRule<*, MainActivity>.closeDraftKeyboard() {
    awaitShown("draft_screen")
    closeKeyboard()
}

/**
 * Closes the sheet that shows [tag] by a tap above it, not by Back: for a while after the keyboard
 * has closed, the system can still give a Back press to it, and the sheet stays.
 */
fun ComposeTestRule.closeSheet(tag: String) {
    onNodeWithTag(tag, useUnmergedTree = true).performTouchInput { click(Offset(centerX, -100.dp.toPx())) }
}

private fun keyboardHasAWindow(): Boolean =
    automationOfAllWindows().windows.any { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }

private fun AndroidComposeTestRule<*, MainActivity>.composerStandsOnTheKeyboard(): Boolean {
    val keyboardTop = runOnUiThread {
        val window = activity.window.decorView
        val height = ViewCompat.getRootWindowInsets(window)!!.getInsets(WindowInsetsCompat.Type.ime()).bottom
        if (height > 0) window.height - height else null
    } ?: return false
    val composer = onNodeWithTag("composer_box").fetchSemanticsNode()
    return composer.positionInWindow.y + composer.size.height <= keyboardTop
}
