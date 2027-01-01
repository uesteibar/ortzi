package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SwipeMathTest {

    @Test
    fun edgeGuardIgnoresLeftAndRight24DpZones() {
        val width = 390f
        val edge = 24f
        assertTrue(SwipeMath.isInEdgeGuard(0f, width, edge))
        assertTrue(SwipeMath.isInEdgeGuard(23.9f, width, edge))
        assertFalse(SwipeMath.isInEdgeGuard(24f, width, edge))
        assertFalse(SwipeMath.isInEdgeGuard(366f, width, edge))
        assertTrue(SwipeMath.isInEdgeGuard(366.1f, width, edge))
    }

    @Test
    fun dragSlopRequires10DpClearlyHorizontalAndYieldsToVertical() {
        val slop = 10f
        assertFalse(SwipeMath.shouldStartHorizontalSwipe(9f, 0f, slop))
        assertFalse(SwipeMath.shouldStartHorizontalSwipe(12f, 9f, slop))
        assertTrue(SwipeMath.shouldStartHorizontalSwipe(12f, 7f, slop))
        assertTrue(SwipeMath.shouldStartHorizontalSwipe(-15f, 5f, slop))

        assertTrue(SwipeMath.shouldYieldToVerticalScroll(4f, 10f, slop))
        assertFalse(SwipeMath.shouldYieldToVerticalScroll(12f, 10f, slop))
    }

    @Test
    fun refusedSwipeCapsAt56DpAndNeverArms() {
        val width = 390f
        val offsetSmall = SwipeMath.computeOffsetX(-50f, width, canSwipeLeft = false, maxRefusedPx = 56f, dampingPx = 90f)
        val offsetHuge = SwipeMath.computeOffsetX(-600f, width, canSwipeLeft = false, maxRefusedPx = 56f, dampingPx = 90f)
        assertTrue("Expected rubber-band offset in (-56, 0), got $offsetSmall", offsetSmall < 0f && offsetSmall > -56f)
        assertTrue("Expected huge refused drag capped at 56, got $offsetHuge", offsetHuge >= -56f && offsetHuge < -55f)
        assertFalse(SwipeMath.isArmed(-200f, width, canSwipeLeft = false))
    }

    @Test
    fun thePointIsPassedAgainOnlyAfterAClearWayBack() {
        val width = 400f
        val back = 12f
        fun passed(before: Boolean, dx: Float) = SwipeMath.isPastArchivePoint(before, dx, width, back)

        assertFalse(passed(false, -159f))
        assertTrue(passed(false, -160f))
        // Trembling on the point stays past it.
        assertTrue(passed(true, -155f))
        assertTrue(passed(true, -148f))
        assertFalse(passed(true, -147f))
        // A swipe to the right archives nothing.
        assertFalse(passed(false, 300f))
        assertFalse(passed(true, 300f))
    }

    @Test
    fun idleSwipeArmsAt40PercentAndFastFlickCommits() {
        val width = 400f
        assertFalse(SwipeMath.isArmed(-159f, width, canSwipeLeft = true))
        assertTrue(SwipeMath.isArmed(-160f, width, canSwipeLeft = true))
        assertFalse(SwipeMath.isArmed(159f, width, canSwipeLeft = false))
        assertTrue(SwipeMath.isArmed(160f, width, canSwipeLeft = false))

        assertEquals(-120f, SwipeMath.computeOffsetX(-120f, width, canSwipeLeft = true, maxRefusedPx = 56f, dampingPx = 90f), 0.01f)
        assertTrue(SwipeMath.isFlick(-60f, durationMs = 80L, minDistancePx = 36f, minVelocityPxPerMs = 0.55f))
        assertFalse(SwipeMath.isFlick(-30f, durationMs = 30L, minDistancePx = 36f, minVelocityPxPerMs = 0.55f))
        assertFalse(SwipeMath.isFlick(-60f, durationMs = 200L, minDistancePx = 36f, minVelocityPxPerMs = 0.55f))
    }
}
