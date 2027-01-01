package com.uesteibar.ortzi

import android.view.KeyEvent
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import uniffi.ortzi_core.ItemBody

/** What the tests of [OrtziTypingTest] share, on the JVM and on the emulator. */
abstract class TypingScreen {

    companion object {
        /** Made up. It stands for a key, a password and a code. */
        const val VALUE = "made-up-7f3a"
        const val CIVIC = "c_civic"
    }
    @get:Rule
    val rule = createDemoComposeRule()

    protected val state get() = (rule.activity.application as OrtziApp).ortziState

    protected val device get() = InstrumentationRegistry.getInstrumentation()

    protected fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    protected fun keyboardIsOpen(): Boolean = rule.runOnUiThread {
        ViewCompat.getRootWindowInsets(rule.activity.window.decorView)!!
            .isVisible(WindowInsetsCompat.Type.ime())
    }

    protected fun type(text: String) {
        rule.waitForIdle()
        device.sendStringSync(text)
        rule.waitForIdle()
    }

    protected fun enter() = device.sendKeyDownUpSync(KeyEvent.KEYCODE_ENTER)

    protected fun receipt(text: String) = rule.waitUntil(5_000) {
        state.conversation?.items.orEmpty().any { (it.body as? ItemBody.Receipt)?.text == text }
    }

    protected fun cardComes() = rule.waitUntil(5_000) { shown("request_card") }

    @Before
    fun openCivic() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { shown("composer_input") }
    }

    /** The card comes on its own, and [draft] is in the composer then. */
    protected fun cardComesBeside(draft: String) {
        rule.runOnUiThread {
            state.updateDraft(CIVIC, "ask key")
            state.submitComposer(CIVIC)
            state.updateDraft(CIVIC, draft)
        }
        cardComes()
    }

    protected fun theComposerHasNothing() {
        assertEquals("", state.draftFor(CIVIC))
        assertTrue(state.conversation!!.queue.messages.isEmpty())
    }
}
