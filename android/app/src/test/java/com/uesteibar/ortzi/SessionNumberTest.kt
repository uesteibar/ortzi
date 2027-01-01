package com.uesteibar.ortzi

import com.uesteibar.ortzi.ui.SessionNumber
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.ortzi_core.SessionCounts

class SessionNumberTest {
    private fun counts(needsYou: UInt, working: UInt, unread: UInt) =
        SessionCounts(needsYou = needsYou, working = working, unread = unread, total = 9u)

    @Test
    fun theStrongestThingIsShown_andNothingWhenAllIsQuiet() {
        assertEquals(SessionNumber.NeedsYou(1u), SessionNumber.of(counts(1u, 2u, 3u)))
        assertEquals(SessionNumber.Working, SessionNumber.of(counts(0u, 2u, 3u)))
        assertEquals(SessionNumber.Working, SessionNumber.of(counts(0u, 2u, 0u)))
        assertEquals(SessionNumber.Unread(3u), SessionNumber.of(counts(0u, 0u, 3u)))
        assertNull(SessionNumber.of(counts(0u, 0u, 0u)))
    }

    @Test
    fun allOfItIsReadAloud() {
        assertEquals("Sessions of Orbit, 1 needs you, 2 working, 1 unread", SessionNumber.spoken("Orbit", counts(1u, 2u, 1u)))
        assertEquals("Sessions of Orbit, 2 need you", SessionNumber.spoken("Orbit", counts(2u, 0u, 0u)))
        assertEquals("Sessions of Orbit", SessionNumber.spoken("Orbit", counts(0u, 0u, 0u)))
    }
}
