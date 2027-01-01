package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule

/** What the tests of [OrtziReturningTest] share, on the JVM and on the emulator. */
abstract class ReturningScreen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    protected fun onMain(block: () -> Unit) =
        InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

    protected fun shows(tag: String) =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    protected fun waitFor(tag: String, shown: Boolean = true) =
        rule.waitUntil(5_000) { shows(tag) == shown }

    protected fun openChat(id: String) {
        rule.runOnIdle { appState().openConversation(id) }
        waitFor("chat_screen")
    }

    private companion object {
        const val BOT = "orbit"

        /** Sessions of the fixture. */
        const val SESSION = "s_mer378"
        const val LONG_SESSION = "s_long"
    }
}
