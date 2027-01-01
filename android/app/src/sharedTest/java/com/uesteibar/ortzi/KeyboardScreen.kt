package com.uesteibar.ortzi

import android.os.SystemClock
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import uniffi.ortzi_core.ItemBody

/** What the tests of [OrtziKeyboardTest] share, on the JVM and on the emulator. */
abstract class KeyboardScreen {

    companion object {
        const val CIVIC = "c_civic"
        /** A session of the demo whose turn runs. */
        const val RUNNING = "s_mer378"
    }
    @get:Rule
    val rule = createDemoComposeRule()

    protected val state get() = (rule.activity.application as OrtziApp).ortziState

    protected val instrumentation get() = InstrumentationRegistry.getInstrumentation()

    protected fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    protected fun await(tag: String) = rule.waitUntil(5_000) { shown(tag) }

    protected fun openCivic() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        await("composer_input")
    }

    /** What a soft keyboard holds once he has tapped the field with [tag], and what the field told it. */
    protected fun keyboardOn(tag: String): Pair<InputConnection, EditorInfo> {
        rule.onNodeWithTag(tag).performClick()
        rule.waitForIdle()
        // The window of the field: a dialog has one of its own.
        val window = (rule.onNodeWithTag(tag).fetchSemanticsNode().root as ViewRootForTest).view
        val info = EditorInfo()
        val connection = rule.runOnUiThread { checkNotNull(window.findFocus().onCreateInputConnection(info)) }
        return connection to info
    }

    /** One event of a key, as a real keyboard gives it. */
    protected fun key(code: Int, action: Int, meta: Int = 0, repeat: Int = 0, flags: Int = 0) {
        val now = SystemClock.uptimeMillis()
        instrumentation.sendKeySync(
            KeyEvent(now, now, action, code, repeat, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, flags),
        )
        rule.waitForIdle()
    }

    protected fun press(code: Int, meta: Int = 0, flags: Int = 0) {
        key(code, KeyEvent.ACTION_DOWN, meta, flags = flags)
        key(code, KeyEvent.ACTION_UP, meta, flags = flags)
    }

    protected fun enter() = press(KeyEvent.KEYCODE_ENTER)

    /** He taps the composer and types on a real keyboard. */
    protected fun type(text: String) {
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitForIdle()
        instrumentation.sendStringSync(text)
        rule.waitForIdle()
    }

    protected fun said(): List<ItemBody.User> = state.conversation?.items.orEmpty().mapNotNull { it.body as? ItemBody.User }

    protected fun awaitSent(text: String) {
        rule.waitUntil(5_000) { said().any { it.text == text } }
    }
}
