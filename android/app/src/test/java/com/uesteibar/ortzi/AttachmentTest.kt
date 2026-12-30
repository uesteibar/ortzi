package com.uesteibar.ortzi

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ortzi_core.Effort
import java.io.ByteArrayInputStream
import java.io.InputStream
import java.util.Base64
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

class AttachmentTest {

    @Test
    fun fileOver64MiB_isRefusedImmediatelyWithoutReadingBytes() {
        val readCalled = AtomicBoolean(false)
        val thumbCalled = AtomicBoolean(false)
        val reader = object : AttachmentReader {
            override fun inspect(uriString: String): AttachmentMetadata = AttachmentMetadata(
                name = "archive.tar.gz",
                mimeType = "application/gzip",
                sizeBytes = AttachmentPolicy.MAX_BYTES + 1L,
            )

            override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult {
                readCalled.set(true)
                error("readBytes must not be called for files over 64 MiB")
            }

            override fun decodeThumbnail(uriString: String, maxPx: Int) = run {
                thumbCalled.set(true)
                null
            }
        }

        val outcome = AttachmentValidator.inspectAndAccept(
            reader = reader,
            uriString = "content://test/huge",
            id = "att_1",
        )

        assertTrue(outcome is AttachmentInspectOutcome.Refused)
        assertEquals(
            "archive.tar.gz is larger than 64 MB",
            (outcome as AttachmentInspectOutcome.Refused).message,
        )
        assertFalse("File over 64 MiB must never be read into memory", readCalled.get())
        assertFalse("Thumbnail must not be decoded for refused file", thumbCalled.get())
    }

    @Test
    fun fileAtExact64MiBLimit_isAcceptedByMetadataCheck() {
        val reader = object : AttachmentReader {
            override fun inspect(uriString: String): AttachmentMetadata = AttachmentMetadata(
                name = "exact.bin",
                mimeType = "application/octet-stream",
                sizeBytes = AttachmentPolicy.MAX_BYTES,
            )

            override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult =
                AttachmentReadResult.Ready(byteArrayOf(1, 2, 3))
        }

        val outcome = AttachmentValidator.inspectAndAccept(
            reader = reader,
            uriString = "content://test/exact",
            id = "att_exact",
        )

        assertTrue(outcome is AttachmentInspectOutcome.Accepted)
        val file = (outcome as AttachmentInspectOutcome.Accepted).file
        assertEquals("exact.bin", file.name)
        assertEquals(AttachmentPolicy.MAX_BYTES, file.sizeBytes)
        assertFalse(file.isImage)
    }

    @Test
    fun readBounded_stopsImmediatelyWhenUnknownSizeStreamExceedsLimit() {
        val bytesSupplied = AtomicInteger(0)
        val limit = 1024L
        val endlessStream = object : InputStream() {
            override fun read(): Int = 0
            override fun read(b: ByteArray, off: Int, len: Int): Int {
                val chunk = minOf(len, 512)
                bytesSupplied.addAndGet(chunk)
                return chunk
            }
        }

        val result = AttachmentPolicy.readBounded(endlessStream, maxBytes = limit)

        assertNull("Stream exceeding limit must return null", result)
        assertTrue(
            "Must stop reading right after exceeding limit, supplied=${bytesSupplied.get()}",
            bytesSupplied.get() <= 2048,
        )
    }

    @Test
    fun readAndEncode_runsOffCallingThreadOnWorker() {
        val payload = "hello from attachment test".toByteArray()
        val callerThread = Thread.currentThread().name
        val readerThread = AtomicReference<String?>(null)
        val done = CountDownLatch(1)
        val encodedRef = AtomicReference<Result<List<uniffi.ortzi_core.Attachment>>?>(null)

        val reader = object : AttachmentReader {
            override fun inspect(uriString: String): AttachmentMetadata = AttachmentMetadata(
                name = "notes.txt",
                mimeType = "text/plain",
                sizeBytes = payload.size.toLong(),
            )

            override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult {
                readerThread.set(Thread.currentThread().name)
                val bytes = AttachmentPolicy.readBounded(ByteArrayInputStream(payload), maxBytes)
                    ?: return AttachmentReadResult.TooLarge("notes.txt")
                return AttachmentReadResult.Ready(bytes)
            }
        }

        val picked = (AttachmentValidator.inspectAndAccept(reader, "content://test/notes", "att_1")
            as AttachmentInspectOutcome.Accepted).file

        val worker = CoreCommandWorker("ortzi-test-attachment-worker")
        try {
            worker.enqueue {
                encodedRef.set(AttachmentValidator.readAndEncodeAll(reader, listOf(picked)))
                done.countDown()
            }
            assertTrue("Worker did not finish in time", done.await(5, TimeUnit.SECONDS))
        } finally {
            worker.shutdown()
        }

        assertNotNull(readerThread.get())
        assertNotEquals("File reading must run off the calling thread", callerThread, readerThread.get())
        assertEquals("ortzi-test-attachment-worker", readerThread.get())

        val attachments = encodedRef.get()!!.getOrThrow()
        assertEquals(1, attachments.size)
        assertEquals("notes.txt", attachments[0].name)
        assertEquals("text/plain", attachments[0].mimeType)
        assertArrayEquals(payload, Base64.getDecoder().decode(attachments[0].dataBase64))
    }

