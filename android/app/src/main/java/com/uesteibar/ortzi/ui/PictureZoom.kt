package com.uesteibar.ortzi.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.graphics.Rect
import android.graphics.RectF
import android.media.ExifInterface
import android.os.Build
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.center
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.util.lerp
import com.uesteibar.ortzi.theme.OrtziMotion
import java.io.ByteArrayInputStream
import java.io.IOException
import java.nio.ByteBuffer
import kotlin.math.roundToInt
import kotlin.math.sqrt
import androidx.compose.ui.geometry.Rect as SeenRect

/** How large a picture stands in its room, and where. Whole at first, and never away from its room. */
@Stable
internal class PictureZoom(private val pixels: Size) {
    var room by mutableStateOf(Size.Zero)
        private set

    /** The picture as it stands when it is whole. */
    private var whole by mutableStateOf(Size.Zero)
    private var scale by mutableFloatStateOf(1f)

    /** From the middle of the room to that of the picture. */
    private var offset by mutableStateOf(Offset.Zero)

    val isLarge get() = scale > 1f

    /** Where the picture is, in its room. */
    val place: SeenRect
        get() = SeenRect(room.center + offset - (whole * scale).center, whole * scale)

    /** Up to its own pixels, and a small one up to four times. */
    private val most get() = maxOf(MOST, pixels.width / whole.width.coerceAtLeast(1f))

    /** [own] is the size that the picture takes when there is room for more. */
    fun fit(room: Size, own: Size) {
        if (room == this.room) return
        this.room = room
        whole = own * minOf(1f, room.width / own.width, room.height / own.height)
        scale = 1f
        offset = Offset.Zero
    }

    /** Larger by [factor] about the point [about], that the fingers moved by [pan]. */
    fun change(factor: Float, about: Offset, pan: Offset) {
        val next = (scale * factor).coerceIn(1f, most)
        val from = about - room.center
        put(next, from + pan - (from - offset) * (next / scale))
    }

    private fun put(scale: Float, offset: Offset) {
        val over = whole * scale
        val x = ((over.width - room.width) / 2).coerceAtLeast(0f)
        val y = ((over.height - room.height) / 2).coerceAtLeast(0f)
        this.scale = scale
        this.offset = Offset(offset.x.coerceIn(-x, x), offset.y.coerceIn(-y, y))
    }

    /** Large about a point, or whole again. */
    suspend fun toggle(about: Offset = room.center) {
        val from = scale
        val to = if (isLarge) 1f else minOf(LARGE, most)
        animate(0f, 1f, animationSpec = tween(OrtziMotion.CHANGE_MS, easing = OrtziMotion.Out)) { part, _ ->
            change(lerp(from, to, part) / scale, about, Offset.Zero)
        }
    }

    /** What of the picture is in sight, in its own pixels, and how many of them one drawn pixel has. */
    fun inSight(): Pair<SeenRect, Float> {
        val place = place
        val density = pixels.width / place.width.coerceAtLeast(1f)
        val seen = place.intersect(SeenRect(Offset.Zero, room)).translate(-place.topLeft)
        return SeenRect(seen.topLeft * density, seen.size * density) to density
    }

    private companion object {
        const val MOST = 4f
        const val LARGE = 2.5f
    }
}

/** A part of a picture, sharper than the whole: [of] says which, in the pixels of the picture. */
internal class Piece(val bitmap: ImageBitmap, val of: SeenRect)

/**
 * Reads parts of a picture at the size that they are drawn, so that a very large one never is in
 * memory as a whole.
 */
internal class PieceReader private constructor(
    private val decoder: BitmapRegionDecoder?,
    private val bytes: ByteArray,
) {
    /** From the pixels as they are stored to the picture as it is seen. */
    private val turn = Matrix()
    private val back = Matrix()

    init {
        if (decoder != null) {
            val seen = RectF(0f, 0f, decoder.width.toFloat(), decoder.height.toFloat())
            turnOf(bytes).let(turn::set)
            turn.mapRect(seen)
            turn.postTranslate(-seen.left, -seen.top)
            turn.invert(back)
        }
    }

    /** [density]: how many pixels of the picture one drawn pixel has. */
    fun read(seen: SeenRect, density: Float): Piece? {
        if (decoder == null) return whole()
        val stored = RectF(seen.left, seen.top, seen.right, seen.bottom)
        back.mapRect(stored)
        val part = Rect().also(stored::roundOut)
        if (!part.intersect(0, 0, decoder.width, decoder.height)) return null
        val options = BitmapFactory.Options().apply { inSampleSize = density.toInt().takeHighestOneBit().coerceAtLeast(1) }
        val piece = decoder.decodeRegion(part, options) ?: return null
        val upright = if (turn.isIdentity) {
            piece
        } else {
            Bitmap.createBitmap(piece, 0, 0, piece.width, piece.height, turn, false)
        }
        val of = RectF(part).also(turn::mapRect)
        return Piece(upright.asImageBitmap(), SeenRect(of.left, of.top, of.right, of.bottom))
    }

    /** What the phone cannot read in parts is read as a whole, up to a size. */
    private fun whole(): Piece {
        var of = SeenRect.Zero
        val bitmap = ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, info, _ ->
            val (width, height) = info.size.run { width to height }
            of = SeenRect(0f, 0f, width.toFloat(), height.toFloat())
            val scale = minOf(1.0, sqrt(WHOLE_PIXELS / (width.toDouble() * height)))
            decoder.setTargetSize((width * scale).roundToInt().coerceAtLeast(1), (height * scale).roundToInt().coerceAtLeast(1))
        }
        return Piece(bitmap.asImageBitmap(), of)
    }

    fun close() {
        decoder?.recycle()
    }

    companion object {
        private const val WHOLE_PIXELS = 8_000_000.0

        fun of(bytes: ByteArray): PieceReader {
            val decoder = try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                    BitmapRegionDecoder.newInstance(bytes, 0, bytes.size)
                } else {
                    @Suppress("DEPRECATION")
                    BitmapRegionDecoder.newInstance(bytes, 0, bytes.size, false)
                }
            } catch (_: IOException) {
                null
            }
            return PieceReader(decoder, bytes)
        }

        /** How the camera was held. The reader of parts does not look at it. */
        private fun turnOf(bytes: ByteArray): Matrix {
            val orientation = try {
                ExifInterface(ByteArrayInputStream(bytes))
                    .getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
            } catch (_: IOException) {
                ExifInterface.ORIENTATION_NORMAL
            }
            return Matrix().apply {
                when (orientation) {
                    ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> setScale(-1f, 1f)
                    ExifInterface.ORIENTATION_ROTATE_180 -> setRotate(180f)
                    ExifInterface.ORIENTATION_FLIP_VERTICAL -> setScale(1f, -1f)
                    ExifInterface.ORIENTATION_TRANSPOSE -> {
                        setRotate(90f)
                        postScale(-1f, 1f)
                    }
                    ExifInterface.ORIENTATION_ROTATE_90 -> setRotate(90f)
                    ExifInterface.ORIENTATION_TRANSVERSE -> {
                        setRotate(-90f)
                        postScale(-1f, 1f)
                    }
                    ExifInterface.ORIENTATION_ROTATE_270 -> setRotate(-90f)
                }
            }
        }
    }
}
