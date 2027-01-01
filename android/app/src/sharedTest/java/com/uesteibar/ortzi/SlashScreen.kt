package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.height
import org.junit.Rule
import org.junit.rules.TestRule
import org.junit.runners.model.Statement

/** What the tests of [OrtziSlashTest] share, on the JVM and on the emulator. */
abstract class SlashScreen {

    companion object {
        /** An idle bot chat, and a session with a turn that runs and a message in its queue. */
        const val IDLE = "c_civic"
        const val RUNNING = "s_mer378"
        const val INPUT = "composer_input"
        const val LIST = "slash_list"
    }
    protected annotation class Phone(val height: Int, val fontScale: Float = 1f)

    /** The screen takes the test's size before the activity starts, and is given back after. */
    @get:Rule(order = 0)
    val screen = TestRule { base, description ->
        val phone = description.getAnnotation(Phone::class.java) ?: return@TestRule base
        object : Statement() {
            override fun evaluate() = onScreen(360, phone.height, phone.fontScale) { base.evaluate() }
        }
    }

    @get:Rule(order = 1)
    val rule = createDemoComposeRule()

    protected val state get() = (rule.activity.application as OrtziApp).ortziState

    protected fun openById(conversationId: String) {
        rule.awaitShown("home_list")
        rule.runOnUiThread { state.openConversation(conversationId) }
        rule.awaitShown("chat_screen")
        rule.awaitShown(INPUT)
    }

    protected fun tapField() {
        rule.onNodeWithTag(INPUT).performClick()
        rule.awaitKeyboard(INPUT)
        rule.awaitStill()
    }

    protected fun write(text: String) {
        rule.onNodeWithTag(INPUT).performTextReplacement(text)
        rule.waitForIdle()
    }

    protected fun written(): String = rule.onNodeWithTag(INPUT).fetchSemanticsNode()
        .config.getOrNull(SemanticsProperties.EditableText)?.text.orEmpty()

    /** Opens the list, which also proves that the catalog of this chat is here. */
    protected fun slash() {
        write("/")
        rule.awaitShown(LIST)
        rule.awaitStill()
    }

    protected fun bounds(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot()
}
