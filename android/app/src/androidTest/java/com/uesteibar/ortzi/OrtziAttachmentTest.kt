package com.uesteibar.ortzi

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.net.Uri
import android.os.Looper
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.VoiceNote
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

@RunWith(AndroidJUnit4::class)
class OrtziAttachmentTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun makeSamplePngBytes(width: Int = 120, height: Int = 80): ByteArray {
        val bmp = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        canvas.drawColor(Color.rgb(232, 236, 240))
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.rgb(42, 42, 46)
            style = Paint.Style.FILL
        }
        canvas.drawRoundRect(16f, 16f, width - 16f, height - 16f, 12f, 12f, paint)
        paint.color = Color.rgb(185, 192, 200)
        canvas.drawCircle(width * 0.35f, height * 0.45f, 12f, paint)
        val out = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
        return out.toByteArray()
    }

    private fun makeSampleThumbnail(width: Int = 120, height: Int = 80): ImageBitmap {
        val bmp = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        canvas.drawColor(Color.rgb(232, 236, 240))
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.rgb(42, 42, 46)
            style = Paint.Style.FILL
        }
        canvas.drawRoundRect(16f, 16f, width - 16f, height - 16f, 12f, 12f, paint)
        return bmp.asImageBitmap()
    }

    private data class FakeFileEntry(
        val name: String,
        val mimeType: String,
        val sizeBytes: Long,
        val bytes: ByteArray,
        val thumbnail: ImageBitmap? = null,
    )

    private class FakeAttachmentReader(
        private val entries: Map<String, FakeFileEntry>,
    ) : AttachmentReader {
        val readCalls = AtomicInteger(0)
        val readOnMainThread = AtomicBoolean(false)

        override fun inspect(uriString: String): AttachmentMetadata {
            val e = entries[uriString] ?: error("Unknown test uri: $uriString")
            return AttachmentMetadata(e.name, e.mimeType, e.sizeBytes)
        }

        override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult {
            if (Looper.myLooper() == Looper.getMainLooper()) {
                readOnMainThread.set(true)
            }
            readCalls.incrementAndGet()
            val e = entries[uriString] ?: return AttachmentReadResult.Failed("Not found")
            if (e.sizeBytes > maxBytes) {
                return AttachmentReadResult.TooLarge(e.name)
            }
            return AttachmentReadResult.Ready(e.bytes)
        }

        override fun decodeThumbnail(uriString: String, maxPx: Int): ImageBitmap? =
            entries[uriString]?.thumbnail
    }

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
            .close()
    }

    private fun openCivicChat() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun pickerAddsFiles_removeWorks_andSendFilesOnlySettles() {
        val imgUri = "content://ortzi.test/diagram.png"
        val docUri = "content://ortzi.test/notes.txt"
        val imgBytes = makeSamplePngBytes()
        val docBytes = "Draft meeting notes for the release checklist.".toByteArray()
        val fakeReader = FakeAttachmentReader(
            mapOf(
                imgUri to FakeFileEntry("diagram.png", "image/png", imgBytes.size.toLong(), imgBytes, makeSampleThumbnail()),
                docUri to FakeFileEntry("notes.txt", "text/plain", 3_460L, docBytes),
            ),
        )
        val gate = CountDownLatch(1)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setAttachmentReaderForTest(fakeReader)
            st.filePickerOverrideForTest = { listOf(imgUri, docUri) }
            st.voiceSendGateForTest = { gate.await(10, TimeUnit.SECONDS) }
        }

        openCivicChat()

        // Tap paperclip -> picker double adds both files to the composer strip
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_attachments")).fetchSemanticsNodes().isNotEmpty() &&
                appState().attachedFilesFor("c_civic").size == 2
        }

        // Voice and files do not mix; Send is active with no text
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)
        rule.onNodeWithTag("composer_action").assertIsDisplayed().assertIsEnabled()
        rule.onNodeWithText("notes.txt").assertIsDisplayed()
        rule.onNodeWithText("3.4 KB").assertIsDisplayed()

        // Capture screenshot of the composer with attached files (picture thumbnail + file chip)
        captureScreenshot("i3-android-16-composer-files.png")

        // Verify remove touch target is at least 48 dp and removing drops the file
        val firstId = appState().attachedFilesFor("c_civic")[0].id
        val secondId = appState().attachedFilesFor("c_civic")[1].id
        rule.onNodeWithTag("composer_attachment_remove_$firstId")
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
            .performClick()

        rule.waitUntil(5_000) { appState().attachedFilesFor("c_civic").size == 1 }
        rule.onAllNodes(hasTestTag("composer_attachment_$firstId")).assertCountEquals(0)
        rule.onNodeWithTag("composer_attachment_$secondId").assertIsDisplayed()

        // Send with files only (no text) -> composer clears immediately and pending row appears
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            appState().attachedFilesFor("c_civic").isEmpty() &&
                rule.onAllNodes(hasText("Sending…")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("composer_attachments")).assertCountEquals(0)
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()

        // Release worker -> file read off main thread, core accepts, pending row settles into transcript
        gate.countDown()
        rule.waitUntil(5_000) {
            appState().pendingSendsForConversation("c_civic").isEmpty() &&
                appState().conversation?.items?.any { item ->
                    val u = item.body as? ItemBody.User
                    u != null && u.files.any { it.name == "notes.txt" }
                } == true
        }
        assertFalse("File reading must not run on the main thread", fakeReader.readOnMainThread.get())
        assertEquals(1, fakeReader.readCalls.get())
        rule.onAllNodes(hasText("Sending…")).assertCountEquals(0)
        rule.onNodeWithText("notes.txt").assertIsDisplayed()
    }

    @Test
    fun fileOver64MiB_isRefusedImmediatelyWithoutBeingRead() {
        val bigUri = "content://ortzi.test/huge.bin"
        val fakeReader = FakeAttachmentReader(
            mapOf(
                bigUri to FakeFileEntry(
                    name = "backup-dump.bin",
                    mimeType = "application/octet-stream",
                    sizeBytes = AttachmentPolicy.MAX_BYTES + 1024L,
                    bytes = ByteArray(0),
                ),
            ),
        )

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setAttachmentReaderForTest(fakeReader)
            st.filePickerOverrideForTest = { listOf(bigUri) }
        }

        openCivicChat()
        rule.onNodeWithTag("composer_attach").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_attachment_error")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("backup-dump.bin is larger than 64 MB").assertIsDisplayed()
        assertTrue(appState().attachedFilesFor("c_civic").isEmpty())
        assertEquals("File over 64 MiB must never be read", 0, fakeReader.readCalls.get())
    }

    @Test
    fun refusedFileSend_showsReason_retryAndDiscardWork() {
        val docUri = "content://ortzi.test/report.txt"
        val fakeReader = FakeAttachmentReader(
            mapOf(
                docUri to FakeFileEntry("report.txt", "text/plain", 512L, "report body".toByteArray()),
            ),
        )
        val failNext = AtomicBoolean(true)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setAttachmentReaderForTest(fakeReader)
            st.filePickerOverrideForTest = { listOf(docUri) }
            st.wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun send(
                        conversationId: String,
                        text: String,
                        voice: VoiceNote?,
                        attachments: List<Attachment>,
                    ) {
                        if (attachments.isNotEmpty() && failNext.get()) {
                            throw OrtziException.Refused("Restore it first")
                        }
                        delegate.send(conversationId, text, voice, attachments)
                    }
                }
            }
        }

        openCivicChat()

        // First attempt fails -> shows refusal reason with Try again and Discard
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) { appState().attachedFilesFor("c_civic").size == 1 }
        rule.onNodeWithTag("composer_action").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Try again").assertIsDisplayed()
        rule.onNodeWithText("Discard").assertIsDisplayed()

        // Retry succeeds -> pending row settles cleanly into the transcript
        failNext.set(false)
        rule.onNodeWithText("Try again").performClick()
        rule.waitUntil(5_000) {
            appState().pendingSendsForConversation("c_civic").isEmpty() &&
                appState().conversation?.items?.any { item ->
                    val u = item.body as? ItemBody.User
                    u != null && u.files.any { it.name == "report.txt" }
                } == true
        }
        rule.onAllNodes(hasText("Restore it first")).assertCountEquals(0)

        // Second failed send -> Discard removes the failed row
        failNext.set(true)
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) { appState().attachedFilesFor("c_civic").size == 1 }
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Discard").performClick()
        rule.waitUntil(5_000) {
            appState().pendingSendsForConversation("c_civic").isEmpty()
        }
        rule.onAllNodes(hasText("Restore it first")).assertCountEquals(0)
    }

    @Test
    fun shareIntent_showsQuietLineOnHome_andAttachesToNextOpenedChat() {
        val u1 = "content://ortzi.test/photo1.png"
        val u2 = "content://ortzi.test/spec2.pdf"
        val imgBytes = makeSamplePngBytes()
        val fakeReader = FakeAttachmentReader(
            mapOf(
                u1 to FakeFileEntry("photo1.png", "image/png", imgBytes.size.toLong(), imgBytes, makeSampleThumbnail()),
                u2 to FakeFileEntry("spec2.pdf", "application/pdf", 24_576L, "pdf-bytes".toByteArray()),
            ),
        )

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setAttachmentReaderForTest(fakeReader)
        }

        // Deliver an ACTION_SEND_MULTIPLE share intent to MainActivity
        val shareIntent = Intent(Intent.ACTION_SEND_MULTIPLE).apply {
            type = "*/*"
            putParcelableArrayListExtra(
                Intent.EXTRA_STREAM,
                arrayListOf(Uri.parse(u1), Uri.parse(u2)),
            )
        }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            rule.activity.deliverNewIntentForTest(shareIntent)
        }

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("share_banner")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("2 files to send: choose a chat").assertIsDisplayed()
        rule.onNodeWithTag("share_discard").assertIsDisplayed()

        // Tapping Discard clears the banner
        rule.onNodeWithTag("share_discard").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("share_banner")).fetchSemanticsNodes().isEmpty()
        }

        // Share again, then open a chat -> both files attach to its composer automatically
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            rule.activity.deliverNewIntentForTest(shareIntent)
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("2 files to send: choose a chat")).fetchSemanticsNodes().isNotEmpty()
        }

        openCivicChat()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_attachments")).fetchSemanticsNodes().isNotEmpty() &&
                appState().attachedFilesFor("c_civic").size == 2
        }
        rule.onNodeWithText("spec2.pdf").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)
        rule.onNodeWithTag("composer_action").assertIsEnabled()

        // Returning home: share banner was consumed
        Espresso.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("share_banner")).assertCountEquals(0)
    }

    @Test
    fun fixtureTranscript_showsPictureAndFileChip() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_ortzi_stack")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_ortzi_stack").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                appState().conversation?.id == "s_ortzi_stack"
        }

        val userItem = appState().conversation!!.items.first { item ->
            val u = item.body as? ItemBody.User
            u != null && u.files.isNotEmpty()
        }

        val imageTag = "transcript_file_image_${userItem.id}_0"
        val chipTag = "transcript_file_chip_${userItem.id}_1"
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag(imageTag), useUnmergedTree = true)
                .fetchSemanticsNodes().isNotEmpty()
        }

        val imageNode = rule.onNodeWithTag(imageTag, useUnmergedTree = true)
        imageNode.assertIsDisplayed()
        val imageWidth = imageNode.getUnclippedBoundsInRoot().width
        assertTrue("Picture must be at most 240 dp wide, was $imageWidth", imageWidth <= 240.dp)

        rule.onNodeWithTag(chipTag, useUnmergedTree = true).assertIsDisplayed()
        rule.onNodeWithText("requirements.md", useUnmergedTree = true).assertIsDisplayed()
        rule.onNodeWithText("3.4 KB", useUnmergedTree = true).assertIsDisplayed()

        captureScreenshot("i3-android-16-transcript-files.png")
    }

    @Test
    fun draft_takesFilesInFirstMessage_andCreatesSession() {
        val docUri = "content://ortzi.test/brief.md"
        val fakeReader = FakeAttachmentReader(
            mapOf(
                docUri to FakeFileEntry("brief.md", "text/markdown", 1_024L, "# Draft brief".toByteArray()),
            ),
        )
        val gate = CountDownLatch(1)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setAttachmentReaderForTest(fakeReader)
            st.filePickerOverrideForTest = { listOf(docUri) }
            st.voiceSendGateForTest = { gate.await(10, TimeUnit.SECONDS) }
        }

        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("project_plus_orbit:p_meridian")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_attachments")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("brief.md").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)

        // Send with file only (no text) -> pending row appears in draft, composer returns at once
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Sending…")).fetchSemanticsNodes().isNotEmpty()
        }

        // Release -> draft creates session and opens chat with the attached file
        gate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        val sentItem = appState().conversation?.items?.firstOrNull { item ->
            val u = item.body as? ItemBody.User
            u != null && u.files.any { it.name == "brief.md" }
        }
        assertTrue("Expected created session to contain attached brief.md", sentItem != null)
        rule.onNodeWithTag("transcript_file_chip_${sentItem!!.id}_0", useUnmergedTree = true)
            .assertIsDisplayed()
    }

    @Test
    fun modelSheet_showsNonStandardEffortByNameAlongsideThreeSegments() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("project_plus_orbit:p_meridian")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setDraftEffort(Effort.XHIGH)
        }

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Extra high", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("model_chip").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("effort_other_current").assertIsDisplayed()
        rule.onNodeWithText("Current: Extra high").assertIsDisplayed()
        rule.onNodeWithTag("effort_low").assertIsDisplayed().assertIsNotSelected()
        rule.onNodeWithTag("effort_medium").assertIsDisplayed().assertIsNotSelected()
        rule.onNodeWithTag("effort_high").assertIsDisplayed().assertIsNotSelected()
    }
}
