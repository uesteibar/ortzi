package com.uesteibar.ortzi

import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.LocalMessageActs
import com.uesteibar.ortzi.ui.LocalPictureSource
import com.uesteibar.ortzi.ui.MessageActs
import com.uesteibar.ortzi.ui.PictureSource
import com.uesteibar.ortzi.ui.PictureViewer
import com.uesteibar.ortzi.ui.PieceReader
import com.uesteibar.ortzi.ui.Said
import com.uesteibar.ortzi.ui.Viewed
import com.uesteibar.ortzi.ui.chatPictures
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.Part
import uniffi.ortzi_core.PictureContent
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.UUID

private const val WAIT_MS = 30_000L
private const val WIDTH = 8000
private const val HEIGHT = 6000

/** Lines so thin that they are one grey when the whole picture is on a phone. */
private const val LINE = 6

/** A picture of 48 megapixels in the viewer, and the parts of a message with a large system font. */
@RunWith(AndroidJUnit4::class)
class OrtziLargePictureTest {

    @get:Rule
    val rule = createComposeRule()

    private object NoPhone : FileHost {
        override val folder = File("none")
        override fun open(file: File, type: String) = false
        override fun share(file: File, type: String) = false
        override fun keep(file: File, type: String, picture: Boolean) = ""
    }

    private val files = ChatFiles(NoPhone) { null }

