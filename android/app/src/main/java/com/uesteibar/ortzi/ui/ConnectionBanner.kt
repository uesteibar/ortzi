package com.uesteibar.ortzi.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Retry

private val STRIP = 48.dp

@Composable
fun ConnectionBanner(
    connection: Connection?,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    // The strip that leaves keeps what it said while it closes.
    val shown = remember { StripShown() }
    if (connection != null && connection.isAway) shown.connection = connection
    AnimatedVisibility(
        visible = connection.isAway,
        enter = fadeIn(tween(180, easing = OrtziMotion.Out)) +
            expandVertically(tween(180, easing = OrtziMotion.Out)),
        exit = fadeOut(tween(180, easing = OrtziMotion.Out)) +
            shrinkVertically(tween(180, easing = OrtziMotion.Out)),
        modifier = modifier,
    ) {
        val connection = shown.connection
        if (connection != null) {
            // After a press of "Retry" the strip stays, and says so until the core says how it went.
            val isTrying = connection.retry == Retry.TRYING
            val isConnecting = isTrying || connection.state == ConnectionState.CONNECTING
            val label = if (isConnecting) "Connecting…" else "Offline"
            val detail = if (isTrying) "" else connection.message?.trim().orEmpty()

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(OrtziColors.Sunk)
                    .testTag("connection_bar"),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        // One height in every state, with the button or without it.
                        .heightIn(min = STRIP)
                        .padding(start = 20.dp, end = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (isConnecting) {
                        WorkingSpinner(
                            size = 11.dp,
                            trackColor = OrtziColors.SpinnerTrack,
                            indicatorColor = OrtziColors.Ink2,
                        )
                    } else {
                        Canvas(modifier = Modifier.size(6.dp)) {
                            drawCircle(color = OrtziColors.Ink3)
                        }
                    }
                    Text(
                        text = label,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        fontWeight = OrtziWeights.MediumStrong,
                        color = OrtziColors.Ink2,
                        maxLines = 1,
                    )
                    if (detail.isNotEmpty()) {
                        Text(
                            text = "·  $detail",
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink3,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                    } else {
                        Spacer(modifier = Modifier.weight(1f))
                    }
                    if (connection.retry == Retry.OFFERED) {
                        RetryButton(onRetry)
                    }
                }
                HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
            }
        }
    }
}

/** Not state: a change of `connection` draws the strip again anyway. */
private class StripShown {
    var connection: Connection? = null
}

@Composable
private fun RetryButton(onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val pressed = source.isHeld()
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .height(STRIP)
            .widthIn(min = 56.dp)
            .clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick)
            .testTag("connection_retry"),
    ) {
        Text(
            text = "Retry",
            fontSize = 13.5.sp,
            lineHeight = 18.sp,
            fontWeight = OrtziWeights.SemiBold,
            color = OrtziColors.Ink,
            maxLines = 1,
            modifier = Modifier
                .shrinksUnderAFinger(source)
                .background(if (pressed) OrtziColors.Sel else Color.Transparent, CircleShape)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        )
    }
}

