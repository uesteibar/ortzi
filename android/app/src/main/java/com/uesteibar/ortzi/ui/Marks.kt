package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.uesteibar.ortzi.theme.OrtziColors
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.first

/**
 * The ring: the connection, a message on its way, or a tool server connecting. Stands still and
 * asks for no frames when animations are off or when not composed. A bot at work is [SignMark].
 */
@Composable
fun WorkingSpinner(
    modifier: Modifier = Modifier,
    size: Dp = 11.dp,
    trackColor: Color = OrtziColors.SpinnerTrack,
    indicatorColor: Color = OrtziColors.Ink,
    turnMs: Int = 1800,
    /** Read aloud. Null where a text beside it says it. */
    label: String? = "Working",
) {
    var angle by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(turnMs) {
        val scale = currentCoroutineContext()[MotionDurationScale]
        while (true) {
            var start = 0L
            while ((scale?.scaleFactor ?: 1f) > 0f) {
                withInfiniteAnimationFrameNanos { now ->
                    if (start == 0L) start = now
                    val roundNanos = (turnMs * 1_000_000f * (scale?.scaleFactor ?: 1f)).toLong()
                    if (roundNanos > 0L) {
                        angle = ((now - start) % roundNanos).toFloat() / roundNanos * 360f
                    }
                }
            }
            angle = 0f
            snapshotFlow { scale?.scaleFactor ?: 1f }.first { it > 0f }
        }
    }
    Canvas(
        modifier = modifier
            .size(size)
            .semantics {
                if (label != null) {
                    role = Role.Image
                    contentDescription = label
                }
            },
    ) {
        val strokeWidth = 1.5.dp.toPx()
        val inset = strokeWidth / 2f
        val diameter = this.size.minDimension - strokeWidth
        drawCircle(
            color = trackColor,
            radius = diameter / 2f,
            style = Stroke(width = strokeWidth),
        )
        drawArc(
            color = indicatorColor,
            startAngle = angle - 90f,
            sweepAngle = 90f,
            useCenter = false,
            topLeft = androidx.compose.ui.geometry.Offset(inset, inset),
            size = androidx.compose.ui.geometry.Size(diameter, diameter),
            style = Stroke(width = strokeWidth, cap = StrokeCap.Butt),
        )
    }
}
