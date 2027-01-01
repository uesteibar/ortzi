package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import java.io.File

/** What the tests of [OrtziVoiceTest] share, on the JVM and on the emulator. */
abstract class VoiceScreen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun voiceDir(): File =
        AndroidVoiceRecorderFactory.voiceNotesDir(InstrumentationRegistry.getInstrumentation().targetContext)

    protected fun openBotChat(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_$botId"))
        rule.onNodeWithTag("bot_hit_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    companion object {
        private const val FIXTURE_TRANSCRIPT =
            "This is a sample voice note from the fixture backend."
    }
}
