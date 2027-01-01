package com.uesteibar.ortzi

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

private const val MB = 1024L * 1024L

/**
 * A message over a limit is refused in the composer, before the send. The limits are the core's; a
 * picture counts as the phone will send it.
 */
@RunWith(AndroidJUnit4::class)
class OrtziSendLimitsTest : AttachMenuScreen() {
    /** Files of any size, without their bytes: [sent] is how large each is once it is written anew. */
    private class Sizes(
        private val picked: Map<String, Pair<String, Long>>,
        private val sent: Int = 0,
    ) : AttachmentReader {
        override fun inspect(uriString: String): AttachmentMetadata {
            val (mimeType, size) = picked.getValue(uriString)
            return AttachmentMetadata(uriString, mimeType, size)
        }

        override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult =
            error("$uriString is not read before the send")

        override fun read(file: PickedAttachment, maxBytes: Long): AttachmentReadResult =
            if (PictureRules.mayConvert(file.source, file.name, file.mimeType)) {
                AttachmentReadResult.Ready(ByteArray(sent), "sent.jpg", PictureRules.JPEG)
            } else {
                readBytes(file.uriString, maxBytes)
            }
    }

    private fun attach(reader: Sizes, vararg names: String, source: PickSource = PickSource.FILES) {
        rule.runOnUiThread {
            state.setAttachmentReaderForTest(reader)
            state.attachUris(IDLE, names.toList(), source)
        }
    }

    private fun refused(line: String) {
        rule.waitUntil(10_000) { rule.shows(QUIET) }
        rule.onNodeWithText(line).assertIsDisplayed()
    }

    @Test
    fun aPictureOver25MbIsNotTaken() {
        openById(IDLE)
        val reader = Sizes(mapOf("map.png" to ("image/png" to 26 * MB), "a.pdf" to ("application/pdf" to MB)))

        attach(reader, "map.png", "a.pdf")

        refused("map.png is larger than 25 MB")
        assertEquals(listOf("a.pdf"), names())
    }

    @Test
    fun filesOver128MbInAllAreNotTaken() {
        openById(IDLE)
        val reader = Sizes((1..3).associate { "part$it.zip" to ("application/zip" to 50 * MB) })

        attach(reader, "part1.zip", "part2.zip", "part3.zip")

        refused("A message takes at most 128 MB")
        assertEquals(listOf("part1.zip", "part2.zip"), names())
    }

    @Test
    fun aLargePhotoCountsAsItWillBeSent() {
        openById(IDLE)
        val reader = Sizes(mapOf("sea.jpg" to ("image/jpeg" to 40 * MB)), sent = 900_000)

        attach(reader, "sea.jpg", source = PickSource.PHOTOS)

        rule.waitUntil(10_000) { names() == listOf("sea.jpg") }
    }

    @Test
    fun aPhotoThatStaysTooLargeIsNotTaken() {
        openById(IDLE)
        val reader = Sizes(
            mapOf("sea.jpg" to ("image/jpeg" to 40 * MB), "a.pdf" to ("application/pdf" to MB)),
            sent = (27 * MB).toInt(),
        )

        attach(reader, "sea.jpg", "a.pdf", source = PickSource.PHOTOS)

        refused("sea.jpg is larger than 25 MB")
        assertEquals(listOf("a.pdf"), names())
    }
}
