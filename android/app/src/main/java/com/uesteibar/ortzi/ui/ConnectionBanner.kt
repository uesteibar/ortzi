package com.uesteibar.ortzi.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState

@Composable
fun ConnectionBanner(
    connection: Connection?,
    modifier: Modifier = Modifier,
) {
    val visible = connection != null && connection.state != ConnectionState.ONLINE
    AnimatedVisibility(
        visible = visible,
        enter = fadeIn(tween(180, easing = FastOutSlowInEasing)) +
            expandVertically(tween(180, easing = FastOutSlowInEasing)),
        exit = fadeOut(tween(180, easing = FastOutSlowInEasing)) +
            shrinkVertically(tween(180, easing = FastOutSlowInEasing)),
        modifier = modifier,
    ) {
        if (connection != null && connection.state != ConnectionState.ONLINE) {
            val isConnecting = connection.state == ConnectionState.CONNECTING
            val label = if (isConnecting) "Connecting…" else "Offline"
            val detail = connection.message?.trim().orEmpty()

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(OrtziColors.Sunk)
                    .testTag("connection_bar"),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 8.dp),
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
                    }
                }
                HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
            }
        }
    }
}
