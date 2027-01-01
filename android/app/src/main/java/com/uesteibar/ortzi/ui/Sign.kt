package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.constrainWidth
import androidx.compose.ui.unit.dp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import uniffi.ortzi_core.Mark

/** The space between the capsule and the picture that it stands in. */
private const val GAP = 2f

/** What the dots and the "!" are drawn for: a capsule of this height. */
private const val INNER_HEIGHT = 16f

private const val DOT_RADIUS = 1.6f
private const val DOT_SPREAD = 6f
private const val DOT_CLOSED = 0.3f
private const val STEM_HIDDEN_Y = 3f
private const val STEM_TOP = 1.35f
private const val STEM_TOP_Y = -3.7f
private const val STEM_BOTTOM = 0.85f
private const val STEM_BOTTOM_Y = 0.9f
private const val STEM_CIRCLES = 9

/** The parts inside fade in a third of the time in which they move. */
private const val FADE = 3f

/** The sizes of the sign, in dp. [idleInset]: how far inside its right edge it goes when it closes. */
internal data class SignSpec(
    val height: Float,
    val width: Float,
    val dot: Float,
    val idleInset: Float = 0f,
) {
    fun form(mark: Mark): SignForm = when (mark) {
        Mark.WORKING -> SignForm(
            width = width, height = height, gap = 1f, spread = 1f, side = 1f, leftAlpha = 1f, rightAlpha = 1f,
            middle = 1f, middleAlpha = 1f,
        )
        Mark.NEEDS_YOU -> SignForm(
            width = height, height = height, gap = 1f, middle = 0.92f, middleY = 3.75f, middleAlpha = 1f,
            stem = 1f, stemY = 0f, stemAlpha = 1f,
        )
        Mark.UNREAD -> SignForm(width = dot, height = dot, gap = 1f)
        Mark.NONE -> SignForm(width = 0f, height = 0f, gap = 0f, inset = idleInset)
    }

    companion object {
        /** Where there is no avatar. */
        val Alone = SignSpec(height = 13f, width = 21f, dot = 9f)

        /** Null under 30 dp: such an avatar has no sign. */
        fun onAvatar(avatar: Float): SignSpec? = when {
            avatar >= 46f -> SignSpec(17f, 28f, 13f, idleInset = 3f)
            avatar >= 42f -> SignSpec(16f, 26f, 12f, idleInset = 3f)
            avatar >= 38f -> SignSpec(15f, 24f, 11f, idleInset = 3f)
            avatar >= 34f -> SignSpec(14f, 22f, 10f, idleInset = 3f)
            avatar >= 30f -> SignSpec(13f, 20f, 9f, idleInset = 3f)
            else -> null
        }
    }
}

/**
 * The capsule at one moment: its size, how open its [gap] is, and the parts inside it. The three
 * dots stand at its middle, or [spread] apart; the middle one is also the dot of the "!".
 */
internal data class SignForm(
    val width: Float,
    val height: Float,
    val gap: Float,
    val inset: Float = 0f,
    val spread: Float = 0f,
    val side: Float = DOT_CLOSED,
    val leftAlpha: Float = 0f,
    val rightAlpha: Float = 0f,
    val middle: Float = DOT_CLOSED,
    val middleY: Float = 0f,
    val middleAlpha: Float = 0f,
    val stem: Float = 0f,
    val stemY: Float = STEM_HIDDEN_Y,
    val stemAlpha: Float = 0f,
) {
    /** The way to [to]: [moved] for the shape and [faded] for how clear the parts are. */
    fun toward(to: SignForm, moved: Float, faded: Float) = SignForm(
        width = mix(width, to.width, moved),
        height = mix(height, to.height, moved),
        gap = mix(gap, to.gap, moved),
        inset = mix(inset, to.inset, moved),
        spread = mix(spread, to.spread, moved),
        side = mix(side, to.side, moved),
        leftAlpha = mix(leftAlpha, to.leftAlpha, faded),
        rightAlpha = mix(rightAlpha, to.rightAlpha, faded),
        middle = mix(middle, to.middle, moved),
        middleY = mix(middleY, to.middleY, moved),
        middleAlpha = mix(middleAlpha, to.middleAlpha, faded),
        stem = mix(stem, to.stem, moved),
        stemY = mix(stemY, to.stemY, moved),
        stemAlpha = mix(stemAlpha, to.stemAlpha, faded),
    )

    private fun mix(from: Float, to: Float, part: Float) = from + (to - from) * part
}