    private fun jpeg(width: Int, height: Int, draw: (Canvas) -> Unit): ByteArray {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.RGB_565)
        draw(Canvas(bitmap))
        val out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, 90, out)
        bitmap.recycle()
        return out.toByteArray()
    }

    private fun photo() = jpeg(WIDTH, HEIGHT) { canvas ->
        canvas.drawColor(Color.WHITE)
        val ink = Paint().apply { color = Color.BLACK }
        for (x in 0 until WIDTH step LINE * 2) {
            canvas.drawRect(x.toFloat(), 0f, (x + LINE).toFloat(), HEIGHT.toFloat(), ink)
        }
    }

    private fun file(name: String, image: ImageRef?, gone: String? = null) =
        FileRef("id_$name", name, "image/jpeg", FileKind.IMAGE, 4_000_000uL, image, opens = true, gone)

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

    @Test
    fun aPartIsReadNoLargerThanItIsDrawn() {
        val reader = PieceReader.of(photo())
        // All of it on 1000 pixels: of each 8 by 8 of its own one is read.
        val whole = reader.read(Rect(0f, 0f, WIDTH.toFloat(), HEIGHT.toFloat()), density = 8f)!!
        assertEquals(1000 to 750, whole.bitmap.width to whole.bitmap.height)
        val part = reader.read(Rect(4000f, 3000f, 4600f, 3900f), density = 1f)!!
        assertEquals(600 to 900, part.bitmap.width to part.bitmap.height)
        assertEquals(Rect(4000f, 3000f, 4600f, 3900f), part.of)
        reader.close()
    }

    /** The lower right quarter as it is seen is red, in whatever way the camera was held. */
    @Test
    fun aPartOfATurnedPhotoIsTheOneThatIsSeen() {
        // Where the red quarter is stored, for each way: right, low.
        val stored = mapOf(
            1 to (true to true), 2 to (false to true), 3 to (false to false), 4 to (true to false),
            5 to (true to true), 6 to (true to false), 7 to (false to false), 8 to (false to true),
        )
        for ((way, quarter) in stored) {
            val (right, low) = quarter
            val plain = jpeg(400, 200) { canvas ->
                canvas.drawColor(Color.BLUE)
                val x = if (right) 200f else 0f
                val y = if (low) 100f else 0f
                canvas.drawRect(x, y, x + 200f, y + 100f, Paint().apply { color = Color.RED })
            }
            val lies = way < 5
            val (width, height) = if (lies) 400f to 200f else 200f to 400f
            val reader = PieceReader.of(turned(plain, way.toByte()))
            fun middle(seen: Rect): Int {
                val piece = reader.read(seen, density = 1f)!!
                assertEquals("way $way", seen, piece.of)
                val bitmap = piece.bitmap.asAndroidBitmap()
                assertEquals("way $way", seen.width.toInt() to seen.height.toInt(), bitmap.width to bitmap.height)
                return bitmap.getPixel(bitmap.width / 2, bitmap.height / 2)
            }
            val red = middle(Rect(width / 2, height / 2, width, height))
            assertTrue("way $way", Color.red(red) > 200 && Color.blue(red) < 60)
            val blue = middle(Rect(0f, 0f, width / 2, height / 2))
            assertTrue("way $way", Color.blue(blue) > 200 && Color.red(blue) < 60)
            reader.close()
        }
    }

    private fun turned(jpeg: ByteArray, orientation: Byte): ByteArray {
        val exif = byteArrayOf(
            0xFF.toByte(), 0xE1.toByte(), 0, 34,
            'E'.code.toByte(), 'x'.code.toByte(), 'i'.code.toByte(), 'f'.code.toByte(), 0, 0,
            'M'.code.toByte(), 'M'.code.toByte(), 0, 42, 0, 0, 0, 8,
            0, 1,
            0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, orientation, 0, 0,
            0, 0, 0, 0,
        )
        return jpeg.copyOfRange(0, 2) + exif + jpeg.copyOfRange(2, jpeg.size)
    }

    private data class Phone(val width: Int, val fontScale: Float)

    @Test
    fun theWordsOfAChipAreWholeOnAnyPhoneWithAnyFont() {
        var phone by mutableStateOf(Phone(411, 1f))
        val gone = "No longer on the gateway"
        val web = "Picture from status.example.com"
        val parts = listOf(
            Part.File(file("orders-may.csv", null, gone)),
            Part.File(file("monday-load.pdf", null)),
            Part.Unloaded("w", web, reason = null, loads = false),
        )
        rule.setContent {
            val context = LocalContext.current
            val configuration = LocalConfiguration.current
            val density = remember(configuration, phone) {
                val config = Configuration(configuration).apply { fontScale = phone.fontScale }
                Density(context.createConfigurationContext(config))
            }
            val acts = remember { MessageActs("c", files, {}, { _, _ -> }, { _, _ -> }) }
            CompositionLocalProvider(LocalDensity provides density, LocalMessageActs provides acts) {
                OrtziTheme {
                    androidx.compose.foundation.layout.Box(Modifier.width((phone.width - 36).dp)) {
                        Said("i", "", parts, margin = 18.dp)
                    }
                }
            }
        }
        for (width in listOf(320, 360, 411)) {
            for (fontScale in listOf(1f, 1.3f, 2f)) {
                rule.runOnIdle { phone = Phone(width, fontScale) }
                rule.waitForIdle()
                for ((tag, name, words) in listOf(
                    Triple("file_orders-may.csv", "orders-may.csv", gone),
                    Triple("file_monday-load.pdf", "monday-load.pdf", "3.8 MB"),
                    // He decides by the address.
                    Triple("unloaded_$web", null, web),
                    Triple("unloaded_$web", null, "Show"),
                )) {
                    rule.onNodeWithTag(tag).assertHeightIsAtLeast(48.dp)
                    expectWhole(phone, tag, words)
                    // With the largest font a name on a narrow phone is cut in its middle.
                    if (name != null && fontScale < 2f) expectWhole(phone, tag, name)
                }
                rule.onNodeWithTag("save_monday-load.pdf").assertHeightIsAtLeast(48.dp)
            }
        }
    }

    private fun expectWhole(phone: Phone, tag: String, words: String) {
        val layouts = mutableListOf<TextLayoutResult>()
        rule.onNode(hasAnyAncestor(hasTestTag(tag)) and hasText(words), useUnmergedTree = true).fetchSemanticsNode()
            .config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        val layout = layouts.single()
        val cut = (0 until layout.lineCount).any { layout.isLineEllipsized(it) } || layout.didOverflowHeight
        assertTrue("$phone cuts \"$words\"", !cut)
    }
}
