package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BackTrailTest {

    @Test
    fun backReturnsToTheChatsHeCameFromTheLatestFirst() {
        val trail = BackTrail.push(BackTrail.push(emptyList(), "a"), "b")

        val (first, rest) = BackTrail.pop(trail, current = "c") { true }
        val (second, none) = BackTrail.pop(rest, current = first) { true }

        assertEquals("b", first)
        assertEquals("a", second)
        assertNull(BackTrail.pop(none, current = second) { true }.first)
    }

    @Test
    fun aChatThatIsGoneOrAlreadyOnScreenIsSkipped() {
        val trail = listOf("a", "b", "archived")

        val (target, rest) = BackTrail.pop(trail, current = "b") { it != "archived" }

        assertEquals("a", target)
        assertEquals(emptyList<String>(), rest)
    }
}
