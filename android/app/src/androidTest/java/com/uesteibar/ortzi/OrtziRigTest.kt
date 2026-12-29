package com.uesteibar.ortzi

import android.util.Log
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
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
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziRigTest {

    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private fun rigArgs(): Pair<String, String> {
        val args = InstrumentationRegistry.getArguments()
        val url = args.getString(ARG_URL)
        val token = args.getString(ARG_TOKEN)
        assumeTrue(
            "Skipped without rig instrumentation arguments",
            !url.isNullOrBlank() && !token.isNullOrBlank(),
        )
        return url!! to token!!
    }

    @Test
    fun connectReadSendRestartAndDisconnect() {
        val (url, token) = rigArgs()
        assumeTrue(
            "Skipped during stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) != "true",
        )

        // 1. Connect with the rig address and token
        connectToRig(url, token)

        // Home opens with bots alpha, beta and default
        rule.onNodeWithTag("bot_row_alpha").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_default").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("connection_bar")).assertCountEquals(0)

        // 2. alpha opens with projects Atlas (2 sessions) and Borealis (1)
        rule.onNodeWithTag("bot_toggle_alpha").performClick()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasText("Atlas")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Borealis")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNode(projectHeaderMatcher("Atlas", "2")).assertIsDisplayed()
        rule.onNode(projectHeaderMatcher("Borealis", "1")).assertIsDisplayed()

        // Empty state: beta has no sessions and shows one quiet grey line
        rule.onNodeWithTag("bot_toggle_beta").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("no_sessions_beta")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("no_sessions_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_toggle_beta").performClick()

        // Empty bot chat + refused intent keeps typed text and shows snackbar
        rule.onNodeWithTag("bot_hit_default").performClick()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("chat_empty")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_empty").assertIsDisplayed()
        val keptText = "Keep my draft on refusal"
        rule.onNodeWithTag("composer_input").performTextInput(keptText)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Not built yet").assertIsDisplayed()
        rule.onNodeWithText(keptText).assertIsDisplayed()
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

        // 3. A session opens and shows its stored messages
        val sessionNodes = rule.onAllNodes(
            SemanticsMatcher("session row") { node ->
                node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                    ?.startsWith("session_") == true
            },
        ).fetchSemanticsNodes()
        assertTrue("Expected at least one session under alpha", sessionNodes.isNotEmpty())
        val firstSessionTag = sessionNodes.first().config[SemanticsProperties.TestTag]
        rule.onNodeWithTag(firstSessionTag).performClick()

        rule.waitUntil(15_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(
                    SemanticsMatcher("transcript message") { node ->
                        node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                            ?.startsWith("msg_") == true
                    },
                ).fetchSemanticsNodes().isNotEmpty()
        }

        // 4. Send [[say Hello from the rig.]] -> bubble, status line, then reply "Hello from the rig."
        val prompt = "[[say Hello from the rig.]]"
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()

        var sawStatusLine = false
        val appState = (rule.activity.application as OrtziApp).ortziState
        rule.onNodeWithTag("composer_action").performClick()

        // Check status line immediately and during turn execution
        rule.waitUntil(30_000) {
            if (appState.conversation?.status != null ||
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
            ) {
                sawStatusLine = true
            }
            rule.onAllNodes(hasText("Hello from the rig.")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText(prompt).assertIsDisplayed()
        rule.onNodeWithText("Hello from the rig.").assertIsDisplayed()
        assertTrue("Expected status line during the turn", sawStatusLine)

        // Return home
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

        // 5. After an app restart, home opens directly without Connect
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        rule.onAllNodes(hasTestTag("connect_screen")).assertCountEquals(0)
        rule.onNodeWithTag("home_list").assertIsDisplayed()
        rule.waitUntil(30_000) {
            rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_beta")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_default")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isEmpty()
        }

        // Disconnect forgets credentials and returns to Connect; restart stays on Connect
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText(url).assertIsDisplayed()
        rule.onNodeWithText("Disconnect").assertIsDisplayed()
        rule.onNodeWithTag("gateway_disconnect").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("connect_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
    }

    @Test
    fun wrongToken_showsMessageAndStaysOnConnect() {
        val (url, _) = rigArgs()
        assumeTrue(
            "Skipped during stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) != "true",
        )

        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_token_input").performTextInput("wrong-token-for-test")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        // Wrong token must fail promptly (within 5 seconds) and name the token
        val startedMs = System.currentTimeMillis()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("connect_error")).fetchSemanticsNodes().isNotEmpty()
        }
        val elapsedMs = System.currentTimeMillis() - startedMs
        assertTrue("Expected wrong token to fail within 5s, took ${elapsedMs}ms", elapsedMs <= 5_000L)
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        val errorText = rule.onNodeWithTag("connect_error")
            .assertIsDisplayed()
            .fetchSemanticsNode()
            .config[SemanticsProperties.Text]
            .joinToString(" ") { it.text }
        assertTrue(
            "Expected connect error to name the token, got: $errorText",
            errorText.contains("token", ignoreCase = true),
        )
        rule.onNodeWithText(url).assertIsDisplayed()
    }

    @Test
    fun stopRigWhileHomeShown_showsOfflineAndKeepsRosterVisible() {
        val (url, token) = rigArgs()
        assumeTrue(
            "Runs only in stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) == "true",
        )

        connectToRig(url, token)
        rule.onNodeWithTag("bot_row_alpha").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_default").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("connection_bar")).assertCountEquals(0)

        // Signal the host runner to stop the rig now
        Log.i(LOG_TAG, READY_FOR_STOP)

        rule.waitUntil(30_000) {
            rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Offline")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("connection_bar").assertIsDisplayed()
        rule.onNodeWithText("Offline").assertIsDisplayed()
        // Last roster stays visible while offline
        rule.onNodeWithTag("bot_row_alpha").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_default").assertIsDisplayed()
    }

    private fun projectHeaderMatcher(name: String, count: String): SemanticsMatcher =
        SemanticsMatcher("project header $name ($count)") { node ->
            val texts = node.config.getOrElseNullable(SemanticsProperties.Text) { null }
                ?.map { it.text }
                .orEmpty()
            name in texts && count in texts
        }

    private fun connectToRig(url: String, token: String) {
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_token_input").performTextInput(token)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        val appState = (rule.activity.application as OrtziApp).ortziState
        try {
            rule.waitUntil(30_000) {
                if (appState.connectError != null) {
                    throw AssertionError(
                        "Connect failed with error=${appState.connectError}, mode=${appState.sessionMode}, conn=${appState.roster?.connection}",
                    )
                }
                rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("bot_row_beta")).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("bot_row_default")).fetchSemanticsNodes().isNotEmpty()
            }
        } catch (e: Throwable) {
            throw AssertionError(
                "connectToRig failed: mode=${appState.sessionMode}, inProgress=${appState.connectInProgress}, " +
                    "error=${appState.connectError}, progress=${appState.connectProgressMessage}, " +
                    "rosterBots=${appState.roster?.bots?.map { it.id }}, conn=${appState.roster?.connection}",
                e,
            )
        }
    }

    companion object {
        const val ARG_URL = "ortzi_rig_url"
        const val ARG_TOKEN = "ortzi_rig_token"
        const val ARG_STOP_PHASE = "ortzi_rig_stop_phase"
        const val LOG_TAG = "OrtziRigTest"
        const val READY_FOR_STOP = "READY_FOR_STOP"
    }
}
