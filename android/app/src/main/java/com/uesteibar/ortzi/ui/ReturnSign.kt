package com.uesteibar.ortzi.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.OrtziColors
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Retry

private const val FADE_MS = 180
private const val TURN_MS = 900

/**
 * No connection, and it has to be said. The first moments after a loss are not that: what he does
 * then waits in the core and goes out when the gateway is back.
 */
val Connection?.isAway: Boolean
    get() = this?.state == ConnectionState.CONNECTING || this?.state == ConnectionState.OFFLINE || this.isTrying

/** He pressed "Retry": the strip stays and says it, so the sign would say it twice. */
private val Connection?.isTrying: Boolean
    get() = this?.retry == Retry.TRYING

/**
 * The small sign of a connection that was lost moments ago. It must not read as a bot at work: it
 * stands beside the app's own name, or it says its [word]. Place it where it moves nothing.
 */
@Composable
fun ReturnSign(
    connection: Connection?,
    modifier: Modifier = Modifier,
    word: Boolean = true,
) {
    AnimatedVisibility(
        visible = connection?.state == ConnectionState.RETURNING && !connection.isTrying,
        enter = fadeIn(tween(FADE_MS, easing = FastOutSlowInEasing)),
        exit = fadeOut(tween(FADE_MS, easing = FastOutSlowInEasing)),
        modifier = modifier,
    ) {
        val fromTheText = Brush.horizontalGradient(
            0f to Color.Transparent,
            0.2f to OrtziColors.Bg,
        )
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            modifier = Modifier
                .then(if (word) Modifier.background(fromTheText).padding(start = 24.dp) else Modifier)
                .semantics { liveRegion = LiveRegionMode.Polite }
                .testTag("return_sign"),
        ) {
            WorkingSpinner(
                trackColor = OrtziColors.Line,
                indicatorColor = OrtziColors.Ink2,
                turnMs = TURN_MS,
                label = if (word) null else "Connecting",
            )
            if (word) {
                Text(
                    text = "Connecting…",
                    fontSize = 13.sp,
                    lineHeight = 17.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                )
            }
        }
    }
}
