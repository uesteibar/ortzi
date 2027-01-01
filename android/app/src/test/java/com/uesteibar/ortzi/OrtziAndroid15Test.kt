package com.uesteibar.ortzi

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAndroid15Test : Android15Screen() {
    @Test
    fun pinAndUnpinBot_changesOrderShowsPinGlyphAndSurvivesRestart() {
        val initialOrder = checkNotNull(appState().roster).bots.map { it.id }
        assertNotEquals("Expected civic not to start first", "civic", initialOrder.first())

        // Long press Civic -> Pin to top
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_civic"))
        rule.onNodeWithTag("bot_hit_civic").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("menu_pin")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Pin to top").assertIsDisplayed()
        rule.onNodeWithTag("menu_pin").performClick()

        // Civic moves to the top of the roster and shows the grey pin glyph next to its name
        rule.waitUntil(5_000) {
            val bots = appState().roster?.bots.orEmpty()
            bots.firstOrNull()?.id == "civic" && bots.firstOrNull()?.pinned == true
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_civic"))
        rule.onNodeWithTag("bot_pin_civic", useUnmergedTree = true).assertIsDisplayed()
        val civicTop = rule.onNodeWithTag("bot_row_civic").fetchSemanticsNode().boundsInRoot.top
        val orbitTop = rule.onNodeWithTag("bot_row_orbit").fetchSemanticsNode().boundsInRoot.top
        assertTrue("Expected pinned Civic ($civicTop) above Orbit ($orbitTop)", civicTop < orbitTop)
        captureShot("ortzi-i3-15-pinned-bot.png")

        // Survives an app restart: recreate OrtziState and enter demo mode -> Civic stays pinned first
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val app = rule.activity.application as OrtziApp
            app.recreateStateForRestart()
            app.ortziState.enterDemoMode()
        }
        rule.waitUntil(5_000) {
            val bots = appState().roster?.bots.orEmpty()
            bots.firstOrNull()?.id == "civic" && bots.firstOrNull()?.pinned == true
        }

        // Long press pinned Civic -> Unpin restores order and hides pin glyph
        rule.activityRule.scenario.recreate()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("bot_pin_civic"), useUnmergedTree = true)
                .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("bot_hit_civic").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("menu_pin")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Unpin").assertIsDisplayed()
        rule.onNodeWithTag("menu_pin").performClick()

        rule.waitUntil(5_000) {
            val bots = appState().roster?.bots.orEmpty()
            bots.firstOrNull()?.id != "civic" && bots.none { it.id == "civic" && it.pinned }
        }
        rule.onAllNodes(hasTestTag("bot_pin_civic"), useUnmergedTree = true).assertCountEquals(0)
    }
}
