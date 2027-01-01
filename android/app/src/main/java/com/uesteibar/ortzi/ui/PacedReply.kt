package com.uesteibar.ortzi.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.unit.Dp
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody

/** The words of a reply, as far as they show. While it comes in, each frame asks for the next one. */
@Composable
internal fun PacedSaid(item: Item, body: ItemBody.Reply, margin: Dp) {
    val acts = LocalMessageActs.current
    val scope = rememberCoroutineScope()
    // An animator duration scale of 0 is reduced motion.
    val still = (scope.coroutineContext[MotionDurationScale]?.scaleFactor ?: 1f) <= 0f
    var frame by remember { mutableLongStateOf(0L) }
    val reveal = remember(frame, item, still) { acts.reveals.at(item, still) }
    if (reveal != null) {
        SideEffect { acts.hold(item.id) }
        LaunchedEffect(Unit) { while (true) withFrameNanos { frame = it } }
    }
    Said(item.id, body.markdown, body.parts, margin, reveal = reveal)
}
