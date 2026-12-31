package com.uesteibar.ortzi

import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test

class ResetTimeTest {
    private val zone = ZoneId.of("Europe/Madrid")

    private fun at(text: String): Long =
        LocalDateTime.parse(text).atZone(zone).toInstant().toEpochMilli()

    /** As seen on a Tuesday, late. */
    private fun reset(text: String): String =
        Formatting.formatReset(at(text), at("2026-12-29T23:38:00"), zone)

    @Test
    fun saysTheWeekdayOnAnotherDayAndTheDateWhenItIsFarAway() {
        assertEquals("23:43", reset("2026-12-29T23:43:00"))
        assertEquals("Wed 00:08", reset("2026-12-30T00:08:00"))
        assertEquals("Mon 04:00", reset("2027-01-04T04:00:00"))
        assertEquals("5 Jan", reset("2027-01-05T09:00:00"))
    }
}