    @Test
    fun composerPolicy_withAttachmentsAndNoText_enablesSendAndHidesMic() {
        val idleWithFiles = ComposerPolicy.resolve(
            botName = "Civic",
            turnRunning = false,
            request = null,
            isEditingQueued = false,
            hasText = false,
            hasAttachments = true,
        )
        assertEquals(ComposerActionMode.SEND, idleWithFiles.mode)
        assertTrue(idleWithFiles.showActionButton)
        assertTrue(idleWithFiles.actionEnabled)
        assertFalse("Voice and files must not mix", idleWithFiles.showMicButton)
        assertFalse(idleWithFiles.showQueueButton)

        val runningWithFiles = ComposerPolicy.resolve(
            botName = "Civic",
            turnRunning = true,
            request = null,
            isEditingQueued = false,
            hasText = false,
            hasAttachments = true,
        )
        assertEquals(ComposerActionMode.STEER, runningWithFiles.mode)
        assertTrue(runningWithFiles.showActionButton)
        assertTrue(runningWithFiles.actionEnabled)
        assertFalse("Voice and files must not mix", runningWithFiles.showMicButton)
        assertFalse("Queue does not carry attachments", runningWithFiles.showQueueButton)
    }

    @Test
    fun formatting_coversAllEffortLevelsAndStandardCheck() {
        val labels = Effort.entries.map { Formatting.effortLabel(it) }
        assertEquals(9, labels.size)
        assertTrue(labels.all { it.isNotBlank() })
        assertEquals("Off", Formatting.effortLabel(Effort.NONE))
        assertEquals("Minimal", Formatting.effortLabel(Effort.MINIMAL))
        assertEquals("Low", Formatting.effortLabel(Effort.LOW))
        assertEquals("Medium", Formatting.effortLabel(Effort.MEDIUM))
        assertEquals("High", Formatting.effortLabel(Effort.HIGH))
        assertEquals("Extra high", Formatting.effortLabel(Effort.XHIGH))
        assertEquals("Max", Formatting.effortLabel(Effort.MAX))
        assertEquals("Ultra", Formatting.effortLabel(Effort.ULTRA))
        assertEquals("Persistent", Formatting.effortLabel(Effort.PERSISTENT))

        assertTrue(Formatting.isStandardEffort(Effort.LOW))
        assertTrue(Formatting.isStandardEffort(Effort.MEDIUM))
        assertTrue(Formatting.isStandardEffort(Effort.HIGH))
        assertFalse(Formatting.isStandardEffort(Effort.NONE))
        assertFalse(Formatting.isStandardEffort(Effort.XHIGH))
        assertFalse(Formatting.isStandardEffort(Effort.MAX))
    }

    @Test
    fun formatFileSizeAndShareBannerLabel() {
        assertEquals("0 B", AttachmentPolicy.formatFileSize(0))
        assertEquals("840 B", AttachmentPolicy.formatFileSize(840))
        assertEquals("1.2 KB", AttachmentPolicy.formatFileSize(1_204))
        assertEquals("3.4 KB", AttachmentPolicy.formatFileSize(3_460))
        assertEquals("12 KB", AttachmentPolicy.formatFileSize(12 * 1024))
        assertEquals("1.5 MB", AttachmentPolicy.formatFileSize(1_572_864))
        assertEquals("64 MB", AttachmentPolicy.formatFileSize(AttachmentPolicy.MAX_BYTES))

        assertEquals("1 file to send: choose a chat", AttachmentPolicy.shareBannerLabel(1))
        assertEquals("2 files to send: choose a chat", AttachmentPolicy.shareBannerLabel(2))
    }

    @Test
    fun pendingSendList_settlesAndRetriesFilesPayload() {
        val file = PickedAttachment(
            id = "att_1",
            uriString = "content://test/spec",
            name = "spec.md",
            mimeType = "text/markdown",
            sizeBytes = 128L,
            isImage = false,
        )
        val p1 = PendingSend(
            id = "pf_1",
            target = VoiceTarget.Conversation("c_civic"),
            payload = PendingSendPayload.Files(text = "", files = listOf(file)),
            status = PendingSendStatus.InFlight,
        )

        val failed = PendingSendList.markFailed(listOf(p1), "pf_1", "Gateway refused")
        assertEquals(PendingSendStatus.Failed("Gateway refused"), failed[0].status)

        val retried = PendingSendList.markInFlight(failed, "pf_1")
        assertEquals(PendingSendStatus.InFlight, retried[0].status)

        val (afterSettle, settled) = PendingSendList.settleMatchingFiles(
            items = retried,
            conversationId = "c_civic",
            fileNames = listOf("spec.md"),
        )
        assertEquals("pf_1", settled?.id)
        assertTrue(afterSettle.isEmpty())
    }
}
