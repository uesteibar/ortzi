package com.uesteibar.ortzi

import android.content.Context
import android.graphics.ImageDecoder
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.FileSize
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.nio.ByteBuffer
import java.util.Base64
import java.util.Locale
import kotlin.math.roundToInt

object AttachmentPolicy {
    const val MAX_BYTES: Long = 64L * 1024L * 1024L
    const val THUMBNAIL_MAX_PX: Int = 160
    const val DEFAULT_MIME: String = "application/octet-stream"
    const val DEFAULT_NAME: String = "file"

    fun tooLargeMessage(name: String): String = "${normalizeFileName(name)} is larger than 64 MB"

    fun isImageMime(mimeType: String): Boolean =
        mimeType.trim().lowercase(Locale.US).startsWith("image/")

    fun normalizeFileName(raw: String?): String {
        val last = raw.orEmpty()
            .substringAfterLast('/')
            .substringAfterLast('\\')
            .trim()
        return if (last.isEmpty()) DEFAULT_NAME else last
    }

    fun formatFileSize(bytes: Long): String {
        val safe = bytes.coerceAtLeast(0L)
        if (safe < 1024L) return "$safe B"
        val kb = safe / 1024.0
        if (kb < 1024.0) {
            return if (kb < 10.0) {
                String.format(Locale.US, "%.1f KB", kb)
            } else {
                "${kb.roundToInt()} KB"
            }
        }
        val mb = kb / 1024.0
        return if (mb < 10.0) {
            String.format(Locale.US, "%.1f MB", mb)
        } else {
            "${mb.roundToInt()} MB"
        }
    }

    private val ONE_WEB_ADDRESS = Regex("https?://\\S+", RegexOption.IGNORE_CASE)

    /** Files are named before the text that came with them. */
    fun shareBannerLabel(fileCount: Int, text: String?): String {
        val what = when {
            fileCount == 1 -> "1 file"
            fileCount > 1 -> "$fileCount files"
            text != null && ONE_WEB_ADDRESS.matches(text) -> "1 link"
            else -> "Text"
        }
        return "$what to send: choose a chat"
    }

    fun encodeAttachment(name: String, mimeType: String, bytes: ByteArray): Attachment =
        Attachment(
            name = normalizeFileName(name),
            mimeType = mimeType.ifBlank { DEFAULT_MIME },
            dataBase64 = Base64.getEncoder().encodeToString(bytes),
        )

    /**
     * Reads at most [maxBytes] from [stream]. If the stream produces more than [maxBytes], stops
     * immediately without buffering the rest and returns null.
     */
    fun readBounded(stream: InputStream, maxBytes: Long = MAX_BYTES): ByteArray? {
        val out = ByteArrayOutputStream()
        val buf = ByteArray(64 * 1024)
        var total = 0L
        while (true) {
            val read = stream.read(buf)
            if (read <= 0) break
            total += read.toLong()
            if (total > maxBytes) {
                return null
            }
            out.write(buf, 0, read)
        }
        return out.toByteArray()
    }
}

data class AttachmentMetadata(
    val name: String,
    val mimeType: String,
    val sizeBytes: Long?,
)

sealed interface AttachmentReadResult {
    /** [name] and [mimeType] are given where the bytes are not the file as it was picked. */
    data class Ready(val bytes: ByteArray, val name: String? = null, val mimeType: String? = null) :
        AttachmentReadResult
    data class TooLarge(val name: String) : AttachmentReadResult
    data class Failed(val reason: String) : AttachmentReadResult
}

sealed interface AttachmentInspectOutcome {
    data class Accepted(val file: PickedAttachment) : AttachmentInspectOutcome
    data class Refused(val message: String) : AttachmentInspectOutcome
}

