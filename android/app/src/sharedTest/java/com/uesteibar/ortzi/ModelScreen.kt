package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import org.junit.Rule

/** What the tests of [OrtziModelTest] share, on the JVM and on the emulator. */
abstract class ModelScreen {

    companion object {
        const val FABLE = "anthropic/fable-5.2"
        const val OPUS = "anthropic/opus-5.6"
        const val HAIKU = "anthropic/haiku-5.5"
        const val SOL = "openai/gpt-6.2-sol"
        const val TERA = "openai/gpt-5.6-tera"
        const val GEMMA = "openrouter/gemma-4-27b"
        const val REFUSED = "openrouter/nova-lite-2"
    }
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun exists(tag: String) = rule.shows(tag)

    protected fun await(tag: String) = rule.awaitShown(tag)

    protected fun says(tag: String, label: String) =
        rule.onAllNodes(hasTestTag(tag) and hasText(label), useUnmergedTree = true)
            .fetchSemanticsNodes().isNotEmpty()

    /** What the composer's name says once it is open; a null [effort] is the name alone. */
    protected fun awaitName(model: String, effort: String?) {
        rule.openComposer()
        rule.waitUntil(5_000) {
            says("composer_name_model", model) &&
                if (effort == null) !exists("composer_name_effort") else says("composer_name_effort", effort)
        }
    }

    protected fun openSession() {
        await("home_list")
        if (!exists("session_s_mer378")) rule.onNodeWithTag("bot_toggle_orbit").performClick()
        await("session_s_mer378")
        rule.onNodeWithTag("session_s_mer378").performClick()
        await("chat_screen")
    }
}
