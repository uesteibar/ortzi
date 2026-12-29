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
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziConnectTest {

    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    @Test
    fun firstRunShowsPasswordFields_badAddressShowsMessageAndKeepsInput() {
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithText("Ortzi").assertIsDisplayed()
        rule.onNodeWithText("Gateway address").assertIsDisplayed()
        rule.onNodeWithTag("connect_username_input").assertIsDisplayed()
        rule.onNodeWithTag("connect_password_input").assertIsDisplayed()
        rule.onNodeWithTag("connect_button").assertIsDisplayed()
        rule.onNodeWithText("Use a session token instead").assertIsDisplayed()
        rule.onNodeWithTag("connect_demo_button").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("connect_token_input")).assertCountEquals(0)

        // Password is hidden by default and revealed only on toggle
        rule.onNodeWithTag("connect_address_input").performTextInput("not-a-gateway")
        rule.onNodeWithTag("connect_username_input").performTextInput("owner")
        rule.onNodeWithTag("connect_password_input").performTextInput("demo-secret")
        Espresso.closeSoftKeyboard()

        val hiddenText = rule.onNodeWithTag("connect_password_input")
            .fetchSemanticsNode()
            .config[SemanticsProperties.EditableText]
            .text
        assertEquals("•••••••••••", hiddenText)

        rule.onNodeWithTag("connect_toggle_password").performClick()
        val revealedText = rule.onNodeWithTag("connect_password_input")
            .fetchSemanticsNode()
            .config[SemanticsProperties.EditableText]
            .text
        assertEquals("demo-secret", revealedText)

        // Bad address shape shows a plain error message and keeps the fields
        rule.onNodeWithTag("connect_button").performClick()

        rule.onNodeWithTag("connect_error").assertIsDisplayed()
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithText("not-a-gateway").assertIsDisplayed()
        rule.onNodeWithText("owner").assertIsDisplayed()
    }

    @Test
    fun swapToSessionTokenAndBackPreservesGatewayAddress() {
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_address_input").performTextInput("http://host:9119")
        Espresso.closeSoftKeyboard()

        // Swap to session token
        rule.onNodeWithTag("connect_swap_method").performClick()
        rule.onNodeWithText("Session token").assertIsDisplayed()
        rule.onNodeWithTag("connect_token_input").assertIsDisplayed()
        rule.onNodeWithText("Use a password instead").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("connect_username_input")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("connect_password_input")).assertCountEquals(0)
        rule.onNodeWithText("http://host:9119").assertIsDisplayed()

        // Swap back to password
        rule.onNodeWithTag("connect_swap_method").performClick()
        rule.onNodeWithTag("connect_username_input").assertIsDisplayed()
        rule.onNodeWithTag("connect_password_input").assertIsDisplayed()
        rule.onNodeWithText("Use a session token instead").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("connect_token_input")).assertCountEquals(0)
        rule.onNodeWithText("http://host:9119").assertIsDisplayed()
    }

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

    @Test
    fun connectScreenClickableTargetsAreAtLeast48Dp() {
        fun assertAllTargets48Dp(modeLabel: String) {
            val density = rule.activity.resources.displayMetrics.density
            val nodes = rule.onAllNodes(hasClickAction(), useUnmergedTree = false)
                .fetchSemanticsNodes()
            assertTrue("Expected clickable targets on Connect ($modeLabel)", nodes.isNotEmpty())
            val violations = mutableListOf<String>()
            for (node in nodes) {
                val wDp = node.layoutInfo.width / density
                val hDp = node.layoutInfo.height / density
                if (wDp < 47.9f || hDp < 47.9f) {
                    val tag = node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                    violations.add("connect($modeLabel): tag=$tag size=${wDp}x${hDp}dp")
                }
            }
            assertTrue(
                "Clickable targets smaller than 48dp:\n${violations.joinToString("\n")}",
                violations.isEmpty(),
            )
        }

        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        assertAllTargets48Dp("password")

        rule.onNodeWithTag("connect_swap_method").performClick()
        rule.waitForIdle()
        assertAllTargets48Dp("token")
    }
}
