package com.uesteibar.ortzi.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape

private const val VIEWBOX = 40f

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

private fun parseHexColor(hex: String): Color {
    val clean = hex.removePrefix("#")
    val value = clean.toLongOrNull(16) ?: 0x9B9BA1L
    return if (clean.length == 8) {
        Color(value)
    } else {
        Color(0xFF000000L or value)
    }
}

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
 * Draws a bot's face matching docs/mocks/r3/shared/avatars.js.
 */
@Composable
fun BotFace(
    face: Face,
    size: Dp,
    modifier: Modifier = Modifier,
) {
    val bodyColor = remember(face.color) { parseHexColor(face.color) }
    val dark = remember(face.color) { isDarkFace(face.color) }
    val eyeColor = if (dark) Color(0xF5ECE4D2) else Color(0xD9000000)
    val hlColor = if (dark) Color(0x8C000000) else Color(0xE0FFFFFF)
    val eyeY = eyeYFor(face.shape)

    Canvas(modifier = modifier.size(size)) {
        val scale = this.size.minDimension / VIEWBOX
        fun scaledPath(src: Path): Path = Path().apply {
            addPath(src)
            transform(Matrix().apply { scale(scale, scale) })
        }

        when (face.shape) {
            FaceShape.CIRCLE -> {
                drawCircle(
                    color = bodyColor,
                    radius = 17.5f * scale,
                    center = Offset(20f * scale, 20f * scale),
                )
            }

            FaceShape.SQUIRCLE -> {
                drawRoundRect(
                    color = bodyColor,
                    topLeft = Offset(3f * scale, 3f * scale),
                    size = Size(34f * scale, 34f * scale),
                    cornerRadius = CornerRadius(11f * scale, 11f * scale),
                )
            }

            FaceShape.PILL -> {
                drawRoundRect(
                    color = bodyColor,
                    topLeft = Offset(2f * scale, 7f * scale),
                    size = Size(36f * scale, 26f * scale),
                    cornerRadius = CornerRadius(13f * scale, 13f * scale),
                )
            }

            FaceShape.TRIANGLE -> {
                val path = scaledPath(triangleSvgPath)
                drawPath(path, color = bodyColor, style = Fill)
                drawPath(
                    path,
                    color = bodyColor,
                    style = Stroke(width = 5f * scale, join = StrokeJoin.Round),
                )
            }

            FaceShape.HEXAGON -> {
                val path = scaledPath(hexagonSvgPath)
                drawPath(path, color = bodyColor, style = Fill)
                drawPath(
                    path,
                    color = bodyColor,
                    style = Stroke(width = 4f * scale, join = StrokeJoin.Round),
                )
            }

            FaceShape.CLOUD -> {
                drawPath(scaledPath(cloudSvgPath), color = bodyColor, style = Fill)
            }

            FaceShape.DROP -> {
                drawPath(scaledPath(dropSvgPath), color = bodyColor, style = Fill)
            }
        }

        val rx = 2.2f * scale
        val ry = 2.35f * scale
        drawOval(
            color = eyeColor,
            topLeft = Offset(15.4f * scale - rx, eyeY * scale - ry),
            size = Size(rx * 2f, ry * 2f),
        )
        drawOval(
            color = eyeColor,
            topLeft = Offset(24.6f * scale - rx, eyeY * scale - ry),
            size = Size(rx * 2f, ry * 2f),
        )

        val hlRadius = 0.65f * scale
        drawCircle(
            color = hlColor,
            radius = hlRadius,
            center = Offset(14.8f * scale, (eyeY - 0.7f) * scale),
        )
        drawCircle(
            color = hlColor,
            radius = hlRadius,
            center = Offset(24.0f * scale, (eyeY - 0.7f) * scale),
        )
    }
}
