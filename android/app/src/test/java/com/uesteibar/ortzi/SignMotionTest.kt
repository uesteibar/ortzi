package com.uesteibar.ortzi

import androidx.compose.runtime.BroadcastFrameClock
import androidx.compose.ui.MotionDurationScale
import com.uesteibar.ortzi.ui.SignMotion
import com.uesteibar.ortzi.ui.SignSpec
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ortzi_core.Mark
import kotlin.math.abs

class SignMotionTest {
    private class Scale(override var scaleFactor: Float) : MotionDurationScale

    private val spec = checkNotNull(SignSpec.onAvatar(44f))
    private val clock = BroadcastFrameClock()
    private var scope = CoroutineScope(Dispatchers.Unconfined + clock + Scale(1f))
    private var nowMs = 1_000L
    private var change: Job? = null

    private fun SignMotion.change(mark: Mark) {
        change?.cancel()
        change = scope.launch { show(mark) }
    }

    private fun frames(ms: Long, each: () -> Unit = {}) {
        val end = nowMs + ms
        while (nowMs < end) {
            nowMs += 16
            clock.sendFrame(nowMs * 1_000_000)
            each()
        }
    }

    @After
    fun stop() = scope.cancel()

    @Test
    fun aChangeInTheMiddleOfAnother_goesOnFromWhereTheCapsuleIs() {
        val motion = SignMotion(spec, Mark.NONE)
        motion.change(Mark.WORKING)
        frames(64)
        val between = motion.form
        assertTrue("on its way: $between", between.width > 1f && between.width < spec.width - 1f)

        motion.change(Mark.UNREAD)
        assertEquals(between.width, motion.form.width, 0f)
        assertEquals(between.gap, motion.form.gap, 0f)
        frames(400)
        assertEquals(spec.form(Mark.UNREAD), motion.form)
        assertEquals(Mark.UNREAD, motion.tone)
    }

    @Test
    fun theDotsLeaveTheirBreathWithoutAJump() {
        val motion = SignMotion(spec, Mark.WORKING)
        motion.change(Mark.WORKING)
        frames(540)
        assertTrue("breathes", motion.round > 0f)

        motion.change(Mark.NEEDS_YOU)
        assertEquals(0f, motion.round, 0f)
        assertTrue("the first dot was at its lowest: ${motion.form.leftAlpha}", abs(motion.form.leftAlpha - 0.42f) < 0.05f)
        frames(400)
        assertEquals(spec.form(Mark.NEEDS_YOU), motion.form)
    }

    @Test
    fun aSignThatCloses_keepsItsColour() {
        val motion = SignMotion(spec, Mark.NEEDS_YOU)
        motion.change(Mark.NONE)
        frames(400)
        assertEquals(Mark.NEEDS_YOU, motion.tone)
        assertEquals(spec.form(Mark.NONE), motion.form)
    }

    @Test
    fun withTheAnimationsOff_theFormIsThereAtOnce_andTheDotsStandStill() {
        val scale = Scale(0f)
        scope = CoroutineScope(Dispatchers.Unconfined + clock + scale)
        val motion = SignMotion(spec, Mark.NONE)
        motion.change(Mark.WORKING)
        assertEquals(spec.form(Mark.WORKING), motion.form)
        frames(600)
        assertEquals(0f, motion.round, 0f)
    }
}
