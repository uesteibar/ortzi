package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.SessionCounts

/** What a closed bot says of its sessions: the strongest thing only. */
internal sealed interface SessionNumber {
    data class NeedsYou(val count: UInt) : SessionNumber
    data class Unread(val count: UInt) : SessionNumber
    data object Working : SessionNumber

    companion object {
        /** Null when the sessions are quiet. */
        fun of(counts: SessionCounts): SessionNumber? = when {
            counts.needsYou > 0u -> NeedsYou(counts.needsYou)
            counts.working > 0u -> Working
            counts.unread > 0u -> Unread(counts.unread)
            else -> null
        }

        /** Read aloud: all of it, not only the strongest. */
        fun spoken(botName: String, counts: SessionCounts): String = buildList {
            add("Sessions of $botName")
            if (counts.needsYou > 0u) add("${counts.needsYou} ${if (counts.needsYou == 1u) "needs" else "need"} you")
            if (counts.working > 0u) add("${counts.working} working")
            if (counts.unread > 0u) add("${counts.unread} unread")
        }.joinToString(", ")
    }
}

/** A number stands in a pill. Work has three bare dots that breathe, as in the sign of the work. */
@Composable
internal fun SessionMark(number: SessionNumber, modifier: Modifier = Modifier) {
    when (number) {
        is SessionNumber.NeedsYou -> Pill(
            number.count,
            OrtziColors.Att,
            modifier.background(OrtziColors.Bg, CircleShape).border(1.5.dp, OrtziColors.Att, CircleShape),
        )
        is SessionNumber.Unread -> Pill(number.count, OrtziColors.Ink2, modifier.background(OrtziColors.Sunk2, CircleShape))
        SessionNumber.Working -> WorkingDots(modifier)
    }
}

@Composable
private fun Pill(count: UInt, color: Color, modifier: Modifier) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .defaultMinSize(minWidth = 20.dp, minHeight = 20.dp)
            .padding(horizontal = 4.dp),
    ) {
        Text(
            text = count.toString(),
            fontSize = 12.sp,
            lineHeight = 14.sp,
            fontWeight = OrtziWeights.SemiBold,
            color = color,
            maxLines = 1,
        )
    }
}

@Composable
private fun WorkingDots(modifier: Modifier) {
    var round by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) { breathe { round = it } }
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(2.5.dp)) {
        repeat(3) { dot ->
            Box(
                Modifier
                    .size(3.5.dp)
                    .graphicsLayer { alpha = SignBreath.alpha(round, dot) }
                    .background(OrtziColors.Ink4, CircleShape),
            )
        }
    }
}
