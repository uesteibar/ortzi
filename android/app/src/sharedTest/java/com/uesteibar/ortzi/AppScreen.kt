package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import org.junit.Rule

/** What the tests of [OrtziAppTest] share, on the JVM and on the emulator. */
abstract class AppScreen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun openSession(botId: String, sessionId: String) {
        rule.onNodeWithTag("bot_toggle_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_$sessionId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
    }
}
