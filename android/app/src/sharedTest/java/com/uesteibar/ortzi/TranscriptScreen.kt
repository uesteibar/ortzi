package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import org.junit.Rule

/** What the tests of [OrtziTranscriptTest] share, on the JVM and on the emulator. */
abstract class TranscriptScreen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    protected fun openBotChat(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_$botId"))
        rule.onNodeWithTag("bot_hit_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    protected data class VisibleRow(val tag: String, val top: Float, val bottom: Float)

    protected fun visibleTranscriptItems(): List<VisibleRow> {
        val matcher = SemanticsMatcher("transcript_row") { node ->
            val tag = node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
            tag != null && (tag.startsWith("msg_") || tag.startsWith("receipt_") || tag == "status_line")
        }
        return rule.onAllNodes(matcher)
            .fetchSemanticsNodes()
            .filter { it.layoutInfo.isPlaced }
            .map { node ->
                val tag = node.config[SemanticsProperties.TestTag]
                val top = node.positionInRoot.y
                val bottom = top + node.size.height.toFloat()
                VisibleRow(tag = tag, top = top, bottom = bottom)
            }
            .sortedBy { it.top }
    }
}
