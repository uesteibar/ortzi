package com.uesteibar.ortzi.ui

import android.graphics.ImageDecoder
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziRadii
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.PictureContent
import java.nio.ByteBuffer
import kotlin.math.roundToInt

/** Where the bytes of a picture are read from, by the id of its content. */
internal fun interface PictureSource {
    fun picture(id: String): PictureContent
}

/** The core that is there now. A new one takes the place of the one that was closed. */
internal val LocalPictureSource = compositionLocalOf<PictureSource?> { null }

/** Pictures are read and decoded here, two at a time: a fling does not decode all that it passes. */
internal val pictureReads = Dispatchers.IO.limitedParallelism(2)

/** A picture of the chat as it is held: its content, and the pixels that it is decoded to. */
internal data class PictureKey(val id: String, val width: Int, val height: Int)

/**
 * The most that the decoded pictures of the chat hold once no row shows them: a screen of the
 * largest ones several times over, so that a short way back decodes nothing again.
 */
internal const val CHAT_PICTURES_BYTES = 32 * 1024 * 1024

internal val chatPictures = object : LruCache<PictureKey, ImageBitmap>(CHAT_PICTURES_BYTES) {
    override fun sizeOf(key: PictureKey, value: ImageBitmap): Int =
        value.asAndroidBitmap().allocationByteCount
}

/** The pixels that are decoded for a box of [boxWidth] by [boxHeight]: never more than there are. */
internal fun pictureKey(image: ImageRef, boxWidth: Int, boxHeight: Int): PictureKey {
    val width = image.width.toInt().coerceAtLeast(1)
    val height = image.height.toInt().coerceAtLeast(1)
    val scale = minOf(1f, boxWidth.toFloat() / width, boxHeight.toFloat() / height)
    return PictureKey(
        id = image.id,
        width = (width * scale).roundToInt().coerceAtLeast(1),
        height = (height * scale).roundToInt().coerceAtLeast(1),
    )
}

/**
 * Reads and decodes a picture, away from the main thread. Null when it cannot be had.
 * A row that has left the screen stops here, before the pixels are read.
 */
internal suspend fun loadChatPicture(source: PictureSource, key: PictureKey): ImageBitmap? =
    withContext(pictureReads) {
        chatPictures[key] ?: try {
            val bytes = source.picture(key.id).bytes
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, _, _ ->
                ensureActive()
                decoder.setTargetSize(key.width, key.height)
            }.asImageBitmap().also { chatPictures.put(key, it) }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Throwable) {
            null
        }
    }

/** The box of a picture of the chat, from its pixels. */
internal fun fitTranscriptImageSize(
    pixelWidth: Int,
    pixelHeight: Int,
    maxWidth: Dp,
    maxHeight: Dp = 320.dp,
    minWidth: Dp = 120.dp,
): Pair<Dp, Dp> {
    val wPx = pixelWidth.coerceAtLeast(1).toFloat()
    val hPx = pixelHeight.coerceAtLeast(1).toFloat()
    val aspect = wPx / hPx
    var width = wPx.dp.coerceAtLeast(minWidth).coerceAtMost(maxWidth)
    var height = width / aspect
    if (height > maxHeight) {
        height = maxHeight
        width = (height * aspect).coerceAtMost(maxWidth)
    }
    return width to height
}

internal fun heightOfChatPicture(image: ImageRef, maxWidth: Dp): Dp =
    fitTranscriptImageSize(image.width.toInt(), image.height.toInt(), maxWidth).second

/** What he sends showed these before the core had the files: their rows show that until read. */
internal val sentPictures = LruCache<String, ImageBitmap>(8)

/** A file that he sends and the core's copy of it, which has no id before the core has it. */
internal fun sentKey(name: String, sizeBytes: Long?): String = "$sizeBytes:$name"

/**
 * A picture of the chat. Its place has its final size from the first frame, from what the core
 * says of it. [standIn] shows in it until it is read. [unread] takes the place of a picture that
 * cannot be read; it is asked again when the row comes again.
 */
@Composable
internal fun ChatPicture(
    image: ImageRef,
    name: String,
    maxWidth: Dp,
    modifier: Modifier = Modifier,
    standIn: ImageBitmap? = null,
    unread: @Composable () -> Unit = {},
) {
    val (width, height) = remember(image, maxWidth) {
        fitTranscriptImageSize(image.width.toInt(), image.height.toInt(), maxWidth)
    }
    val key = with(LocalDensity.current) { pictureKey(image, width.roundToPx(), height.roundToPx()) }
    PictureIn(
        key = key,
        name = name,
        shape = RoundedCornerShape(OrtziRadii.Bubble),
        modifier = modifier.size(width = width, height = height),
        standIn = standIn,
        unread = unread,
    )
}

/** A picture in a place that has its size already. It fills the place, and what is over is cut off. */
@Composable
internal fun PictureIn(
    key: PictureKey,
    name: String,
    shape: Shape,
    modifier: Modifier = Modifier,
    standIn: ImageBitmap? = null,
    unread: @Composable () -> Unit = {},
) {
    val source = LocalPictureSource.current
    var bitmap by remember(key) { mutableStateOf(chatPictures[key]) }
    var failed by remember(key) { mutableStateOf(false) }
    LaunchedEffect(key, source) {
        if (bitmap != null || source == null) return@LaunchedEffect
        failed = false
        val loaded = loadChatPicture(source, key)
        bitmap = loaded
        failed = loaded == null
    }
    if (failed) {
        unread()
        return
    }
    Box(
        modifier = modifier
            .clip(shape)
            .background(OrtziColors.Sunk)
            .border(1.dp, OrtziColors.Line, shape),
    ) {
        (bitmap ?: standIn)?.let {
            Image(
                bitmap = it,
                contentDescription = name,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}
