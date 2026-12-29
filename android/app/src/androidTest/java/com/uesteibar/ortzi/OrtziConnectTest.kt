package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziConnectTest {

    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    @Test
    fun firstRunShowsConnect_badAddressShowsMessageAndKeepsInput() {
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithText("Ortzi").assertIsDisplayed()
        rule.onNodeWithText("Gateway address").assertIsDisplayed()
        rule.onNodeWithText("Session token").assertIsDisplayed()
        rule.onNodeWithTag("connect_button").assertIsDisplayed()
        rule.onNodeWithTag("connect_demo_button").assertIsDisplayed()

        // Bad address shape shows a plain error message and keeps both fields
        rule.onNodeWithTag("connect_address_input").performTextInput("not-a-gateway")
        rule.onNodeWithTag("connect_token_input").performTextInput("demo-token")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        rule.onNodeWithTag("connect_error").assertIsDisplayed()
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithText("not-a-gateway").assertIsDisplayed()

        // Toggling show token reveals the kept token value
        rule.onNodeWithTag("connect_toggle_token").performClick()
        rule.onNodeWithText("demo-token").assertIsDisplayed()
    }

    @Test
    fun tryTheDemoOpensHome_leaveDemoReturnsToConnectAndRestartStaysOnConnect() {
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()

        rule.onNodeWithTag("connect_demo_button").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("bot_row_orbit").assertIsDisplayed()

        // Long press Ortzi title opens Demo sheet with "Leave the demo"
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Demo").assertIsDisplayed()
        rule.onNodeWithText("Leave the demo").assertIsDisplayed()

        // Leave the demo returns to Connect
        rule.onNodeWithTag("gateway_disconnect").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("connect_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("home_list")).assertCountEquals(0)

        // Restarting stays on Connect
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("home_list")).assertCountEquals(0)
    }

    @Test
    fun connectScreenClickableTargetsAreAtLeast48Dp() {
        val density = rule.activity.resources.displayMetrics.density
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        val nodes = rule.onAllNodes(hasClickAction(), useUnmergedTree = false)
            .fetchSemanticsNodes()
        assertTrue("Expected clickable targets on Connect screen", nodes.isNotEmpty())
        val violations = mutableListOf<String>()
        for (node in nodes) {
            val wDp = node.layoutInfo.width / density
            val hDp = node.layoutInfo.height / density
            if (wDp < 47.9f || hDp < 47.9f) {
                val tag = node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                violations.add("connect: tag=$tag size=${wDp}x${hDp}dp")
            }
        }
        assertTrue(
            "Clickable targets smaller than 48dp:\n${violations.joinToString("\n")}",
            violations.isEmpty(),
        )
    }
}
