package com.uesteibar.ortzi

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
