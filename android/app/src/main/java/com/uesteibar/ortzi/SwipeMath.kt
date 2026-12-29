package com.uesteibar.ortzi

import kotlin.math.abs
import kotlin.math.exp

/**
 * Pure gesture thresholds and offset math for phone row swipes.
 * Values mirror docs/mocks/r3/a/app.js.
 */
object SwipeMath {
    const val EDGE_GUARD_DP = 24f
    const val DRAG_SLOP_DP = 10f
    const val HORIZONTAL_RATIO = 1.5f
    const val ARM_FRACTION = 0.40f
    const val FLICK_MIN_DISTANCE_DP = 36f
    const val FLICK_MIN_VELOCITY_DP_PER_MS = 0.55f
    const val REFUSED_MAX_OFFSET_DP = 56f
    const val REFUSED_DAMPING_DP = 90f
    const val REFUSED_REASON_MIN_DRAG_DP = 24f

    fun isInEdgeGuard(startX: Float, rowWidth: Float, edgePx: Float): Boolean =
        startX < edgePx || startX > rowWidth - edgePx

    fun shouldStartHorizontalSwipe(dx: Float, dy: Float, slopPx: Float): Boolean {
        val ax = abs(dx)
        val ay = abs(dy)
        return ax >= slopPx && ax >= ay * HORIZONTAL_RATIO
    }

    fun shouldYieldToVerticalScroll(dx: Float, dy: Float, slopPx: Float): Boolean {
        val ax = abs(dx)
        val ay = abs(dy)
        return ay >= slopPx && ay >= ax
    }

    fun computeOffsetX(
        dx: Float,
        rowWidth: Float,
        canSwipeLeft: Boolean,
        maxRefusedPx: Float,
        dampingPx: Float,
    ): Float {
        if (dx >= 0f) {
            return dx.coerceAtMost(rowWidth)
        }
        if (canSwipeLeft) {
            return dx.coerceAtLeast(-rowWidth)
        }
        // Rubber-band resistance capped at maxRefusedPx (56 dp).
        return -maxRefusedPx * (1f - exp((dx / dampingPx).toDouble()).toFloat())
    }

    fun isArmed(dx: Float, rowWidth: Float, canSwipeLeft: Boolean): Boolean {
        if (rowWidth <= 0f) return false
        return if (dx < 0f) {
            canSwipeLeft && -dx >= rowWidth * ARM_FRACTION
        } else {
            dx >= rowWidth * ARM_FRACTION
        }
    }

    fun isFlick(
        dx: Float,
        durationMs: Long,
        minDistancePx: Float,
        minVelocityPxPerMs: Float,
    ): Boolean {
        val ax = abs(dx)
        val dt = durationMs.coerceAtLeast(1L).toFloat()
        return ax > minDistancePx && (ax / dt) > minVelocityPxPerMs
    }
}