/** The breath of the three dots, one after the other, in a round of 1.8 s. */
internal object SignBreath {
    private const val LOW = 0.42f
    private const val LOW_AT = 0.30f
    private const val END_AT = 0.62f
    private const val DELAY = 0.2f / 1.8f
    private val Ease = CubicBezierEasing(0.25f, 0.1f, 0.25f, 1f)

    fun alpha(round: Float, dot: Int): Float {
        val at = (round - dot * DELAY).mod(1f)
        return when {
            at < LOW_AT -> 1f - (1f - LOW) * Ease.transform(at / LOW_AT)
            at < END_AT -> LOW + (1f - LOW) * Ease.transform((at - LOW_AT) / (END_AT - LOW_AT))
            else -> 1f
        }
    }
}

/**
 * Gives [onRound] where the round of the breath is, frame by frame, until it is cancelled. It gives
 * 0 and waits while the animations of the system are off.
 */
internal suspend fun breathe(onRound: (Float) -> Unit) {
    val scale = currentCoroutineContext()[MotionDurationScale]
    while (true) {
        var start = 0L
        while ((scale?.scaleFactor ?: 1f) > 0f) {
            withInfiniteAnimationFrameNanos { now ->
                if (start == 0L) start = now
                val roundNanos = (OrtziMotion.WORK_MS * 1_000_000f * (scale?.scaleFactor ?: 1f)).toLong()
                if (roundNanos > 0L) onRound(((now - start) % roundNanos).toFloat() / roundNanos)
            }
        }
        // The animations of the system are off: the dots stand still until they are on again.
        onRound(0f)
        snapshotFlow { scale?.scaleFactor ?: 1f }.first { it > 0f }
    }
}

/** Moves the capsule from state to state. What it holds is read only while drawing or placing. */
internal class SignMotion(private val spec: SignSpec, initial: Mark) {
    var form: SignForm by mutableStateOf(spec.form(initial))
        private set

    /** The state that gives the colours: a sign that closes keeps those it had. */
    var tone: Mark by mutableStateOf(initial)
        private set

    /** Where the round of the breath is, from 0 to 1. At 0 all three dots are fully visible. */
    var round: Float by mutableFloatStateOf(0f)
        private set

    val isCut: Boolean by derivedStateOf { form.gap > 0f }

    val unit: Float = spec.height / INNER_HEIGHT

    /** Goes to the form of [mark] from where the capsule is now, also in the middle of a change. */
    suspend fun show(mark: Mark) = coroutineScope {
        val from = form.copy(
            leftAlpha = form.leftAlpha * SignBreath.alpha(round, 0),
            middleAlpha = form.middleAlpha * SignBreath.alpha(round, 1),
            rightAlpha = form.rightAlpha * SignBreath.alpha(round, 2),
        )
        val to = spec.form(mark)
        form = from
        round = 0f
        if (mark != Mark.NONE) tone = mark
        if (mark == Mark.WORKING) launch { breathe { round = it } }
        if (from != to) {
            if (motionScale() > 0f) {
                animate(0f, 1f, animationSpec = tween(OrtziMotion.SIGN_MS, easing = LinearEasing)) { time, _ ->
                    form = from.toward(to, OrtziMotion.Soft.transform(time), (time * FADE).coerceAtMost(1f))
                }
            }
            form = to
        }
    }

    private suspend fun motionScale(): Float =
        currentCoroutineContext()[MotionDurationScale]?.scaleFactor ?: 1f
}

/** A sign that is composed shows its state at once: only a change of [mark] moves. */
@Composable
internal fun rememberSignMotion(spec: SignSpec, mark: Mark): SignMotion {
    val motion = remember(spec) { SignMotion(spec, mark) }
    LaunchedEffect(motion, mark) { motion.show(mark) }
    return motion
}

private fun signLabel(mark: Mark): String? = when (mark) {
    Mark.NEEDS_YOU -> "Needs you"
    Mark.WORKING -> "Working"
    Mark.UNREAD -> "Unread"
    Mark.NONE -> null
}

internal fun Modifier.signSemantics(mark: Mark): Modifier {
    val label = signLabel(mark) ?: return this
    return semantics {
        role = Role.Image
        contentDescription = label
    }
}

