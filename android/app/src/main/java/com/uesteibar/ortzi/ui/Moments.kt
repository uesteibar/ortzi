package com.uesteibar.ortzi.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Box
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.uesteibar.ortzi.theme.OrtziMotion
import uniffi.ortzi_core.Item
import kotlin.math.roundToInt

/**
 * One way of coming in or going, on a timeline of [totalMs]: each part has its own time and delay
 * on it, eased out. docs/design.md, the motion of each moment.
 */
internal class Move(
    val totalMs: Int,
    /** The room that the row takes, from none to its own height. Null: it keeps its room. */
    private val room: Part?,
    private val fade: Part?,
    private val rise: Dp = 0.dp,
    private val scaleFrom: Float = 1f,
    private val alphaFrom: Float = 0f,
    val origin: TransformOrigin = TransformOrigin.Center,
) {
    class Part(val ms: Int, val delayMs: Int = 0)

    /** How far in the part is at [t]: on the way out it goes from 1 to 0. */
    private fun Part.at(t: Float, leaving: Boolean): Float =
        OrtziMotion.Out.transform(((t * totalMs - delayMs) / ms).coerceIn(0f, 1f))
            .let { if (leaving) 1f - it else it }

    fun room(t: Float, leaving: Boolean): Float = room?.at(t, leaving) ?: 1f
    private fun look(t: Float, leaving: Boolean): Float = fade?.at(t, leaving) ?: 1f
    fun alpha(t: Float, leaving: Boolean): Float = alphaFrom + (1f - alphaFrom) * look(t, leaving)
    fun rise(t: Float, leaving: Boolean): Dp = rise * (1f - look(t, leaving))
    fun scale(t: Float, leaving: Boolean): Float = scaleFrom + (1f - scaleFrom) * look(t, leaving)

    companion object {
        /** His message from this device comes up out of the composer, and its room opens with it. */
        val Sent = Move(
            OrtziMotion.CHANGE_MS, room = Part(OrtziMotion.CHANGE_MS), fade = Part(OrtziMotion.CHANGE_MS),
            rise = 8.dp, scaleFrom = 0.98f, origin = TransformOrigin(1f, 1f),
        )

        /** The dimmed row of a voice note or of files becomes the message: only its dimness goes. */
        val Settled = Move(OrtziMotion.CHANGE_MS, room = null, fade = Part(OrtziMotion.CHANGE_MS), alphaFrom = PENDING)

        /** The receipt of his answer fades up, a little after the card began to leave. */
        val Receipt = Move(
            OrtziMotion.CHANGE_MS + LATE_MS, room = Part(OrtziMotion.CHANGE_MS),
            fade = Part(OrtziMotion.CHANGE_MS, LATE_MS), rise = 6.dp,
        )

        /** The "Worked" line opens over the reply, and shows a little later. */
        val Worked = Move(
            OrtziMotion.CHANGE_MS + LATE_MS, room = Part(OrtziMotion.CHANGE_MS),
            fade = Part(OrtziMotion.CHANGE_MS, LATE_MS),
        )

        /** The status line of a turn that ended, on its way out: it fades, and its room closes. */
        val StatusOut = Move(
            OrtziMotion.CHANGE_MS, room = Part(OrtziMotion.CHANGE_MS), fade = Part(OrtziMotion.QUICK_MS),
        )

        /** A request comes: its room opens as it rises 10 dp. */
        val CardIn = Move(
            OrtziMotion.FOLD_MS, room = Part(OrtziMotion.FOLD_MS), fade = Part(OrtziMotion.FOLD_MS), rise = 10.dp,
        )

        /** An answered request, on its way out: it sinks 8 dp and its room closes. */
        val CardOut = Move(
            OrtziMotion.CHANGE_MS, room = Part(OrtziMotion.CHANGE_MS), fade = Part(OrtziMotion.CHANGE_MS), rise = 8.dp,
        )

        /** The next request of a series, in the same place: it fades in over the last. */
        val CardNext = Move(OrtziMotion.CHANGE_MS, room = null, fade = Part(OrtziMotion.CHANGE_MS))

        /** What is dimmed while it is on its way. */
        const val PENDING = 0.65f

        /** How much later a second part of a moment begins. */
        const val LATE_MS = 80
    }
}

/**
 * Draws the row at [t] of [move]: 0 is where it begins and 1 where it ends. Its room is cut to what
 * the move gives it, so what is below or above follows without a jump.
 */
internal fun Modifier.moving(move: Move, t: () -> Float, leaving: Boolean = false): Modifier = this
    .drawWithContent {
        if (t() < 1f) clipRect { this@drawWithContent.drawContent() } else drawContent()
    }
    .layout { measurable, constraints ->
        val placeable = measurable.measure(constraints)
        val at = t()
        layout(placeable.width, (placeable.height * move.room(at, leaving)).roundToInt()) {
            placeable.placeWithLayer(0, 0) {
                alpha = move.alpha(at, leaving)
                translationY = move.rise(at, leaving).toPx()
                val scale = move.scale(at, leaving)
                scaleX = scale
                scaleY = scale
                transformOrigin = move.origin
            }
        }
    }

