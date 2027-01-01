package com.uesteibar.ortzi

import android.graphics.Bitmap
import android.graphics.Color
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.LocalPictureSource
import com.uesteibar.ortzi.ui.PictureSource
import com.uesteibar.ortzi.ui.PictureViewer
import com.uesteibar.ortzi.ui.Viewed
import com.uesteibar.ortzi.ui.chatPictures
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.PictureContent
import java.util.UUID

/** A picture of 48 megapixels in the viewer, and the parts of a message with a large system font. */
@RunWith(AndroidJUnit4::class)
class OrtziLargePictureTest : LargePictureScreen() {
    /**
     * How much lighter it is where the picture has its white lines than where it has the black ones,
     * when it is drawn [width] wide about the middle. Blurred lines do not stand at their places.
     */
    private fun contrast(name: String, width: Float): Int {
        val seen = rule.onNodeWithTag("viewer_picture_$name").captureToImage().asAndroidBitmap()
            .copy(Bitmap.Config.ARGB_8888, false)
        val (black, white) = (-200..200).partition {
            ((it + 0.5f) / width * WIDTH + WIDTH / 2).toInt() / LINE % 2 == 0
        }
        fun light(places: List<Int>) =
            places.map { Color.red(seen.getPixel(seen.width / 2 + it, seen.height / 2)) }.average()
        return (light(white) - light(black)).toInt()
    }

    @Test
    fun aPictureOf48MegapixelsIsSharpWhenItIsLargeAndNeverWholeInMemory() {
        val bytes = photo()
        val image = ImageRef(UUID.randomUUID().toString(), WIDTH.toUInt(), HEIGHT.toUInt())
        rule.setContent {
            OrtziTheme {
                CompositionLocalProvider(LocalPictureSource provides PictureSource { PictureContent("image/jpeg", bytes) }) {
                    PictureViewer(Viewed("c", "i", listOf(file("lines.jpg", image)), 0), files, there = true) {}
                }
            }
        }
        rule.waitUntil(WAIT_MS) { chatPictures.snapshot().keys.any { it.id == image.id } }
        rule.waitForIdle()
        val whole = chatPictures.snapshot().entries.single { it.key.id == image.id }.value
        val screen = rule.onNodeWithTag("viewer").fetchSemanticsNode().size
        assertTrue(whole.width <= screen.width && whole.height <= screen.height)
        val fit = screen.width - with(rule.density) { 24.dp.toPx() }
        assertTrue(contrast("lines.jpg", fit) < 60)

        rule.onNodeWithTag("viewer_picture_lines.jpg").performSemanticsAction(SemanticsActions.OnClick)

        rule.waitUntil(WAIT_MS) { contrast("lines.jpg", fit * 2.5f) > 120 }
    }
}
