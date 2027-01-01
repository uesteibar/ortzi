package com.uesteibar.ortzi

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithContentDescription
import org.junit.Rule

/** What the tests of [OrtziAndroid2Test] share, on the JVM and on the emulator. */
abstract class Android2Screen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun assertDraftPlace(botName: String, projectName: String?) {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithContentDescription(DraftPlacePolicy.botAccessibilityLabel(botName))
            .assertIsDisplayed()
        rule.onNodeWithContentDescription(DraftPlacePolicy.projectAccessibilityLabel(projectName))
            .assertIsDisplayed()
    }

    protected fun waitForHome() {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
    }
}
