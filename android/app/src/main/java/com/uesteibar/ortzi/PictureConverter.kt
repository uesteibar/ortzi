package com.uesteibar.ortzi

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.net.Uri
import java.io.ByteArrayOutputStream
import java.io.DataInputStream

/** The header says that the bytes go as they are: nothing is decoded. */
private class KeptAsItIs : RuntimeException()

/**
 * The picture of [file] written anew, where [PictureRules] say so, or null where its bytes go as
 * they are. The decoder turns it the right way up and gives it at its new size: it is never held
 * at its full one. Call it off the main thread.
 */
internal fun convertedPicture(resolver: ContentResolver, file: PickedAttachment): AttachmentReadResult? {
    val uri = Uri.parse(file.uriString)
    var plan: PicturePlan.Convert? = null
    val bitmap = try {
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri)) { decoder, info, _ ->
            val animated = info.isAnimated || (info.mimeType == PictureRules.PNG && isAnimatedPng(resolver, uri))
            val decided = PictureRules.plan(
                file.source,
                file.name,
                info.mimeType,
                info.size.width,
                info.size.height,
                animated,
            )
            val convert = decided as? PicturePlan.Convert ?: throw KeptAsItIs()
            plan = convert
            decoder.setTargetSize(convert.width, convert.height)
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
        }
    } catch (_: KeptAsItIs) {
        return null
    } catch (_: Exception) {
        // A HEIC never goes up as it is. What else cannot be decoded is a file like any other.
        val heic = PictureRules.isHeic(file.name, file.mimeType)
        return if (heic) AttachmentReadResult.Failed("${file.name} could not be read") else null
    }
    val transparent = plan?.mayKeepTransparency == true && bitmap.showsThrough()
    val mimeType = if (transparent) PictureRules.PNG else PictureRules.JPEG
    val out = ByteArrayOutputStream()
    val format = if (transparent) Bitmap.CompressFormat.PNG else Bitmap.CompressFormat.JPEG
    val written = bitmap.compress(format, PictureRules.JPEG_QUALITY, out)
    bitmap.recycle()
    if (!written) return AttachmentReadResult.Failed("${file.name} could not be read")
    return AttachmentReadResult.Ready(
        out.toByteArray(),
        name = PictureRules.convertedName(file.name, mimeType),
        mimeType = mimeType,
    )
}

private fun Bitmap.showsThrough(): Boolean {
    if (!hasAlpha()) return false
    val row = IntArray(width)
    return (0 until height).any { y ->
        getPixels(row, 0, width, 0, y, width, 1)
        row.any { it ushr 24 != 0xFF }
    }
}

private const val PNG_SIGNATURE_BYTES = 8
private const val PNG_CHECKSUM_BYTES = 4

/** An APNG says so in an `acTL` chunk before its first picture data. The decoder does not. */
private fun isAnimatedPng(resolver: ContentResolver, uri: Uri): Boolean = try {
    resolver.openInputStream(uri)?.use { stream ->
        val data = DataInputStream(stream.buffered())
        data.skipNBytesCompat(PNG_SIGNATURE_BYTES)
        var found: Boolean? = null
        while (found == null) {
            val length = data.readInt()
            val type = ByteArray(4).also { data.readFully(it) }.decodeToString()
            when (type) {
                "acTL" -> found = true
                "IDAT" -> found = false
                else -> data.skipNBytesCompat(length + PNG_CHECKSUM_BYTES)
            }
        }
        found
    } ?: false
} catch (_: Exception) {
    false
}

/** `skipNBytes` is Java 12. Fails at the end of the stream, as that does. */
private fun DataInputStream.skipNBytesCompat(count: Int) {
    var left = count
    while (left > 0) {
        val skipped = skipBytes(left)
        if (skipped <= 0) {
            readByte()
            left -= 1
        } else {
            left -= skipped
        }
    }
}
