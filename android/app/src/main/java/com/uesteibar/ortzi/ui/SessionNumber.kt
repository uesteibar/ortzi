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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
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
            counts.unread > 0u -> Unread(counts.unread)
            counts.working > 0u -> Working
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

@Composable
internal fun SessionNumberPill(number: SessionNumber, modifier: Modifier = Modifier) {
    val needsYou = number is SessionNumber.NeedsYou
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .background(if (needsYou) OrtziColors.Bg else OrtziColors.Sunk2, CircleShape)
            .then(if (needsYou) Modifier.border(1.5.dp, OrtziColors.Att, CircleShape) else Modifier)
            .defaultMinSize(minWidth = 20.dp, minHeight = 20.dp)
            .padding(horizontal = 4.dp),
    ) {
        when (number) {
            is SessionNumber.NeedsYou -> Count(number.count, OrtziColors.Att)
            is SessionNumber.Unread -> Count(number.count, OrtziColors.Ink2)
            SessionNumber.Working -> Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                repeat(3) {
                    Box(Modifier.size(3.dp).background(OrtziColors.Ink3, CircleShape))
                }
            }
        }
    }
}

@Composable
private fun Count(count: UInt, color: Color) {
    Text(
        text = count.toString(),
        fontSize = 12.sp,
        lineHeight = 14.sp,
        fontWeight = OrtziWeights.SemiBold,
        color = color,
        maxLines = 1,
    )
}
