package com.uesteibar.ortzi

import android.graphics.Bitmap
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** A video and a sound of the demo play in place with the phone's own player, and seek. */
@RunWith(AndroidJUnit4::class)
class OrtziPlayersTest : BotFilesScreen() {
    private val video = "video_board-run.mp4"
    private val sound = "sound_summary.ogg"

    /** With `-e shots 1` it keeps pictures of the screen for the report. */
    private fun shot(name: String) {
        if (InstrumentationRegistry.getArguments().getString("shots") == null) return
        rule.waitForIdle()
        val folder = app.getExternalFilesDir("shots")!!
        val picture = instrumentation.uiAutomation.takeScreenshot()
        File(folder, "$name.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun timeOn(tag: String): Int? = wordsOn(tag).firstNotNullOfOrNull { words ->
        Regex("^(\\d+):(\\d\\d)$").find(words)?.let { it.groupValues[1].toInt() * 60 + it.groupValues[2].toInt() }
    }

    @Test
    fun aVideoAndASoundPlayInPlaceSeekAndOneStopsTheOther() {
        scrollTo(video)
        // Small and in sight: its length before any press.
        awaitOn(video, "0:04")
        shot("phone-video-sound")

        rule.onNode(hasContentDescription("Play board-run.mp4")).performClick()
        rule.waitUntil(WAIT_MS) { (timeOn(video) ?: 0) >= 1 }
        shot("phone-video-playing")
        rule.onNodeWithTag("video_seek", useUnmergedTree = true).performTouchInput { click(Offset(width * 0.8f, centerY)) }
        rule.waitUntil(WAIT_MS) { (timeOn(video) ?: 0) >= 3 }

        scrollTo(sound)
        rule.onNode(hasContentDescription("Play summary.ogg")).performClick()
        rule.waitUntil(WAIT_MS) { wordsOn(sound).any { it == "0:01" || it == "0:02" } }
        shot("phone-sound-playing")
        // The video stopped: its play button is back.
        rule.waitUntil(WAIT_MS) {
            rule.onAllNodes(hasContentDescription("Play board-run.mp4")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("sound_seek", useUnmergedTree = true).performTouchInput { click(Offset(width * 0.9f, centerY)) }
        rule.waitUntil(WAIT_MS) { wordsOn(sound).any { it == "0:04" || it == "0:05" } }

        rule.onNodeWithTag("transcript_list").performScrollToNode(hasText("Warning"))
        shot("phone-rich-reply")
    }
}
