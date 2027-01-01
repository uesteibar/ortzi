package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.ItemBody

/**
 * The line of a turn that failed, where its reply would be, which opens to what the provider said.
 * docs/design.md, "A turn that failed".
 */
@Composable
internal fun FailedItem(
    itemId: String,
    body: ItemBody.Failed,
    open: Boolean,
    onToggle: (String) -> Unit,
    onResize: (Boolean) -> Unit,
) {
    // Before the layout of the same frame: away from the end, what he reads stays.
    DisposableEffect(open) {
        onResize(true)
        onDispose {}
    }
    val day = rememberDayClock()
    val resets = remember(body.resetsMs, day) {
        body.resetsMs?.let { " · resets ${Formatting.formatReset(it, System.currentTimeMillis(), day.zone)}" }
    }
    val turn by animateFloatAsState(
        targetValue = if (open) 90f else 0f,
        animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
        label = "failed_chevron_$itemId",
    )
    Column(
        modifier = Modifier
            .inColumn(TRANSCRIPT_MARGIN)
            .padding(start = TRANSCRIPT_MARGIN, end = TRANSCRIPT_MARGIN, top = 6.dp)
            .testTag("failed_$itemId"),
    ) {
        Row(
            modifier = Modifier
                .heightIn(min = 48.dp)
                .clip(RoundedCornerShape(12.dp))
                .clickable(role = Role.Button, onClick = { onToggle(itemId) })
                .padding(horizontal = 1.dp)
                .semantics { stateDescription = if (open) "Expanded" else "Collapsed" }
                .testTag("failed_toggle_$itemId"),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            OrtziIcon(resId = R.drawable.ic_x, contentDescription = null, size = 13.dp, tint = OrtziColors.Ink3)
            Text(
                text = buildAnnotatedString {
                    withStyle(SpanStyle(color = OrtziColors.Bad, fontWeight = OrtziWeights.Medium)) {
                        append("Failed")
                    }
                    append(" · ${body.reason}${resets.orEmpty()}")
                },
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.weight(1f, fill = false).testTag("failed_words_$itemId"),
            )
            OrtziIcon(
                resId = R.drawable.ic_chevron_right,
                contentDescription = null,
                size = 14.dp,
                tint = OrtziColors.Ink3,
                modifier = Modifier.rotate(turn),
            )
        }
        // Its room above is a part of what folds.
        Fold(open, onResize = { onResize(false) }, OrtziMotion.FOLD_MS) {
            Box(
                modifier = Modifier
                    .padding(top = 6.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(OrtziColors.Sunk)
                    .padding(horizontal = 13.dp, vertical = 9.dp),
            ) {
                SelectionContainer {
                    Text(
                        text = body.said,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink2,
                        modifier = Modifier.testTag("failed_said_$itemId"),
                    )
                }
            }
        }
    }
}