data class PickedAttachment(
    val id: String,
    val uriString: String,
    val name: String,
    val mimeType: String,
    val sizeBytes: Long?,
    val isImage: Boolean,
    val thumbnail: ImageBitmap? = null,
    val source: PickSource = PickSource.FILES,
    /** What goes up for it, where the app has it already: it is not read again. */
    val held: Attachment? = null,
    /** How large it is once it is written anew, where that was measured. */
    val sentBytes: Long? = null,
) {
    /** It will be written anew, and how large it gets has not been measured. */
    val sentSizeUnknown: Boolean
        get() = held == null && sentBytes == null && PictureRules.mayConvert(source, name, mimeType)

    /** What the core's limits are judged by: a picture counts as it will be sent. */
    fun asSent(bytes: Long? = sentBytes ?: sizeBytes): FileSize =
        FileSize(name, mimeType, (bytes ?: 0L).coerceAtLeast(0L).toULong())
}

private fun thumbnailOf(source: ImageDecoder.Source, maxPx: Int): ImageBitmap? = try {
    ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
        var sample = 1
        while ((info.size.width / sample) > maxPx * 2 || (info.size.height / sample) > maxPx * 2) {
            sample *= 2
        }
        decoder.setTargetSampleSize(sample)
    }.asImageBitmap()
} catch (_: Throwable) {
    null
}

/** A file of a message that did not go, on its way back into the composer. Its id is not given yet. */
fun pickedFrom(attachment: Attachment): PickedAttachment {
    val bytes = Base64.getDecoder().decode(attachment.dataBase64)
    val isImage = AttachmentPolicy.isImageMime(attachment.mimeType)
    return PickedAttachment(
        id = "",
        uriString = "",
        name = attachment.name,
        mimeType = attachment.mimeType,
        sizeBytes = bytes.size.toLong(),
        isImage = isImage,
        thumbnail = if (isImage) {
            thumbnailOf(ImageDecoder.createSource(ByteBuffer.wrap(bytes)), AttachmentPolicy.THUMBNAIL_MAX_PX)
        } else {
            null
        },
        held = attachment,
    )
}

/**
 * Abstraction over Android [android.content.ContentResolver] so file size checks and off-main-thread
 * reads can be verified in JVM unit tests and doubled in fixture instrumented tests.
 */
interface AttachmentReader {
    fun inspect(uriString: String): AttachmentMetadata
    fun readBytes(uriString: String, maxBytes: Long = AttachmentPolicy.MAX_BYTES): AttachmentReadResult

    /** What goes up for [file]: its bytes, or the picture written anew. */
    fun read(file: PickedAttachment, maxBytes: Long = AttachmentPolicy.MAX_BYTES): AttachmentReadResult =
        readBytes(file.uriString, maxBytes)

    fun decodeThumbnail(uriString: String, maxPx: Int = AttachmentPolicy.THUMBNAIL_MAX_PX): ImageBitmap? = null
}

/**
 * Pure validation and encoding logic shared between production Android and JVM unit tests.
 */
object AttachmentValidator {
    fun inspectAndAccept(
        reader: AttachmentReader,
        uriString: String,
        id: String,
        maxBytes: Long = AttachmentPolicy.MAX_BYTES,
    ): AttachmentInspectOutcome {
        val meta = try {
            reader.inspect(uriString)
        } catch (_: Throwable) {
            return AttachmentInspectOutcome.Refused("Could not read the selected file")
        }
        val cleanName = AttachmentPolicy.normalizeFileName(meta.name)
        val size = meta.sizeBytes
        if (size != null && size > maxBytes) {
            return AttachmentInspectOutcome.Refused(AttachmentPolicy.tooLargeMessage(cleanName))
        }
        val mime = meta.mimeType.ifBlank { AttachmentPolicy.DEFAULT_MIME }
        val isImage = AttachmentPolicy.isImageMime(mime)
        val thumb = if (isImage) {
            try {
                reader.decodeThumbnail(uriString)
            } catch (_: Throwable) {
                null
            }
        } else {
            null
        }
        return AttachmentInspectOutcome.Accepted(
            PickedAttachment(
                id = id,
                uriString = uriString,
                name = cleanName,
                mimeType = mime,
                sizeBytes = size,
                isImage = isImage,
                thumbnail = thumb,
            ),
        )
    }

