package com.uesteibar.ortzi.ui

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.util.LruCache
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ImageShader
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.core.graphics.scale
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FacePath
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.Mark
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.withContext
import java.nio.ByteBuffer
import kotlin.math.roundToInt

private const val VIEWBOX = 40f
private const val PATHS_VIEWBOX = 100f

/** The part of a picture that can be seen, in parts of 1. */
internal data class VisibleBox(val left: Float, val top: Float, val right: Float, val bottom: Float)

/** Trims the empty margin of a picture, so that all avatars have one visual size. */
internal object FaceTrim {
    /** The longer side of the visible part, in parts of the avatar. */
    const val FIT = 0.95f

    /** The corners of a picture without transparency, in parts of its size. */
    const val CORNER = 0.275f

    /** Over 16 % of 255. */
    private const val VISIBLE_ALPHA = 41

    /** Null when nothing can be seen. */
    fun visibleBox(argb: IntArray, width: Int, height: Int): VisibleBox? {
        var left = width
        var top = height
        var right = -1
        var bottom = -1
        for (y in 0 until height) {
            for (x in 0 until width) {
                if (argb[y * width + x] ushr 24 < VISIBLE_ALPHA) continue
                if (x < left) left = x
                if (x > right) right = x
                if (y < top) top = y
                bottom = y
            }
        }
        if (right < 0) return null
        return VisibleBox(
            left = left.toFloat() / width,
            top = top.toFloat() / height,
            right = (right + 1).toFloat() / width,
            bottom = (bottom + 1).toFloat() / height,
        )
    }

    fun isOpaque(argb: IntArray): Boolean = argb.all { it ushr 24 == 0xFF }
}

internal object FacePathGeometry {
    fun parseHexColorArgb(hex: String): Long {
        val clean = hex.removePrefix("#")
        val value = clean.toLongOrNull(16) ?: 0x9B9BA1L
        return if (clean.length == 8) value else (0xFF000000L or value)
    }
}

/** The longer side of an uploaded picture that is kept: that of the largest avatar on a dense screen. */
private const val PICTURE_PX = 192

/** Reading in steps skips pixels, so it stops this many times over [PICTURE_PX]. */
private const val READ_OVER = 4

/** In memory that can be read back: the picture is measured. */
private fun decodeFaceBitmap(bytes: ByteArray): Bitmap? = try {
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, info, _ ->
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        val longer = maxOf(info.size.width, info.size.height)
        var sample = 1
        while (longer / (sample * 2) >= PICTURE_PX * READ_OVER) sample *= 2
        decoder.setTargetSampleSize(sample)
    }.let(::shrink)
} catch (_: Throwable) {
    null
}

/** By halves, as one large step leaves rough edges in the picture. */
private fun shrink(picture: Bitmap): Bitmap {
    var small = picture
    while (true) {
        val longer = maxOf(small.width, small.height)
        if (longer <= PICTURE_PX) return small
        val part = maxOf(0.5f, PICTURE_PX.toFloat() / longer)
        small = small.scale(
            width = (small.width * part).roundToInt().coerceAtLeast(1),
            height = (small.height * part).roundToInt().coerceAtLeast(1),
        )
    }
}

private fun withRoundCorners(picture: Bitmap): Bitmap {
    val size = Size(picture.width.toFloat(), picture.height.toFloat())
    val round = ImageBitmap(picture.width, picture.height)
    CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, Canvas(round), size) {
        drawRoundRect(
            brush = ShaderBrush(ImageShader(picture.asImageBitmap())),
            cornerRadius = CornerRadius(size.minDimension * FaceTrim.CORNER),
        )
    }
    return round.asAndroidBitmap()
}

private data class ParsedFacePath(
    val path: Path,
    val color: Color,
)

