package com.uesteibar.ortzi

import android.window.OnBackInvokedCallback
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.test.espresso.Espresso
import org.robolectric.RuntimeEnvironment
import org.robolectric.util.ReflectionHelpers

/** Runs [test] on a screen of this size and system font. Robolectric gives both back by itself. */
fun onScreen(widthDp: Int, heightDp: Int, fontScale: Float, test: () -> Unit) {
    RuntimeEnvironment.setQualifiers("w${widthDp}dp-h${heightDp}dp-xxhdpi")
    RuntimeEnvironment.setFontScale(fontScale)
    test()
}

/**
 * The system's Back. A phone hands it to the window's top callback. Espresso on Robolectric sends a
 * key past the callbacks, so the test calls the top one itself.
 */
fun pressSystemBack() {
    val dispatcher = checkNotNull(focusedWindow().findOnBackInvokedDispatcher())
    val top: OnBackInvokedCallback = ReflectionHelpers.callInstanceMethod(dispatcher, "getTopCallback")
    top.onBackInvoked()
}

/**
 * Back where no keyboard is up, once the screen shows what the app knows: Back asks the callback that
 * was composed last, and here a frame is drawn only when a test waits for one.
 */
fun ComposeTestRule.pressBack() {
    waitForIdle()
    pressSystemBack()
}

/** After a tap on a field. Robolectric draws no keyboard: the tap has to have given the field the focus. */
fun AndroidComposeTestRule<*, MainActivity>.awaitKeyboard(fieldTag: String) {
    waitUntil(5_000) { onAllNodes(hasTestTag(fieldTag) and isFocused()).fetchSemanticsNodes().isNotEmpty() }
}

/** Robolectric draws no keyboard: the field gives up the input, and nothing moves. */
fun AndroidComposeTestRule<*, MainActivity>.closeKeyboard() {
    Espresso.closeSoftKeyboard()
    waitForIdle()
}

/** Closes the sheet that shows [tag]: here no keyboard is in the way of Back. */
fun ComposeTestRule.closeSheet(tag: String) = pressBack()

/**
 * Real time for the core's threads, then the same time on the app's clocks. The test runs on the
 * app's thread, so a sleep alone stops the app, and what is checked after it proves nothing.
 */
fun ComposeTestRule.giveTime(millis: Long) {
    Thread.sleep(millis)
    mainClock.advanceTimeBy(millis)
    waitForIdle()
}
