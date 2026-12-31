package com.uesteibar.ortzi

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.InputStream
import java.util.Base64
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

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
    fun readAndEncodeAll_readsAndBase64EncodesAcceptedAttachments() {
        val payload = "hello from attachment test".toByteArray()
        val reader = object : AttachmentReader {
            override fun inspect(uriString: String): AttachmentMetadata = AttachmentMetadata(
                name = "notes.txt",
                mimeType = "text/plain",
                sizeBytes = payload.size.toLong(),
            )

            override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult {
                val bytes = AttachmentPolicy.readBounded(ByteArrayInputStream(payload), maxBytes)
                    ?: return AttachmentReadResult.TooLarge("notes.txt")
                return AttachmentReadResult.Ready(bytes)
            }
        }

        val picked = (AttachmentValidator.inspectAndAccept(reader, "content://test/notes", "att_1")
            as AttachmentInspectOutcome.Accepted).file

        val attachments = AttachmentValidator.readAndEncodeAll(reader, listOf(picked)).getOrThrow()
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
    fun formatFileSizeAndShareBannerLabel() {
        assertEquals("0 B", AttachmentPolicy.formatFileSize(0))
        assertEquals("840 B", AttachmentPolicy.formatFileSize(840))
        assertEquals("1.2 KB", AttachmentPolicy.formatFileSize(1_204))
        assertEquals("3.4 KB", AttachmentPolicy.formatFileSize(3_460))
        assertEquals("12 KB", AttachmentPolicy.formatFileSize(12 * 1024))
        assertEquals("1.5 MB", AttachmentPolicy.formatFileSize(1_572_864))
        assertEquals("64 MB", AttachmentPolicy.formatFileSize(AttachmentPolicy.MAX_BYTES))

    }

    @Test
    fun shareBannerNamesTheFiles_orALinkOnlyWhenTheTextIsOneWebAddress() {
        val link = "1 link to send: choose a chat"
        val text = "Text to send: choose a chat"

        assertEquals("1 file to send: choose a chat", AttachmentPolicy.shareBannerLabel(1, "https://example.org"))
        assertEquals("2 files to send: choose a chat", AttachmentPolicy.shareBannerLabel(2, null))
        assertEquals(link, AttachmentPolicy.shareBannerLabel(0, "https://example.org/a?b=c#d"))
        assertEquals(link, AttachmentPolicy.shareBannerLabel(0, "HTTP://example.org"))
        assertEquals(text, AttachmentPolicy.shareBannerLabel(0, "read https://example.org"))
        assertEquals(text, AttachmentPolicy.shareBannerLabel(0, "https://example.org\nhttps://example.com"))
        assertEquals(text, AttachmentPolicy.shareBannerLabel(0, "ftp://example.org"))
        assertEquals(text, AttachmentPolicy.shareBannerLabel(0, "https://"))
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
