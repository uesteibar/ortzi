package com.uesteibar.ortzi

import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test

class DaySeparatorTest {
    private val zone = ZoneId.of("Europe/Madrid")

    /** Wednesday. */
    private val today = LocalDate.of(2026, 1, 14)

    private fun at(text: String): Long =
        LocalDateTime.parse(text).atZone(zone).toInstant().toEpochMilli()

    private fun label(text: String, on: LocalDate = today): String =
        Formatting.formatDay(at(text), on, zone)

    @Test
    fun namesTheDayByHowFarBackItIs() {
        assertEquals("Today", label("2026-01-14T00:00:00"))
        assertEquals("Yesterday", label("2026-01-13T23:59:59"))
        assertEquals("Monday", label("2026-01-12T09:00:00"))
        assertEquals("Thursday", label("2026-01-08T09:00:00"))
        assertEquals("7 January", label("2026-01-07T09:00:00"))
        assertEquals("14 December 2025", label("2025-12-14T09:00:00"))
    }

    @Test
    fun aShortDayStillCountsAsOneDay() {
        // The clocks go forward in the night to 29 March: that day has 23 hours.
        assertEquals("Yesterday", label("2026-03-28T23:30:00", on = LocalDate.of(2026, 3, 29)))
        assertEquals("Yesterday", label("2026-03-29T00:30:00", on = LocalDate.of(2026, 3, 30)))
    }

    @Test
    fun theFirstRowOfEachCalendarDayStartsIt() {
        val times = listOf(
            at("2026-01-12T23:58:00"),
            at("2026-01-12T23:59:00"),
            at("2026-01-13T00:01:00"),
            at("2026-01-13T23:00:00"),
            at("2026-01-14T00:30:00"),
        )

        assertEquals(setOf(0, 2, 4), Formatting.dayStarts(times, zone))
    }

    @Test
    fun aRowWithNoTimeStartsNoDayAndDoesNotEndOne() {
        val times = listOf(0L, at("2026-01-13T10:00:00"), 0L, at("2026-01-13T11:00:00"))

        assertEquals(setOf(1), Formatting.dayStarts(times, zone))
    }

    @Test
    fun theWaitForTheNextDayEndsAtLocalMidnight() {
        assertEquals(60_000L, Formatting.millisUntilNextDay(at("2026-01-14T23:59:00"), zone))
        // The night the clocks go forward is an hour shorter.
        assertEquals(
            23 * 3_600_000L,
            Formatting.millisUntilNextDay(at("2026-03-29T00:00:00"), zone),
        )
    }
}
