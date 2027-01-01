package com.uesteibar.ortzi

import android.graphics.Bitmap
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.util.zip.CRC32
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The real reader on real files, all made up: `sideways.heic` is 4032 × 3024 with a red corner at
 * the top left, turned a quarter to the right by the file itself, and `large.jpg` is the same at
 * 48 megapixels.
 */
@RunWith(AndroidJUnit4::class)
class PictureReaderTest : PictureReaderBase() {
    private fun png(width: Int, height: Int, color: Int): ByteArray {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(color)
        return ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }

    @Test
    fun aLargePngStaysPngOnlyIfSomethingShowsThroughIt() {
        val glass = read(file("glass.png", png(3000, 1000, 0x80336699.toInt())), PickSource.PHOTOS)
        assertEquals(PictureRules.PNG, glass.mimeType)
        assertEquals("glass.png", glass.name)
        assertEquals(2560 to 853, decode(glass.bytes).let { it.width to it.height })
        assertTrue(Color.alpha(decode(glass.bytes).getPixel(10, 10)) < 255)

        val solid = read(file("solid.png", png(3000, 1000, Color.BLUE)), PickSource.PHOTOS)
        assertEquals(PictureRules.JPEG, solid.mimeType)
        assertEquals("solid.jpg", solid.name)
    }

    /** A PNG that says it has two frames: `acTL` after the header, as an APNG has it. */
    private fun animated(png: ByteArray): ByteArray {
        val chunk = ByteBuffer.allocate(20).putInt(8).put("acTL".toByteArray()).putInt(2).putInt(0)
        chunk.putInt(CRC32().apply { update(chunk.array(), 4, 12) }.value.toInt())
        val afterHeader = 8 + 25
        return png.copyOf(afterHeader) + chunk.array() + png.copyOfRange(afterHeader, png.size)
    }

    @Test
    fun anAnimatedPictureIsNeverTouched() {
        for (moving in listOf(asset("moving.webp"), file("moving.png", animated(png(3000, 100, Color.RED))))) {
            val sent = read(moving, PickSource.PHOTOS)

            assertArrayEquals(moving.name, moving.readBytes(), sent.bytes)
        }
    }

    @Test
    fun aPhotoWithinTheLimitKeepsItsBytes() {
        val small = file("small.png", png(800, 600, Color.BLUE))

        val sent = read(small, PickSource.PHOTOS)

        assertArrayEquals(small.readBytes(), sent.bytes)
        assertEquals(null, sent.name)
    }
}