/** A row that comes in with [move] once, as it is first drawn; null keeps it still. */
@Composable
internal fun Modifier.comesIn(move: Move?): Modifier {
    if (move == null) return this
    val still = motionIsOff()
    val t = remember { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(Unit) { t.animateTo(1f, tween(move.totalMs, easing = LinearEasing)) }
    return moving(move, { t.value })
}

/** The system's animations are off: what moves stands where it ends at once, from the first frame. */
@Composable
internal fun motionIsOff(): Boolean =
    (rememberCoroutineScope().coroutineContext[MotionDurationScale]?.scaleFactor ?: 1f) <= 0f

/** What is shown, and how far it is gone while it leaves. */
internal class Shown<T : Any>(val value: T, val gone: Animatable<Float, *>?)

private class Keep<T : Any>(var last: T?) {
    var gone: Animatable<Float, *>? = null
}

/**
 * [now], and once it is null the last value for as long as it takes [ms] to go. A value that comes
 * back stops the going at once.
 */
@Composable
internal fun <T : Any> rememberLeaving(now: T?, key: Any?, ms: Int): Shown<T>? {
    val still = motionIsOff()
    val keep = remember(key) { Keep(now) }
    var left by remember(key) { mutableIntStateOf(0) }
    if (now != null) {
        keep.last = now
        keep.gone = null
    } else if (still) {
        keep.last = null
    } else if (keep.last != null && keep.gone == null) {
        keep.gone = Animatable(0f)
    }
    val gone = keep.gone
    LaunchedEffect(gone) {
        if (gone == null) return@LaunchedEffect
        gone.animateTo(1f, tween(ms, easing = LinearEasing))
        keep.last = null
        keep.gone = null
        left++
    }
    if (left < 0) return null
    return keep.last?.let { Shown(it, gone) }
}

/** Arrivals: which rows of a chat come in moving, once, the first time they are drawn. */
internal class Arrivals(items: List<Item>) {
    private val known = items.mapTo(mutableSetOf()) { it.id }
    private val toPlay = mutableMapOf<String, Move>()

    /** Takes the rows that are new since the last look: [moveOf] says how each moves, if at all. */
    fun see(items: List<Item>, moveOf: (Item) -> Move?) {
        for (item in items) {
            if (!known.add(item.id)) continue
            moveOf(item)?.let { toPlay[item.id] = it }
        }
    }

    /** How the row moves, the first time it is asked. */
    fun take(id: String): Move? = toPlay.remove(id)
}

/** Which request cards come in moving: not the one that waits when the chat opens. */
internal class CardArrivals(first: String?) {
    private val seen = listOfNotNull(first).toMutableSet()
    private var live = first
    private val toPlay = mutableMapOf<String, Move>()

    /** The card that the core shows now, at each draw. */
    fun see(id: String?) {
        if (id != null && seen.add(id)) toPlay[id] = if (live != null) Move.CardNext else Move.CardIn
        live = id
    }

    fun take(id: String): Move? = toPlay.remove(id)
}

/** What leaves takes no press: it has been answered, or is gone. */
internal fun Modifier.takesNoInput(): Modifier = pointerInput(Unit) {
    awaitPointerEventScope {
        while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
    }
}

/** The size an icon that leaves shrinks to, and that one that comes grows from. */
private const val ICON_FROM = 0.7f

/**
 * One place whose icon changes: the old one shrinks and fades as the new one grows, in the same
 * place. [inMs] says how long the new one of a state takes to come. What leaves takes no press.
 */
@Composable
internal fun <T> IconPlace(
    target: T,
    modifier: Modifier = Modifier,
    key: (T) -> Any? = { it },
    inMs: (T) -> Int = { OrtziMotion.QUICK_MS },
    content: @Composable (T) -> Unit,
) {
    AnimatedContent(
        targetState = target,
        modifier = modifier,
        contentKey = key,
        contentAlignment = Alignment.Center,
        transitionSpec = {
            val comes = tween<Float>(inMs(targetState), easing = OrtziMotion.Out)
            val goes = tween<Float>(OrtziMotion.QUICK_MS, easing = OrtziMotion.Out)
            (fadeIn(comes) + scaleIn(comes, ICON_FROM))
                .togetherWith(fadeOut(goes) + scaleOut(goes, ICON_FROM))
                .using(null)
        },
        label = "icon",
    ) { shown ->
        val leaving = transition.targetState != EnterExitState.Visible
        Box(modifier = if (leaving) Modifier.takesNoInput() else Modifier) { content(shown) }
    }
}
