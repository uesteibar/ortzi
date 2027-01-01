package com.uesteibar.ortzi

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.media.ExifInterface
import android.net.Uri
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.ByteArrayOutputStream
import java.io.File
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
class PictureReaderTest {

    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val reader = AndroidAttachmentReader(context)

    private fun file(name: String, bytes: ByteArray): File =
        File(context.cacheDir, "pictures-test").apply { mkdirs() }.resolve(name).apply { writeBytes(bytes) }

    private fun asset(name: String): File = file(
        name,
        InstrumentationRegistry.getInstrumentation().context.assets.open("pictures/$name").use { it.readBytes() },
    )

    private fun read(file: File, source: PickSource): AttachmentReadResult.Ready {
        val uri = Uri.fromFile(file).toString()
        val accepted = AttachmentValidator.inspectAndAccept(reader, uri, "att_1")
        val picked = (accepted as AttachmentInspectOutcome.Accepted).file.copy(source = source)
        return reader.read(picked) as AttachmentReadResult.Ready
    }

    private fun decode(bytes: ByteArray): Bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)!!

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
