package com.uesteibar.ortzi

import com.uesteibar.ortzi.ui.FaceTrim
import com.uesteibar.ortzi.ui.VisibleBox
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FaceTrimTest {
    private val solid = 0xFF336699.toInt()

    private fun picture(width: Int, height: Int, pixel: (x: Int, y: Int) -> Int) =
        IntArray(width * height) { pixel(it % width, it / width) }

    @Test
    fun anEmptyMargin_isLeftOut() {
        val argb = picture(10, 10) { x, y -> if (x in 2..7 && y in 3..6) solid else 0 }
        assertEquals(VisibleBox(0.2f, 0.3f, 0.8f, 0.7f), FaceTrim.visibleBox(argb, 10, 10))
        assertFalse(FaceTrim.isOpaque(argb))
    }

    @Test
    fun aPictureOutOfTheMiddle_andNotSquare_keepsItsOwnBox() {
        val argb = picture(20, 10) { x, y -> if (x in 15..19 && y in 0..4) solid else 0 }
        assertEquals(VisibleBox(0.75f, 0f, 1f, 0.5f), FaceTrim.visibleBox(argb, 20, 10))
    }

    @Test
    fun whatIsAlmostClear_doesNotCount() {
        // 16 % of 255 is 40.8.
        val argb = picture(10, 10) { x, _ -> if (x == 0) 40 shl 24 else if (x == 5) 41 shl 24 else 0 }
        assertEquals(VisibleBox(0.5f, 0f, 0.6f, 1f), FaceTrim.visibleBox(argb, 10, 10))
    }

    @Test
    fun aPictureWithoutTransparency_isWhole() {
        val argb = picture(8, 8) { _, _ -> solid }
        assertEquals(VisibleBox(0f, 0f, 1f, 1f), FaceTrim.visibleBox(argb, 8, 8))
        assertTrue(FaceTrim.isOpaque(argb))
    }

    @Test
    fun anEmptyPicture_hasNoBox() {
        assertNull(FaceTrim.visibleBox(IntArray(64), 8, 8))
    }
}