    fun readAndEncodeAll(
        reader: AttachmentReader,
        files: List<PickedAttachment>,
        maxBytes: Long = AttachmentPolicy.MAX_BYTES,
    ): Result<List<Attachment>> {
        val encoded = ArrayList<Attachment>(files.size)
        for (file in files) {
            if (file.held != null) {
                encoded.add(file.held)
                continue
            }
            val knownSize = file.sizeBytes
            if (knownSize != null && knownSize > maxBytes) {
                return Result.failure(IllegalArgumentException(AttachmentPolicy.tooLargeMessage(file.name)))
            }
            when (val res = reader.read(file, maxBytes)) {
                is AttachmentReadResult.Ready -> {
                    encoded.add(
                        AttachmentPolicy.encodeAttachment(
                            name = res.name ?: file.name,
                            mimeType = res.mimeType ?: file.mimeType,
                            bytes = res.bytes,
                        ),
                    )
                }

                is AttachmentReadResult.TooLarge -> {
                    return Result.failure(
                        IllegalArgumentException(AttachmentPolicy.tooLargeMessage(res.name)),
                    )
                }

                is AttachmentReadResult.Failed -> {
                    return Result.failure(IllegalArgumentException(res.reason))
                }
            }
        }
        return Result.success(encoded)
    }
}

class AndroidAttachmentReader(context: Context) : AttachmentReader {
    private val appContext = context.applicationContext
    private val resolver = appContext.contentResolver

    override fun inspect(uriString: String): AttachmentMetadata {
        val uri = Uri.parse(uriString)
        var name: String? = null
        var size: Long? = null

        try {
            resolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                null,
                null,
                null,
            )?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (nameIdx >= 0 && !cursor.isNull(nameIdx)) {
                        name = cursor.getString(nameIdx)
                    }
                    val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                        val rawSize = cursor.getLong(sizeIdx)
                        if (rawSize >= 0L) {
                            size = rawSize
                        }
                    }
                }
            }
        } catch (_: Throwable) {
        }

        if (size == null) {
            try {
                resolver.openAssetFileDescriptor(uri, "r")?.use { afd ->
                    if (afd.length >= 0L) {
                        size = afd.length
                    }
                }
            } catch (_: Throwable) {
            }
        }

        val cleanName = AttachmentPolicy.normalizeFileName(name ?: uri.lastPathSegment)
        val mimeFromResolver = try {
            resolver.getType(uri)
        } catch (_: Throwable) {
            null
        }
        val mime = mimeFromResolver?.takeIf { it.isNotBlank() }
            ?: guessMimeFromName(cleanName)
            ?: AttachmentPolicy.DEFAULT_MIME

        return AttachmentMetadata(
            name = cleanName,
            mimeType = mime,
            sizeBytes = size,
        )
    }

    override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult {
        val meta = inspect(uriString)
        val knownSize = meta.sizeBytes
        if (knownSize != null && knownSize > maxBytes) {
            return AttachmentReadResult.TooLarge(meta.name)
        }
        val uri = Uri.parse(uriString)
        val bytes = try {
            resolver.openInputStream(uri)?.use { stream ->
                AttachmentPolicy.readBounded(stream, maxBytes)
            }
        } catch (_: Throwable) {
            return AttachmentReadResult.Failed("${meta.name} could not be read")
        } ?: return AttachmentReadResult.TooLarge(meta.name)

        return AttachmentReadResult.Ready(bytes)
    }

    override fun read(file: PickedAttachment, maxBytes: Long): AttachmentReadResult =
        file.takeIf { PictureRules.mayConvert(it.source, it.name, it.mimeType) }
            ?.let { convertedPicture(resolver, it) }
            ?: readBytes(file.uriString, maxBytes)

    /** ImageDecoder turns a camera photo the right way, as the row of the sent file does. */
    override fun decodeThumbnail(uriString: String, maxPx: Int): ImageBitmap? =
        thumbnailOf(ImageDecoder.createSource(resolver, Uri.parse(uriString)), maxPx)

    private fun guessMimeFromName(name: String): String? {
        val ext = name.substringAfterLast('.', "").lowercase(Locale.US)
        if (ext.isEmpty()) return null
        return MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)
    }
}
