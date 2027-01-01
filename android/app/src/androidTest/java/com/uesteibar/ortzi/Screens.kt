package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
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
fun AndroidComposeTestRule<*, MainActivity>.awaitKeyboard(fieldTag: String) {
    waitUntil(5_000) {
        runOnUiThread {
            ViewCompat.getRootWindowInsets(activity.window.decorView)!!.isVisible(WindowInsetsCompat.Type.ime())
        }
    }
}