/**
 * The sign where there is no avatar. It keeps its right edge and takes the width of its form, with
 * [startGap] before it; an idle one takes none.
 */
@Composable
internal fun SignMark(
    mark: Mark,
    modifier: Modifier = Modifier,
    startGap: Dp = 0.dp,
) {
    val spec = SignSpec.Alone
    val motion = rememberSignMotion(spec, mark)
    Spacer(
        modifier = modifier
            .signSemantics(mark)
            .layout { measurable, constraints ->
                val form = motion.form
                val width = constraints.constrainWidth((form.width.dp + startGap * form.gap).roundToPx())
                val placeable = measurable.measure(
                    constraints.copy(
                        minWidth = width,
                        maxWidth = width,
                        minHeight = spec.height.dp.roundToPx(),
                        maxHeight = spec.height.dp.roundToPx(),
                    ),
                )
                layout(placeable.width, placeable.height) { placeable.place(0, 0) }
            }
            .graphicsLayer()
            .drawBehind { drawSign(motion, size.width / density, size.height / density / 2f) },
    )
}

/** Clears the capsule and its gap from the picture. It needs a layer of its own. In dp. */
internal fun DrawScope.drawSignHole(form: SignForm, right: Float, centerY: Float) {
    if (form.gap > 0f) {
        inDp { drawCapsule(form, right, centerY, Color.Black, GAP * form.gap, BlendMode.Clear) }
    }
}

/** The capsule and what is in it, with its right edge at [right]. In dp. */
internal fun DrawScope.drawSign(motion: SignMotion, right: Float, centerY: Float) {
    val form = motion.form
    if (form.width <= 0f) return
    val (body, inner) = when (motion.tone) {
        Mark.WORKING -> OrtziColors.Work to OrtziColors.WorkInk
        Mark.NEEDS_YOU -> OrtziColors.Att to OrtziColors.Bg
        else -> OrtziColors.Ink to OrtziColors.WorkInk
    }
    inDp {
        drawCapsule(form, right, centerY, body)
        val round = motion.round
        withTransform({
            translate(right - form.inset - form.width / 2f, centerY)
            scale(motion.unit, motion.unit, Offset.Zero)
        }) {
            val apart = DOT_SPREAD * form.spread
            dot(inner, -apart, 0f, form.side, form.leftAlpha * SignBreath.alpha(round, 0))
            dot(inner, 0f, form.middleY, form.middle, form.middleAlpha * SignBreath.alpha(round, 1))
            dot(inner, apart, 0f, form.side, form.rightAlpha * SignBreath.alpha(round, 2))
            if (form.stemAlpha > 0f) {
                withTransform({
                    translate(0f, form.stemY)
                    scale(1f, form.stem, Offset.Zero)
                }) { stem(inner, form.stemAlpha) }
            }
        }
    }
}

private inline fun DrawScope.inDp(crossinline block: DrawScope.() -> Unit) =
    scale(density, density, Offset.Zero) { block() }

private fun DrawScope.dot(color: Color, x: Float, y: Float, scale: Float, alpha: Float) {
    if (alpha > 0f) drawCircle(color, DOT_RADIUS * scale, Offset(x, y), alpha = alpha)
}

/** The stem of the "!", as a row of circles: a path as small as this gets rough edges on the screen. */
private fun DrawScope.stem(color: Color, alpha: Float) {
    for (i in 0 until STEM_CIRCLES) {
        val at = i / (STEM_CIRCLES - 1f)
        val y = STEM_TOP_Y + (STEM_BOTTOM_Y - STEM_TOP_Y) * at
        drawCircle(color, STEM_TOP + (STEM_BOTTOM - STEM_TOP) * at, Offset(0f, y), alpha = alpha)
    }
}

private fun DrawScope.drawCapsule(
    form: SignForm,
    right: Float,
    centerY: Float,
    color: Color,
    grow: Float = 0f,
    blendMode: BlendMode = BlendMode.SrcOver,
) {
    drawRoundRect(
        color = color,
        topLeft = Offset(right - form.inset - form.width - grow, centerY - form.height / 2f - grow),
        size = Size(form.width + 2f * grow, form.height + 2f * grow),
        cornerRadius = CornerRadius(form.height / 2f + grow),
        blendMode = blendMode,
    )
}
