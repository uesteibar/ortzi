package com.uesteibar.ortzi

import androidx.compose.material3.Text
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.ui.CodeBlockView
import com.uesteibar.ortzi.ui.rememberDayClock
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziReadingPartsTest {

    @get:Rule
    val rule = createComposeRule()

    @Test
    fun aRefusedCopyDoesNotShowTheCheck() {
        var asked: String? = null
        rule.setContent {
            CodeBlockView(code = "make it", copy = { asked = it; false })
        }

        rule.onNodeWithContentDescription("Copy code").performClick()
        rule.waitForIdle()

        assertEquals("make it", asked)
        rule.onNodeWithContentDescription("Copy code").assertExists()
        rule.onNodeWithContentDescription("Copied").assertDoesNotExist()
    }

    @Test
    fun theLabelChangesWhenMidnightPassesWithTheScreenOpen() {
        val zone = ZoneId.systemDefault()
        fun at(text: String) = LocalDateTime.parse(text).atZone(zone).toInstant().toEpochMilli()
        val message = at("2026-01-14T23:58:00")
        var now = at("2026-01-14T23:59:30")
        rule.mainClock.autoAdvance = false
        rule.setContent {
            val clock = rememberDayClock { now }
            Text(Formatting.formatDay(message, clock.today, clock.zone))
        }
        rule.mainClock.advanceTimeByFrame()
        rule.onNodeWithText("Today").assertExists()

        now = at("2026-01-15T00:00:00")
        rule.mainClock.advanceTimeBy(31_000)

        rule.onNodeWithText("Yesterday").assertExists()
    }
}
