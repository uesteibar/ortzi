package com.uesteibar.ortzi

import android.graphics.Bitmap
import android.graphics.Color
import android.media.ExifInterface
import androidx.test.ext.junit.runners.AndroidJUnit4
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
    private fun isRed(pixel: Int) = Color.red(pixel) > 150 && Color.blue(pixel) < 90

    /** A quarter to the right puts the corner at the top left at the top right. */
    private fun assertUpright(picture: Bitmap) {
        assertEquals(1920 to 2560, picture.width to picture.height)
        assertTrue("the corner is not at the top right", isRed(picture.getPixel(picture.width - 40, 40)))
        assertTrue("the picture lies on its side", !isRed(picture.getPixel(40, 40)))
    }

    @Test
    fun aHeicFromAnySourceGoesUpAsAnUprightJpeg() {
        val heic = asset("sideways.heic")
        for (source in PickSource.entries) {
            val sent = read(heic, source)

            assertEquals("sideways.jpg", sent.name)
            assertEquals(PictureRules.JPEG, sent.mimeType)
            assertUpright(decode(sent.bytes))
        }
    }

    @Test
    fun aVeryLargePhotoGoesUpUprightAtItsSaneSize() {
        val large = asset("large.jpg")
        ExifInterface(large.path).apply {
            setAttribute(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_ROTATE_90.toString())
            saveAttributes()
        }

        val sent = read(large, PickSource.CAMERA)

        assertEquals(PictureRules.JPEG, sent.mimeType)
        assertTrue("not smaller", sent.bytes.size < large.length())
        assertUpright(decode(sent.bytes))
        // From Files it is a file like any other.
        assertArrayEquals(large.readBytes(), read(large, PickSource.FILES).bytes)
    }
}
