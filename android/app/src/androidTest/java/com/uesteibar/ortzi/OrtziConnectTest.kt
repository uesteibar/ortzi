package com.uesteibar.ortzi

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziConnectTest : ConnectScreen() {
    @Test
    fun disconnectRemovesStoredPasswordCredentialsAndReturnsToConnect() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val store = KeystoreCredentialsStore(context)
        val address = "http://127.0.0.1:1"
        store.save(StoredGateway(address, GatewayAuth.Password("owner", "test-password")))

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        // Startup loads stored password credentials and enters Home directly
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("connect_screen")).assertCountEquals(0)

        // Long press Ortzi title -> Disconnect removes credentials and returns to Connect
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText(address).assertIsDisplayed()
        rule.onNodeWithText("Disconnect").assertIsDisplayed()
        rule.onNodeWithTag("gateway_disconnect").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("connect_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        assertNull("Disconnect must clear stored password credentials", store.load())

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
}
