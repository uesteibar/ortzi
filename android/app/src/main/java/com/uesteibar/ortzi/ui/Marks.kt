package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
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
import uniffi.ortzi_core.Mark

@Composable
fun StatusMark(
    mark: Mark,
    modifier: Modifier = Modifier,
    dotSize: Dp = 7.dp,
) {
    when (mark) {
        Mark.NEEDS_YOU -> {
            Canvas(
                modifier = modifier
                    .size(dotSize)
                    .semantics {
                        role = Role.Image
                        contentDescription = "Needs you"
                    },
            ) {
                drawCircle(color = OrtziColors.Att)
            }
        }

        Mark.UNREAD -> {
            Canvas(
                modifier = modifier
                    .size(dotSize)
                    .semantics {
                        role = Role.Image
                        contentDescription = "Unread reply"
                    },
            ) {
                drawCircle(color = OrtziColors.Ink)
            }
        }

        Mark.WORKING -> {
            WorkingSpinner(modifier = modifier)
        }

        Mark.NONE -> Unit
    }
}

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
    val transition = rememberInfiniteTransition(label = "working")
    val angle by transition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = turnMs, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "working_angle",
    )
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
