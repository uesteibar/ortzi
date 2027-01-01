package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule

/** What the tests of [OrtziKeptTest] share, on the JVM and on the emulator. */
abstract class KeptScreen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected val app: OrtziApp get() = rule.activity.application as OrtziApp

    protected fun appState(): OrtziState = app.ortziState

    protected fun onMain(block: () -> Unit) =
        InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

    protected fun shows(tag: String) =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    protected fun waitFor(tag: String, shown: Boolean = true) =
        rule.waitUntil(5_000) { shows(tag) == shown }

    private companion object {
        /** A session of the fixture. */
        const val SESSION = "s_mer378"
        const val LOADING = "Loading messages…"
        const val WAITS = "This chat opens when the gateway answers."

        /** The core's own name for it. */
        const val KEPT_FILE = "roster.json"
    }
}
