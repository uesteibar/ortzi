package com.uesteibar.ortzi

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.os.Looper
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.ui.BotFace
import com.uesteibar.ortzi.ui.CHAT_PICTURES_BYTES
import com.uesteibar.ortzi.ui.ChatPicture
import com.uesteibar.ortzi.ui.LocalPictureSource
import com.uesteibar.ortzi.ui.PictureKey
import com.uesteibar.ortzi.ui.PictureSource
import com.uesteibar.ortzi.ui.chatPictures
import com.uesteibar.ortzi.ui.pictureReads
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.PictureContent
import java.io.ByteArrayOutputStream
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.CyclicBarrier
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

private const val PICTURE_TAG = "picture_under_test"
private const val UNREAD_TAG = "picture_unread"
private const val WAIT_MS = 5_000L

/** EXIF orientation 6: the stored rows are turned a quarter to the right to be seen. */
private const val TURNED_RIGHT: Byte = 6

@RunWith(AndroidJUnit4::class)
class OrtziPicturesTest {

    @get:Rule
    val rule = createComposeRule()

    private val gates = mutableListOf<CountDownLatch>()

    @Before
    fun emptyCache() = chatPictures.evictAll()

    @After
    fun releaseReads() = gates.forEach { it.countDown() }

    private fun gate() = CountDownLatch(1).also { gates += it }

    /** An id of its own, as another content has: the caches live as long as the process. */
    private fun newId() = UUID.randomUUID().toString()

