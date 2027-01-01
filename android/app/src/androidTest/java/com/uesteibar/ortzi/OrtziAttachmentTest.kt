package com.uesteibar.ortzi

import android.content.ClipData
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.net.Uri
import android.os.Looper
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertRangeInfoEquals
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import androidx.test.core.app.ActivityScenario
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import com.uesteibar.ortzi.ui.sentKey
import com.uesteibar.ortzi.ui.sentPictures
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
    fun pickerAddsFiles_refusesAnOversizeOne_removeWorks_andSendFilesOnlySettles() {
        val imgUri = "content://ortzi.test/diagram.png"
        val docUri = "content://ortzi.test/notes.txt"
        val bigUri = "content://ortzi.test/huge.bin"
        val imgBytes = makeSamplePngBytes()
        val docBytes = "Draft meeting notes for the release checklist.".toByteArray()
        val fakeReader = FakeAttachmentReader(
            mapOf(
                imgUri to FakeFileEntry("diagram.png", "image/png", imgBytes.size.toLong(), imgBytes, makeSampleThumbnail()),
                docUri to FakeFileEntry("notes.txt", "text/plain", 3_460L, docBytes),
                bigUri to FakeFileEntry(
                    name = "backup-dump.bin",
                    mimeType = "application/octet-stream",
                    sizeBytes = AttachmentPolicy.MAX_BYTES + 1024L,
                    bytes = ByteArray(0),
                ),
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

        // A file over 64 MiB is refused at once, without being read
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().filePickerOverrideForTest = { listOf(bigUri) }
        }
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_attachment_error")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("backup-dump.bin is larger than 64 MB").assertIsDisplayed()
        assertEquals(listOf("diagram.png", "notes.txt"), appState().attachedFilesFor("c_civic").map { it.name })
        assertEquals("File over 64 MiB must never be read", 0, fakeReader.readCalls.get())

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
    fun aSentPictureStandsInItsRowUntilTheCoresCopyIsRead() {
        val imgUri = "content://ortzi.test/standin.png"
        val imgBytes = makeSamplePngBytes()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setAttachmentReaderForTest(
                FakeAttachmentReader(
                    mapOf(
                        imgUri to FakeFileEntry(
                            "standin.png",
                            "image/png",
                            imgBytes.size.toLong(),
                            imgBytes,
                            makeSampleThumbnail(),
                        ),
                    ),
                ),
            )
            st.filePickerOverrideForTest = { listOf(imgUri) }
        }
        openCivicChat()
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) { appState().attachedFilesFor("c_civic").size == 1 }

        rule.onNodeWithTag("composer_action").performClick()

        fun stored() = appState().conversation?.items.orEmpty()
            .mapNotNull { (it.body as? ItemBody.User)?.files?.firstOrNull { file -> file.name == "standin.png" } }
            .firstOrNull()
        rule.waitUntil(5_000) { stored() != null }
        val file = stored()!!
        assertTrue(file.image != null)
        // The row finds the thumbnail of the composer by what the core says of the file.
        assertTrue(sentPictures[sentKey(file.name, file.sizeBytes?.toLong())] != null)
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

    private fun textShare(text: String, title: String? = null): Intent =
        Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, text)
            title?.let { putExtra(Intent.EXTRA_SUBJECT, it) }
        }

    private fun deliver(intent: Intent) {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            rule.activity.deliverNewIntentForTest(intent)
        }
    }

    private fun useReader(reader: AttachmentReader) {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setAttachmentReaderForTest(reader)
        }
    }

    private fun waitForText(text: String) {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(text)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun waitForHome() {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun leaveChat() {
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
    }

    private fun assertNothingHeld() {
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("share_banner")).assertCountEquals(0)
    }

    @Test
    fun sharedLink_waitsOnHome_andGoesIntoTheNextComposerUnsent_withoutThePreviewPicture() {
        val link = "https://example.org/reading/list?page=2"
        val preview = "content://ortzi.test/preview.png"
        useReader(
            FakeAttachmentReader(
                mapOf(preview to FakeFileEntry("preview.png", "image/png", 3L, "png".toByteArray())),
            ),
        )
        val share = textShare(link, title = "A page title").apply {
            clipData = ClipData.newRawUri(null, Uri.parse(preview))
        }

        deliver(share)

        waitForText("1 link to send: choose a chat")
        openCivicChat()
        rule.waitUntil(5_000) { appState().draftFor("c_civic") == link }
        rule.onNodeWithTag("composer_input").assertTextContains(link)
        assertEquals(emptyList<PickedAttachment>(), appState().attachedFilesFor("c_civic"))
        assertEquals(0, appState().pendingSendsForConversation("c_civic").size)
        leaveChat()
        assertNothingHeld()
    }

    @Test
    fun sharedText_takesAnOpenChatHome_andFollowsWhatWasTypedThere() {
        openCivicChat()
        rule.onNodeWithTag("composer_input").performTextInput("Look at this:")

        deliver(textShare("see https://example.org and tell me"))

        waitForHome()
        waitForText("Text to send: choose a chat")
        openCivicChat()
        rule.waitUntil(5_000) {
            appState().draftFor("c_civic") == "Look at this:\nsee https://example.org and tell me"
        }
    }

    @Test
    fun aNewShareReplacesTheHeldOne_andDiscardDropsIt() {
        deliver(textShare("first thought"))
        deliver(textShare("second thought"))
        openCivicChat()
        rule.waitUntil(5_000) { appState().draftFor("c_civic") == "second thought" }
        leaveChat()

        deliver(textShare("third thought"))
        waitForText("Text to send: choose a chat")
        rule.onNodeWithTag("share_discard").performClick()

        assertNothingHeld()
        openCivicChat()
        assertEquals("second thought", appState().draftFor("c_civic"))
    }

    @Test
    fun fileSharedWithACaption_putsBothInTheComposer() {
        val uri = "content://ortzi.test/spec.pdf"
        useReader(
            FakeAttachmentReader(
                mapOf(uri to FakeFileEntry("spec.pdf", "application/pdf", 3L, "pdf".toByteArray())),
            ),
        )

        deliver(
            Intent(Intent.ACTION_SEND).apply {
                type = "application/pdf"
                putExtra(Intent.EXTRA_STREAM, Uri.parse(uri))
                putExtra(Intent.EXTRA_TEXT, "The spec for tomorrow")
            },
        )

        waitForText("1 file to send: choose a chat")
        openCivicChat()
        rule.waitUntil(5_000) { appState().draftFor("c_civic") == "The spec for tomorrow" }
        assertEquals(listOf("spec.pdf"), appState().attachedFilesFor("c_civic").map { it.name })
    }

    @Test
    fun fileShareStillBeingRead_doesNotReplaceALaterShare() {
        val uri = "content://ortzi.test/slow.pdf"
        val reading = CountDownLatch(1)
        val release = CountDownLatch(1)
        val files = FakeAttachmentReader(
            mapOf(uri to FakeFileEntry("slow.pdf", "application/pdf", 3L, "pdf".toByteArray())),
        )
        useReader(
            object : AttachmentReader by files {
                override fun inspect(uriString: String): AttachmentMetadata {
                    reading.countDown()
                    release.await(5, TimeUnit.SECONDS)
                    return files.inspect(uriString)
                }
            },
        )
        deliver(
            Intent(Intent.ACTION_SEND).apply {
                type = "application/pdf"
                putExtra(Intent.EXTRA_STREAM, Uri.parse(uri))
            },
        )
        assertTrue(reading.await(5, TimeUnit.SECONDS))

        deliver(textShare("the later share"))
        release.countDown()

        // A file that is picked now is read after the slow one, so its arrival shows that both are done.
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().attachUrisForConversation("c_after", listOf(uri))
        }
        rule.waitUntil(5_000) { appState().attachedFilesFor("c_after").isNotEmpty() }
        waitForText("Text to send: choose a chat")
        rule.onAllNodes(hasText("1 file to send: choose a chat")).assertCountEquals(0)
    }

    @Test
    fun shareThatStartsTheApp_isHeld_andARecreationDoesNotBringItBack() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val share = textShare("https://example.org").setClass(context, MainActivity::class.java)

        ActivityScenario.launch<MainActivity>(share).use { started ->
            waitForText("1 link to send: choose a chat")
            rule.onNodeWithTag("share_discard").performClick()
            assertNothingHeld()

            started.recreate()

            assertNothingHeld()
        }
    }

    @Test
    fun shareThatComesBackFromRecents_isNotTakenAgain() {
        deliver(textShare("used before").addFlags(Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY))

        assertNothingHeld()
    }

    @Test
    fun disconnect_dropsTheHeldText() {
        deliver(textShare("for the old gateway"))
        waitForText("Text to send: choose a chat")

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().disconnect()
            appState().enterDemoMode()
        }

        waitForHome()
        assertNothingHeld()
    }

    @Test
    fun fixtureTranscript_showsPictureAndFileChip() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            runCatching {
                rule.onNodeWithTag("home_list")
                    .performScrollToNode(hasTestTag("session_s_ortzi_stack"))
            }.isSuccess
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
    fun effortSlider_holdsTheLevelOfTheDraftAmongAllTheLevelsOfItsModel() {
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

        rule.openControls()

        // All nine levels of its model are stops, and the slider holds the draft's level.
        rule.onNodeWithTag("controls_effort_slider")
            .performScrollTo()
            .assertIsDisplayed()
            .assertRangeInfoEquals(ProgressBarRangeInfo(5f, 0f..8f, 7))
        assertEquals("X-high", rule.sliderLevel())
    }
}