private fun parseFacePaths(paths: List<FacePath>): List<ParsedFacePath> =
    paths.mapNotNull { entry ->
        val d = entry.d.trim()
        if (d.isEmpty()) return@mapNotNull null
        val parsed = try {
            PathParser().parsePathString(d).toPath()
        } catch (_: Throwable) {
            return@mapNotNull null
        }
        ParsedFacePath(
            path = parsed,
            color = Color(FacePathGeometry.parseHexColorArgb(entry.fill)),
        )
    }

private val triangleSvgPath = PathParser()
    .parsePathString("M20 7 L34.5 32 L5.5 32 Z")
    .toPath()

private val hexagonSvgPath = PathParser()
    .parsePathString("M20 5 L33 12.5 L33 27.5 L20 35 L7 27.5 L7 12.5 Z")
    .toPath()

private val cloudSvgPath = PathParser()
    .parsePathString("M11 32 a7.5 7.5 0 0 1 -1 -14.9 A9.5 9.5 0 0 1 29 12.5 A7 7 0 0 1 30 32 Z")
    .toPath()

private val dropSvgPath = PathParser()
    .parsePathString("M20 3 C20 3 6 20 6 27 a14 13.5 0 0 0 28 0 C34 20 20 3 20 3 Z")
    .toPath()

private fun parseHexColor(hex: String): Color =
    Color(FacePathGeometry.parseHexColorArgb(hex))

private fun isDarkFace(hex: String): Boolean {
    val clean = hex.removePrefix("#")
    val n = clean.toIntOrNull(16) ?: return false
    val r = (n shr 16) and 0xFF
    val g = (n shr 8) and 0xFF
    val b = n and 0xFF
    return 0.2126 * r + 0.7152 * g + 0.0722 * b < 70.0
}

private fun eyeYFor(shape: FaceShape): Float = when (shape) {
    FaceShape.CIRCLE -> 17.2f
    FaceShape.SQUIRCLE -> 17.2f
    FaceShape.PILL -> 18.4f
    FaceShape.TRIANGLE -> 24.4f
    FaceShape.HEXAGON -> 17.6f
    FaceShape.CLOUD -> 22.0f
    FaceShape.DROP -> 24.6f
}

/**
 * The avatar of a bot: a sealed picture. What is in it is of no interest to who draws it.
 * [box] is its visible part. [paint] draws all of it, in the units of [width] and [height].
 */
internal class FacePicture(
    val tag: String?,
    private val width: Float,
    private val height: Float,
    private val box: VisibleBox,
    private val paint: DrawScope.() -> Unit,
) {
    /** Fits the visible part into the avatar and centres it. */
    fun drawIn(scope: DrawScope) = with(scope) {
        val boxWidth = (box.right - box.left) * width
        val boxHeight = (box.bottom - box.top) * height
        val factor = size.minDimension * FaceTrim.FIT / maxOf(boxWidth, boxHeight)
        val centerX = (box.left + box.right) / 2f * width
        val centerY = (box.top + box.bottom) / 2f * height
        withTransform({
            translate(size.width / 2f - centerX * factor, size.height / 2f - centerY * factor)
            scale(factor, factor, Offset.Zero)
        }) { paint() }
    }
}

/** The side of the raster on which a drawn picture is measured. */
private const val MEASURE_PX = 128

private fun drawnPicture(tag: String?, viewbox: Float, paint: DrawScope.() -> Unit): FacePicture? {
    val raster = ImageBitmap(MEASURE_PX, MEASURE_PX)
    val side = MEASURE_PX.toFloat()
    CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, Canvas(raster), Size(side, side)) {
        scale(side / viewbox, side / viewbox, Offset.Zero) { paint() }
    }
    val argb = IntArray(MEASURE_PX * MEASURE_PX)
    raster.readPixels(argb)
    val box = FaceTrim.visibleBox(argb, MEASURE_PX, MEASURE_PX) ?: return null
    return FacePicture(tag, viewbox, viewbox, box, paint)
}

/** What was read of an uploaded picture. [picture] is null when it cannot be read or shows nothing. */
private class Uploaded(val picture: FacePicture?, val bytes: Int)

