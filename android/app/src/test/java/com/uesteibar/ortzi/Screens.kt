package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.test.espresso.Espresso
import org.robolectric.RuntimeEnvironment

/** Runs [test] on a screen of this size and system font. Robolectric gives both back by itself. */
fun onScreen(widthDp: Int, heightDp: Int, fontScale: Float, test: () -> Unit) {
    RuntimeEnvironment.setQualifiers("w${widthDp}dp-h${heightDp}dp-xxhdpi")
    RuntimeEnvironment.setFontScale(fontScale)
    test()
}

/** The system's Back. */
fun pressSystemBack() = Espresso.pressBack()

/** After a tap on a field. Robolectric draws no keyboard: the tap has to have given the field the focus. */
fun AndroidComposeTestRule<*, MainActivity>.awaitKeyboard(fieldTag: String) {
    waitUntil(5_000) { onAllNodes(hasTestTag(fieldTag) and isFocused()).fetchSemanticsNodes().isNotEmpty() }
}
