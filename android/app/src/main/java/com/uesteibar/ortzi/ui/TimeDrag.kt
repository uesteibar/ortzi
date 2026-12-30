package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.uesteibar.ortzi.TranscriptTimeDragMath
import kotlin.math.abs
import kotlinx.coroutines.launch

/** The drag to the left that uncovers one message's time. Each message has its own. */
internal class TimeDrag(
    /** Goes on the part of the row that does not move: the finger is read against it. */
    val modifier: Modifier,
    /** How far the message is pulled, at most 0. */
    val offsetPx: () -> Float,
    val maxRevealPx: Float,
    val showsTime: Boolean,
)

@Composable
internal fun rememberTimeDrag(itemId: String): TimeDrag {
    val density = LocalDensity.current
    val maxRevealPx = with(density) { TranscriptTimeDragMath.MAX_REVEAL_DP.dp.toPx() }
    val edgeGuardPx = with(density) { TranscriptTimeDragMath.EDGE_GUARD_DP.dp.toPx() }
    val slopPx = with(density) { TranscriptTimeDragMath.DRAG_SLOP_DP.dp.toPx() }
    val offset = remember(itemId) { Animatable(0f) }
    val showsTime by remember(offset) { derivedStateOf { offset.value < -1f } }
    val scope = rememberCoroutineScope()

    val modifier = Modifier.pointerInput(offset, maxRevealPx) {
        val slop = maxOf(slopPx, viewConfiguration.touchSlop)
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            if (TranscriptTimeDragMath.isInLeftEdgeGuard(down.position.x, edgeGuardPx)) {
                return@awaitEachGesture
            }
            var dragging = false
            try {
                while (true) {
                    // Until the drag starts, look last: a scroll of the list, of a code block or
                    // of a table, and a text selection, have taken the movement by then.
                    val event = awaitPointerEvent(
                        if (dragging) PointerEventPass.Main else PointerEventPass.Final,
                    )
                    val change = event.changes.firstOrNull { it.id == down.id } ?: break
                    if (!change.pressed) {
                        if (dragging) change.consume()
                        break
                    }
                    val dx = change.position.x - down.position.x
                    val dy = change.position.y - down.position.y
                    if (!dragging) {
                        if (change.isConsumed ||
                            TranscriptTimeDragMath.shouldYieldToVerticalScroll(dx, dy, slop) ||
                            (dx > slop && abs(dx) > abs(dy))
                        ) {
                            break
                        }
                        if (!TranscriptTimeDragMath.shouldStartLeftDrag(dx, dy, slop)) continue
                        dragging = true
                    }
                    change.consume()
                    val pulled = TranscriptTimeDragMath.computeTranslationX(dx, maxRevealPx)
                    scope.launch { offset.snapTo(pulled) }
                }
            } finally {
                if (dragging || offset.value != 0f) {
                    scope.launch {
                        offset.animateTo(
                            targetValue = 0f,
                            animationSpec = tween(
                                durationMillis = TranscriptTimeDragMath.RELEASE_ANIM_MS,
                                easing = FastOutSlowInEasing,
                            ),
                        )
                    }
                }
            }
        }
    }
    return TimeDrag(modifier, { offset.value }, maxRevealPx, showsTime)
}
