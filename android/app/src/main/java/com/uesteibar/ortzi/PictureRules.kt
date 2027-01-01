package com.uesteibar.ortzi

import java.util.Locale
import kotlin.math.roundToInt

/** Where a file came from. A photo of the library or of the camera goes up at a sane size. */
enum class PickSource(val scalesPictures: Boolean) {
    PHOTOS(true),
    CAMERA(true),

    /** The file picker and a share from another app. */
    FILES(false),
}

sealed interface PicturePlan {
    /** The bytes go as they are. */
    data object Keep : PicturePlan

    /** Written anew at [width] × [height]: as PNG if it [mayKeepTransparency] and has some, else as JPEG. */
    data class Convert(val width: Int, val height: Int, val mayKeepTransparency: Boolean) : PicturePlan
}

/** What a message takes of what was added to it. */
data class Capped<T>(val files: List<T>, val dropped: Boolean)

object PictureRules {
    const val MAX_SIDE = 2560
    const val JPEG_QUALITY = 85
    const val JPEG = "image/jpeg"
    const val PNG = "image/png"

    /** The core's limit and its words (`core/src/files.rs`). */
    const val MOST_FILES = 10
    const val TOO_MANY_FILES = "A message takes at most $MOST_FILES files"

    private const val GIF = "image/gif"
    private val HEIC_TYPES = setOf("image/heic", "image/heif")
    private val HEIC_EXTENSIONS = setOf("heic", "heif")
    private val JPEG_EXTENSIONS = setOf("jpg", "jpeg")

    private fun extensionOf(name: String): String = name.substringAfterLast('.', "").lowercase(Locale.US)

    /** By its type, or by its name where the provider does not know the type. */
    fun isHeic(name: String, mimeType: String): Boolean {
        val mime = mimeType.lowercase(Locale.US)
        if (mime in HEIC_TYPES) return true
        return !mime.startsWith("image/") && extensionOf(name) in HEIC_EXTENSIONS
    }

    /** Whether the file has to be looked into at all. */
    fun mayConvert(source: PickSource, name: String, mimeType: String): Boolean {
        if (isHeic(name, mimeType)) return true
        val mime = mimeType.lowercase(Locale.US)
        return source.scalesPictures && mime.startsWith("image/") && mime != GIF && !mime.endsWith("-sequence")
    }

    fun plan(
        source: PickSource,
        name: String,
        mimeType: String,
        width: Int,
        height: Int,
        animated: Boolean,
    ): PicturePlan {
        if (animated || !mayConvert(source, name, mimeType)) return PicturePlan.Keep
        val heic = isHeic(name, mimeType)
        val longSide = maxOf(width, height)
        if (longSide <= MAX_SIDE) {
            return if (heic) PicturePlan.Convert(width, height, mayKeepTransparency = false) else PicturePlan.Keep
        }
        val scale = MAX_SIDE.toDouble() / longSide
        return PicturePlan.Convert(
            width = (width * scale).roundToInt().coerceAtLeast(1),
            height = (height * scale).roundToInt().coerceAtLeast(1),
            mayKeepTransparency = !heic && mimeType.lowercase(Locale.US) != JPEG,
        )
    }

    /** The name of a picture that was written as [mimeType]. */
    fun convertedName(name: String, mimeType: String): String {
        val extension = extensionOf(name)
        val fits = if (mimeType == PNG) extension == "png" else extension in JPEG_EXTENSIONS
        if (fits) return name
        val base = name.substringBeforeLast('.').ifEmpty { name }
        return "$base.${if (mimeType == PNG) "png" else "jpg"}"
    }

    fun roomLeft(held: Int): Int = (MOST_FILES - held).coerceAtLeast(0)

    /** [held] stays whole, and takes of [added] what it has room for. */
    fun <T> capped(held: List<T>, added: List<T>): Capped<T> {
        val room = roomLeft(held.size)
        return Capped(held + added.take(room), dropped = added.size > room)
    }
}
