package com.uesteibar.ortzi.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.neverEqualPolicy
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onGloballyPositioned

/** The list of the transcript, where a time asks what he can see. */
internal val LocalTranscriptList = compositionLocalOf<() -> LayoutCoordinates?> { { null } }

/** What floats over the lower end of a transcript now, of every screen: it is not room for a time. */
private val covering = mutableStateMapOf<Any, LayoutCoordinates>()

/** Goes on a control or a notice that floats over the transcript. */
@Composable
internal fun rememberCover(): Modifier {
    val key = remember { Any() }
    DisposableEffect(key) { onDispose { covering.remove(key) } }
    return Modifier.onGloballyPositioned { covering[key] = it }
}

/**
 * The top of a message's time, from the top of the transcript: [usual] while he sees it there, else
 * [gap] inside the nearest edge of what he sees of the message. It never leaves the message. Null
 * when what floats over the transcript, from [coverTop] down, leaves it no room.
 */
internal fun timeTop(
    usual: Float,
    height: Float,
    messageTop: Float,
    messageBottom: Float,
    viewHeight: Float,
    coverTop: Float,
    gap: Float,
): Float? {
    val viewBottom = minOf(viewHeight, coverTop)
    val last = messageBottom - height
    // The gap is from an edge that cuts the message: a message that is all in view has none.
    val lowest = if (messageTop < 0f) gap else messageTop
    val highest = if (messageBottom > viewBottom) viewBottom - gap - height else last
    val top = usual
        .coerceAtMost(highest)
        .coerceAtLeast(minOf(lowest, highest))
        .coerceIn(messageTop, maxOf(messageTop, last))
    return top.takeIf { it + height <= coverTop }
}

/** Where one message's time stands. Both places tell of every move, the same object as before too. */
internal class TimePlace {
    var message by mutableStateOf<LayoutCoordinates?>(null, neverEqualPolicy())
    var usual by mutableStateOf<LayoutCoordinates?>(null, neverEqualPolicy())

    /** How far down the time goes from its usual spot, or null when it has no room. */
    fun shift(list: LayoutCoordinates?, gap: Float): Float? {
        val view = list?.takeIf { it.isAttached } ?: return 0f
        val all = message?.takeIf { it.isAttached } ?: return 0f
        val time = usual?.takeIf { it.isAttached } ?: return 0f
        fun inView(place: LayoutCoordinates) = view.localBoundingBoxOf(place, clipBounds = false)
        val bounds = inView(all)
        val spot = inView(time)
        // Only this screen's covers. A share can start a second instance while the first stays
        // composed, and places of two windows cannot be compared.
        val root = view.findRootCoordinates()
        val cover = covering.values
            .filter { it.isAttached && it.findRootCoordinates() === root }
            .minOfOrNull { inView(it).top }
        val top = timeTop(
            usual = spot.top,
            height = spot.height,
            messageTop = bounds.top,
            messageBottom = bounds.bottom,
            viewHeight = view.size.height.toFloat(),
            coverTop = cover ?: Float.POSITIVE_INFINITY,
            gap = gap,
        )
        return top?.minus(spot.top)
    }
}