private val nothingToShow = Uploaded(null, 1)

private fun uploadedPicture(content: ByteArray): Uploaded {
    val bitmap = decodeFaceBitmap(content) ?: return nothingToShow
    val argb = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(argb, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    val box = FaceTrim.visibleBox(argb, bitmap.width, bitmap.height) ?: return nothingToShow
    val shown = if (FaceTrim.isOpaque(argb)) withRoundCorners(bitmap) else bitmap
    shown.setHasMipMap(true)
    val image = shown.asImageBitmap()
    val picture = FacePicture("face_image", bitmap.width.toFloat(), bitmap.height.toFloat(), box) { drawImage(image) }
    return Uploaded(picture, shown.allocationByteCount)
}

private fun pathsPicture(paths: List<FacePath>): FacePicture? {
    val parsed = parseFacePaths(paths)
    return drawnPicture("face_paths", PATHS_VIEWBOX) {
        for (entry in parsed) drawPath(path = entry.path, color = entry.color)
    }
}

/**
 * The most that the uploaded avatars hold once nothing shows them. One is shrunk to
 * [PICTURE_PX], under 150 KB, so this holds more than fifty bots.
 */
private const val UPLOADED_BYTES = 8 * 1024 * 1024

/** Each picture is read and measured once: not again for a scroll, nor for a new roster. */
private val uploaded = object : LruCache<String, Uploaded>(UPLOADED_BYTES) {
    override fun sizeOf(key: String, value: Uploaded): Int = value.bytes
}

private val drawn = LruCache<Face, FacePicture>(64)

/** Reads and measures an uploaded picture, away from the main thread. Null: it is asked again. */
private suspend fun loadUploaded(source: PictureSource, id: String): Uploaded? = withContext(pictureReads) {
    uploaded[id] ?: try {
        uploadedPicture(source.picture(id).bytes).also { uploaded.put(id, it) }
    } catch (e: CancellationException) {
        throw e
    } catch (_: Throwable) {
        null
    }
}

/** The face without its uploaded picture: its paths, or else its shape and colour. */
private fun drawnFace(face: Face): FacePicture = drawn[face] ?: run {
    val picture = face.paths.takeIf { it.isNotEmpty() }?.let(::pathsPicture)
        ?: checkNotNull(drawnPicture(null, VIEWBOX) { drawFlatFace(face) })
    drawn.put(face, picture)
    picture
}

/**
 * The uploaded picture of [face] when it has been read, and the drawn face until then. A picture
 * that was shown stays until the one that takes its place is read. When that cannot be read, the
 * drawn face takes the place: what stood there before can be another bot's.
 */
@Composable
private fun facePicture(face: Face): FacePicture {
    val id = face.image
    val source = LocalPictureSource.current
    val known = id?.let { uploaded[it] }
    var last by remember(face.color, face.shape, face.paths) { mutableStateOf(known) }
    LaunchedEffect(id, source) {
        if (id == null || source == null) return@LaunchedEffect
        last = loadUploaded(source, id)
    }
    val read = if (id == null) null else (known ?: last)
    return read?.picture ?: remember(face) { drawnFace(face) }
}

/**
 * The avatar of a bot. With a [mark] it carries the sign in a hole at its lower right corner;
 * a header gives none, and an avatar under 30 dp never has one. An [edge] is white and stands
 * around the picture, for avatars that lie on one another; it is for an avatar without a sign.
 */
@Composable
fun BotFace(
    face: Face,
    size: Dp,
    modifier: Modifier = Modifier,
    mark: Mark? = null,
    edge: Dp = 0.dp,
) {
    val picture = facePicture(face)
    val tag = if (picture.tag != null) Modifier.testTag(picture.tag) else Modifier
    val spec = if (mark != null) SignSpec.onAvatar(size.value) else null
    if (mark == null || spec == null) {
        Spacer(
            modifier = modifier
                .size(size)
                .then(tag)
                .drawBehind {
                    if (edge > 0.dp) drawEdge(picture, edge.toPx())
                    picture.drawIn(this)
                },
        )
        return
    }

    val motion = rememberSignMotion(spec, mark)
    Box(modifier = modifier.size(size).signSemantics(mark)) {
        // A layer of its own, drawn again only while the capsule changes its form.
        Spacer(
            modifier = Modifier
                .fillMaxSize()
                .then(tag)
                .graphicsLayer {
                    compositingStrategy =
                        if (motion.isCut) CompositingStrategy.Offscreen else CompositingStrategy.Auto
                }
                .drawBehind {
                    picture.drawIn(this)
                    drawSignHole(motion.form, avatarSignRight(), avatarSignCenterY(spec))
                },
        )
        Spacer(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer()
                .drawBehind { drawSign(motion, avatarSignRight(), avatarSignCenterY(spec)) },
        )
    }
}

/**
 * The shape of the picture in white, moved [width] to each of eight sides. The picture itself is
 * drawn after it, so nothing lies on the picture.
 */
private fun DrawScope.drawEdge(picture: FacePicture, width: Float) {
    val white = Paint().apply { colorFilter = ColorFilter.tint(Color.White) }
    val around = Rect(-width, -width, size.width + width, size.height + width)
    for (x in -1..1) {
        for (y in -1..1) {
            if (x == 0 && y == 0) continue
            drawIntoCanvas { canvas ->
                canvas.saveLayer(around, white)
                translate(x * width, y * width) { picture.drawIn(this) }
                canvas.restore()
            }
        }
    }
}

/** The capsule stands 3 dp outside the right edge of the avatar and 2.5 dp under its lower edge. */
private fun DrawScope.avatarSignRight(): Float = size.width / density + 3f

private fun DrawScope.avatarSignCenterY(spec: SignSpec): Float =
    size.height / density + 2.5f - spec.height / 2f

/** The look that Hermes gives a bot without a picture, on a square of [VIEWBOX]. */
private fun DrawScope.drawFlatFace(face: Face) {
    val bodyColor = parseHexColor(face.color)
    val dark = isDarkFace(face.color)
    val eyeColor = if (dark) Color(0xF5ECE4D2) else Color(0xD9000000)
    val hlColor = if (dark) Color(0x8C000000) else Color(0xE0FFFFFF)
    val eyeY = eyeYFor(face.shape)

    when (face.shape) {
        FaceShape.CIRCLE -> drawCircle(bodyColor, radius = 17.5f, center = Offset(20f, 20f))
        FaceShape.SQUIRCLE -> drawRoundRect(bodyColor, Offset(3f, 3f), Size(34f, 34f), CornerRadius(11f))
        FaceShape.PILL -> drawRoundRect(bodyColor, Offset(2f, 7f), Size(36f, 26f), CornerRadius(13f))
        FaceShape.TRIANGLE -> drawRoundedPath(triangleSvgPath, bodyColor, 5f)
        FaceShape.HEXAGON -> drawRoundedPath(hexagonSvgPath, bodyColor, 4f)
        FaceShape.CLOUD -> drawPath(cloudSvgPath, bodyColor)
        FaceShape.DROP -> drawPath(dropSvgPath, bodyColor)
    }

    val eye = Size(4.4f, 4.7f)
    for (x in floatArrayOf(15.4f, 24.6f)) {
        drawOval(eyeColor, Offset(x - eye.width / 2f, eyeY - eye.height / 2f), eye)
        drawCircle(hlColor, radius = 0.65f, center = Offset(x - 0.6f, eyeY - 0.7f))
    }
}

private fun DrawScope.drawRoundedPath(path: Path, color: Color, stroke: Float) {
    drawPath(path, color)
    drawPath(path, color, style = Stroke(width = stroke, join = StrokeJoin.Round))
}
