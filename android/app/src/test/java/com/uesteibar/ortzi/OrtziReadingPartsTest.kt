package com.uesteibar.ortzi

import androidx.compose.material3.Text
import android.content.res.Configuration
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.ui.CodeBlockView
import com.uesteibar.ortzi.ui.MarkdownReply
import com.uesteibar.ortzi.ui.rememberDayClock
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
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
    fun aLongCellWrapsTheSameAtALargeSystemFont() {
        val words = "A preview for each branch, logs for seven days and a price list for every region"
        var fontScale by mutableFloatStateOf(1f)
        rule.setContent {
            val context = LocalContext.current
            val configuration = LocalConfiguration.current
            // The system's own density: from Android 14 it scales large text less than small.
            val density = remember(configuration, fontScale) {
                val config = Configuration(configuration).apply { this.fontScale = fontScale }
                Density(context.createConfigurationContext(config))
            }
            CompositionLocalProvider(LocalDensity provides density) {
                // Wider than a phone, so the long column wraps at its own limit.
                MarkdownReply(
                    "| Offer | Builds | Traffic | Included |\n|---|---|---|---|\n" +
                        "| Lighthouse | on every push | unlimited traffic | $words |",
                )
            }
        }
        fun lines(): Int {
            val layouts = mutableListOf<TextLayoutResult>()
            rule.onNodeWithText(words).performSemanticsAction(SemanticsActions.GetTextLayoutResult) {
                it(layouts)
            }
            return layouts.single().lineCount
        }
        val usual = lines()

        fontScale = 2f
        rule.waitForIdle()

        assertTrue("$usual lines became ${lines()}", lines() <= usual + 1)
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
