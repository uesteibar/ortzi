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
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.uesteibar.ortzi.theme.OrtziMotion
import kotlinx.coroutines.delay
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

        /** The "Worked" or "Failed" line of a turn that ended opens, and shows a little later. */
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

    fun beginGoing() {
        gone = Animatable(0f)
    }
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
        keep.beginGoing()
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
    private var seen = items

    /**
     * Takes the rows that are new since the last look, at each draw: [moveOf] says how each moves, if
     * at all. The same list is looked at only once.
     */
    fun see(items: List<Item>, moveOf: (Item) -> Move?) {
        if (items === seen) return
        seen = items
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

private class Visits {
    var count = 0
    var shown = false
}

/**
 * [now] while it is there, coming in over [inMs] and going over [outMs]: [look] draws it at how far
 * it has come (eased) and how far it has gone (eased). What goes takes no press.
 */
@Composable
internal fun <T : Any> InAndOut(
    now: T?,
    inMs: Int,
    outMs: Int,
    look: GraphicsLayerScope.(come: Float, gone: Float) -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable (T) -> Unit,
) {
    val visits = remember { Visits() }
    val shown = rememberLeaving(now, Unit, outMs)
    if (shown == null) {
        visits.shown = false
        return
    }
    if (!visits.shown) visits.count++
    visits.shown = true
    val still = motionIsOff()
    key(visits.count) {
        val come = remember { Animatable(if (still) 1f else 0f) }
        LaunchedEffect(Unit) { come.animateTo(1f, tween(inMs, easing = OrtziMotion.Out)) }
        val gone = shown.gone
        Box(
            modifier = modifier
                .then(if (gone == null) Modifier else Modifier.takesNoInput())
                .graphicsLayer { look(come.value, OrtziMotion.Out.transform(gone?.value ?: 0f)) },
        ) { content(shown.value) }
    }
}

/** A list or menu that pops up comes from this size, as on the Mac. */
private const val POP_FROM = 0.97f

/** It goes toward what opened it, to this size. */
private const val GO_TO = 0.98f

/** How long a list that pops up takes to come, as the Mac's slash list. */
internal const val POP_IN_MS = 140

/** A list over the composer, at how far it has come and gone: it grows from and shrinks to its lower left. */
internal fun GraphicsLayerScope.popLook(come: Float, gone: Float) {
    val scale = (POP_FROM + (1f - POP_FROM) * come) * (1f - (1f - GO_TO) * gone)
    scaleX = scale
    scaleY = scale
    alpha = come * (1f - gone)
    transformOrigin = TransformOrigin(0f, 1f)
}

/** How far a snackbar rises as it comes, and sinks as it goes. */
private val SNACK_RISE = 6.dp

/** A snackbar rises as it comes and sinks as it goes. */
internal fun GraphicsLayerScope.snackLook(come: Float, gone: Float) {
    alpha = come * (1f - gone)
    translationY = SNACK_RISE.toPx() * ((1f - come) + gone)
}

private class Last<T>(var value: T?)

/** [content] of [now], folding open when it comes and shut when it goes, in [ms]. */
@Composable
internal fun <T : Any> FoldOf(now: T?, ms: Int = OrtziMotion.CHANGE_MS, content: @Composable (T) -> Unit) {
    val last = remember { Last<T>(now) }
    if (now != null) last.value = now
    Fold(now != null, onResize = {}, ms = ms) { last.value?.let { content(it) } }
}

private class Staying<T>(var items: List<T>) {
    /** Id → where it stood and what it was, while it leaves. */
    val gone = mutableMapOf<Any, Pair<Int, T>>()
    val known = mutableSetOf<Any>()
}

/** A row of [Staying]: whether it is on its way out, and whether it came after the first draw. */
internal class StayingRow<T>(val item: T, val id: Any, val leaving: Boolean, val came: Boolean)

/**
 * [items], and for [ms] after it left each one that left, where it stood. A row that is added after
 * the first draw says so, so that it can open.
 */
@Composable
internal fun <T> rememberStaying(items: List<T>, id: (T) -> Any, ms: Int): List<StayingRow<T>> {
    val still = motionIsOff()
    val staying = remember { Staying(items).also { s -> items.forEach { s.known += id(it) } } }
    var left by remember { mutableIntStateOf(0) }
    val now = items.map(id)
    if (staying.items !== items) {
        val ids = now.toSet()
        if (!still) {
            staying.items.forEachIndexed { at, item ->
                if (id(item) !in ids) staying.gone[id(item)] = at to item
            }
        }
        ids.forEach { staying.gone.remove(it) }
        staying.items = items
    }
    for (key in staying.gone.keys.toList()) {
        key(key) {
            LaunchedEffect(Unit) {
                delay(ms.toLong())
                staying.gone.remove(key)
                left++
            }
        }
    }
    if (left < 0) return emptyList()
    val rows = items.map { StayingRow(it, id(it), leaving = false, came = staying.known.add(id(it))) }
        .toMutableList()
    staying.gone.entries.sortedBy { it.value.first }.forEach { (key, value) ->
        rows.add(value.first.coerceAtMost(rows.size), StayingRow(value.second, key, leaving = true, came = false))
    }
    return rows
}

/** All the bots are in by then; those past the first few come with the last of them. */
private const val ARRIVAL_MS = 600
private const val ARRIVING_ROW_MS = 240
private const val NEXT_ROW_MS = 40
private val ARRIVING_RISE = 6.dp

/** The signs open once the rows are in, as in the demo. */
private const val SIGNS_AFTER_MS = 340

/**
 * The bots of a first connect coming in on Home, one row after the other, and then their signs.
 * docs/design.md, "Home".
 */
@Stable
internal class BotsArrival {
    var clock: Animatable<Float, *>? by mutableStateOf(null)
        private set

    fun begin() {
        clock = Animatable(0f)
    }

    /** Draws the row at [at] in the order of the list, at the clock's [t]. */
    fun GraphicsLayerScope.row(at: Int, t: Float) {
        val from = minOf(at * NEXT_ROW_MS, ARRIVAL_MS - ARRIVING_ROW_MS)
        val part = OrtziMotion.Out.transform(((t * ARRIVAL_MS - from) / ARRIVING_ROW_MS).coerceIn(0f, 1f))
        alpha = part
        translationY = ARRIVING_RISE.toPx() * (1f - part)
    }

    /** Whether the signs of the rows show yet: until then they wait in their corners. */
    val signs: Boolean by derivedStateOf { (clock?.value ?: 1f) * ARRIVAL_MS >= SIGNS_AFTER_MS }
}

/** Home's [BotsArrival]: it begins with a roster that follows a sign-in, once. */
@Composable
internal fun rememberBotsArrival(arrive: Boolean, onTaken: () -> Unit): BotsArrival {
    val arrival = remember { BotsArrival() }
    if (arrive) {
        if (!motionIsOff()) arrival.begin()
        SideEffect { onTaken() }
    }
    val clock = arrival.clock
    LaunchedEffect(clock) { clock?.animateTo(1f, tween(ARRIVAL_MS, easing = LinearEasing)) }
    return arrival
}

/** A row of Home as the bots arrive: [at] is its place in the list. */
internal fun Modifier.arriving(arrival: BotsArrival, at: Int): Modifier {
    val clock = arrival.clock ?: return this
    return graphicsLayer { with(arrival) { row(at, clock.value) } }
}