    /** A JPEG of [width] by [height], its left half red and its right half blue. */
    private fun jpeg(width: Int, height: Int): ByteArray {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(Color.BLUE)
        canvas.drawRect(0f, 0f, width / 2f, height.toFloat(), Paint().apply { color = Color.RED })
        val out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, 95, out)
        bitmap.recycle()
        return out.toByteArray()
    }

    /** [jpeg] with an EXIF block that says how the camera was held. */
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

    private fun content(bytes: ByteArray) = PictureContent("image/jpeg", bytes)

    private fun image(id: String, width: Int, height: Int) = ImageRef(id, width.toUInt(), height.toUInt())

    private fun show(source: PictureSource, image: () -> ImageRef?) {
        rule.setContent {
            CompositionLocalProvider(LocalPictureSource provides source) {
                image()?.let {
                    ChatPicture(
                        image = it,
                        name = it.id,
                        maxWidth = 240.dp,
                        modifier = Modifier.testTag(PICTURE_TAG),
                        unread = { BasicText("unread", Modifier.testTag(UNREAD_TAG)) },
                    )
                }
            }
        }
    }

    private fun drawn(id: String) = chatPictures.snapshot().entries.firstOrNull { it.key.id == id }

    private fun awaitPicture(name: String) = rule.waitUntil(WAIT_MS) {
        rule.onAllNodes(hasContentDescription(name)).fetchSemanticsNodes().isNotEmpty()
    }

    /**
     * Returns when every read and decode that was under way has ended: each of these two holds
     * one of the two places for reads until the other has the second one.
     */
    private fun awaitReads() {
        val both = CyclicBarrier(2)
        runBlocking {
            List(2) { launch { withContext(pictureReads) { both.await(30, TimeUnit.SECONDS) } } }.joinAll()
        }
    }

    @Test
    fun aPictureIsReadOffTheMainThreadAndDecodedAtTheSizeItIsDrawn() {
        val photo = content(jpeg(2000, 1500))
        val id = newId()
        var readOnMain = true
        show({ readOnMain = Looper.myLooper() == Looper.getMainLooper(); photo }) { image(id, 2000, 1500) }

        awaitPicture(id)

        assertFalse(readOnMain)
        val node = rule.onNodeWithTag(PICTURE_TAG).fetchSemanticsNode()
        val bitmap = drawn(id)!!.value.asAndroidBitmap()
        assertEquals(node.size.width, bitmap.width)
        assertEquals(node.size.height, bitmap.height)
        assertTrue(bitmap.width < 2000)
    }

    @Test
    fun thePlaceHasItsSizeBeforeThePictureIsThere() {
        val photo = content(jpeg(2000, 1500))
        val id = newId()
        val read = gate()
        show({ read.await(30, TimeUnit.SECONDS); photo }) { image(id, 2000, 1500) }

        rule.onNodeWithTag(PICTURE_TAG).assertWidthIsEqualTo(240.dp).assertHeightIsEqualTo(180.dp)
        rule.onAllNodes(hasContentDescription(id)).assertCountEquals(0)

        read.countDown()
        awaitPicture(id)
        rule.onNodeWithTag(PICTURE_TAG).assertWidthIsEqualTo(240.dp).assertHeightIsEqualTo(180.dp)
    }

    @Test
    fun theCacheStaysUnderItsLimit() {
        val photo = content(jpeg(2000, 1500))
        var shown by mutableStateOf<ImageRef?>(null)
        show({ photo }) { shown }
        val evicted = chatPictures.evictionCount()

        repeat(60) {
            val id = newId()
            shown = image(id, 2000, 1500)
            awaitPicture(id)
            assertTrue(chatPictures.size() <= CHAT_PICTURES_BYTES)
        }

        assertTrue(chatPictures.evictionCount() > evicted)
    }

    @Test
    fun aTurnedPhotoStandsRight() {
        // Stored 64 wide and 32 high, seen 32 wide and 64 high with the red half at the top.
        val photo = content(turned(jpeg(64, 32), TURNED_RIGHT))
        val id = newId()
        show({ photo }) { image(id, 32, 64) }

        awaitPicture(id)

        val bitmap = drawn(id)!!.value.asAndroidBitmap().copy(Bitmap.Config.ARGB_8888, false)
        assertTrue(bitmap.height > bitmap.width)
        val top = bitmap.getPixel(bitmap.width / 2, bitmap.height / 4)
        val bottom = bitmap.getPixel(bitmap.width / 2, bitmap.height * 3 / 4)
        assertTrue(Color.red(top) > 200 && Color.blue(top) < 60)
        assertTrue(Color.blue(bottom) > 200 && Color.red(bottom) < 60)
    }

    @Test
    fun aRowThatLeavesTheScreenDecodesNothing() {
        val photo = content(jpeg(2000, 1500))
        val id = newId()
        val started = gate()
        val read = gate()
        var shown by mutableStateOf<ImageRef?>(image(id, 2000, 1500))
        show({ started.countDown(); read.await(30, TimeUnit.SECONDS); photo }) { shown }
        rule.waitUntil(WAIT_MS) { started.count == 0L }

        shown = null
        rule.waitForIdle()
        read.countDown()
        awaitReads()

        assertEquals(emptyList<PictureKey>(), chatPictures.snapshot().keys.filter { it.id == id })
    }

    @Test
    fun aPictureThatCannotBeReadGivesWayToItsStandInAndIsAskedAgainWhenTheRowComesAgain() {
        val photo = content(jpeg(200, 100))
        val id = newId()
        val asked = AtomicInteger()
        var shown by mutableStateOf<ImageRef?>(image(id, 200, 100))
        show({ if (asked.incrementAndGet() == 1) error("not held") else photo }) { shown }
        rule.waitUntil(WAIT_MS) {
            rule.onAllNodes(hasTestTag(UNREAD_TAG)).fetchSemanticsNodes().isNotEmpty()
        }

        shown = null
        rule.waitForIdle()
        shown = image(id, 200, 100)

        awaitPicture(id)
        assertEquals(2, asked.get())
    }

    @Test
    fun anAvatarThatCannotBeReadLeavesTheDrawnFaceNotThePictureOfTheBotBefore() {
        val photo = content(jpeg(64, 64))
        val first = newId()
        val second = newId()
        // Two bots that look alike but for their pictures, in one place, as a header is.
        fun bot(image: String) = Face(FaceShape.CIRCLE, "#f2701d", emptyList(), image)
        var face by mutableStateOf(bot(first))
        val source = PictureSource { if (it == first) photo else error("not held") }
        rule.setContent {
            CompositionLocalProvider(LocalPictureSource provides source) {
                BotFace(face = face, size = 44.dp)
            }
        }
        rule.waitUntil(WAIT_MS) {
            rule.onAllNodes(hasTestTag("face_image")).fetchSemanticsNodes().isNotEmpty()
        }

        face = bot(second)
        rule.waitForIdle()
        awaitReads()

        rule.onAllNodes(hasTestTag("face_image")).assertCountEquals(0)
    }

    @Test
    fun anAvatarThatWasReadShowsAtOnceWhenItComesAgain() {
        val photo = content(jpeg(64, 64))
        val asked = AtomicInteger()
        var readOnMain = true
        val source = PictureSource {
            readOnMain = Looper.myLooper() == Looper.getMainLooper()
            // A second read would fail, and the drawn face would show in its place.
            if (asked.incrementAndGet() == 1) photo else error("asked twice")
        }
        val id = newId()
        var face by mutableStateOf<Face?>(Face(FaceShape.CIRCLE, "#f2701d", emptyList(), id))
        rule.setContent {
            CompositionLocalProvider(LocalPictureSource provides source) {
                face?.let { BotFace(face = it, size = 44.dp) }
            }
        }
        rule.waitUntil(WAIT_MS) {
            rule.onAllNodes(hasTestTag("face_image")).fetchSemanticsNodes().isNotEmpty()
        }

        face = null
        rule.waitForIdle()
        face = Face(FaceShape.SQUIRCLE, "#ffffff", emptyList(), id)
        rule.waitForIdle()

        rule.onAllNodes(hasTestTag("face_image")).assertCountEquals(1)
        assertEquals(1, asked.get())
        assertFalse(readOnMain)
    }
}
