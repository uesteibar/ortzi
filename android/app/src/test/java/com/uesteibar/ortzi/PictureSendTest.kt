package com.uesteibar.ortzi

import java.util.Base64
import org.junit.Assert.assertEquals
import org.junit.Test

/** A picture that is written anew goes up, and stands on its way, as what it became. */
class PictureSendTest {

    private val picked = PickedAttachment(
        id = "att_1",
        uriString = "content://made-up/IMG_1.heic",
        name = "IMG_1.heic",
        mimeType = "image/heic",
        sizeBytes = 9_000L,
        isImage = true,
        source = PickSource.PHOTOS,
    )

    /** Reads every file as a small JPEG, as the real reader does with a HEIC. */
    private val converting = object : AttachmentReader {
        override fun inspect(uriString: String) = AttachmentMetadata("IMG_1.heic", "image/heic", 9_000L)

        override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult =
            AttachmentReadResult.Failed("read past the picture")

        override fun read(file: PickedAttachment, maxBytes: Long): AttachmentReadResult =
            AttachmentReadResult.Ready(
                byteArrayOf(1, 2, 3, 4, 5),
                name = "IMG_1.jpg",
                mimeType = PictureRules.JPEG,
            )
    }

    @Test
    fun whatGoesUpHasTheNameAndTypeOfItsBytes() {
        val sent = AttachmentValidator.readAndEncodeAll(converting, listOf(picked)).getOrThrow().single()

        assertEquals("IMG_1.jpg", sent.name)
        assertEquals("image/jpeg", sent.mimeType)
        assertEquals(5, Base64.getDecoder().decode(sent.dataBase64).size)
    }

    @Test
    fun theRowOnItsWaySaysTheSame() {
        val sent = AttachmentValidator.readAndEncodeAll(converting, listOf(picked)).getOrThrow()
        val pending = PendingSend(
            id = "pf_1",
            target = VoiceTarget.Conversation("c_1"),
            payload = PendingSendPayload.Files(text = "", files = listOf(picked)),
            status = PendingSendStatus.InFlight,
        )

        val row = PendingSendList.withEncodedAttachments(listOf(pending), "pf_1", sent)
            .single().payload as PendingSendPayload.Files

        assertEquals(
            picked.copy(name = "IMG_1.jpg", mimeType = "image/jpeg", sizeBytes = 5L),
            row.files.single(),
        )
        assertEquals(sent, row.encoded)
    }
}
