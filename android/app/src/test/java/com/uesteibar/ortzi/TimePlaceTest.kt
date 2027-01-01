package com.uesteibar.ortzi

import com.uesteibar.ortzi.ui.timeTop
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The ends of the rule for a message's time, in a transcript 700 high. */
class TimePlaceTest {

    private fun top(
        usual: Float,
        messageTop: Float,
        messageBottom: Float,
        coverTop: Float = Float.POSITIVE_INFINITY,
    ) = timeTop(usual, 16f, messageTop, messageBottom, viewHeight = 700f, coverTop, gap = 8f)

    @Test
    fun theTimeNeverLeavesItsMessage() {
        // Only the last line of it is in view, under the upper edge.
        assertEquals(-6f, top(usual = -496f, messageTop = -500f, messageBottom = 10f))
        // Only its first line is, over the lower edge.
        assertEquals(695f, top(usual = 699f, messageTop = 695f, messageBottom = 900f))
    }

    @Test
    fun aMessageWithNoRoomOverAFloatingControlShowsNoTime() {
        assertNull(top(usual = 594f, messageTop = 590f, messageBottom = 900f, coverTop = 600f))
    }
}
