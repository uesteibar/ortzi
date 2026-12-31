package com.uesteibar.ortzi

import android.content.res.Configuration
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.SubagentsItem
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Subagent
import uniffi.ortzi_core.SubagentState

/** The rows of subagents on narrow screens and with a large system font. */
@RunWith(AndroidJUnit4::class)
class OrtziSubagentsFontTest {

    @get:Rule
    val rule = createComposeRule()

    private data class Phone(val width: Int, val fontScale: Float)

    private val body = ItemBody.Subagents(
        line = "1 of 3 subagents finished, 1 failed, 1 stopped",
        tookMs = 754_000L,
        subagents = listOf(
            one("done", "Check that the old clients still get the same rows", SubagentState.FINISHED),
            one("failed", "Compare the docs with the new routes", SubagentState.FAILED),
            one("stopped", "Run the migration on a copy of the database", SubagentState.STOPPED),
        ),
    )

    private fun one(id: String, goal: String, state: SubagentState) =
        Subagent(id, goal, goal, state, startedMs = 0L, endedMs = 754_000L, found = null)

    @Test
    fun theTimesAreWholeOnAnyPhone_andTheGoalsTooWithALargeFont() {
        var phone by mutableStateOf(Phone(411, 1f))
        rule.setContent {
            val context = LocalContext.current
            val configuration = LocalConfiguration.current
            val density = remember(configuration, phone) {
                val config = Configuration(configuration).apply { fontScale = phone.fontScale }
                Density(context.createConfigurationContext(config))
            }
            CompositionLocalProvider(LocalDensity provides density) {
                OrtziTheme {
                    // Opened by him.
                    SubagentsItem("g", body, setOf("g"), {}, {}, Modifier.width((phone.width - 26).dp))
                }
            }
        }
        for (width in listOf(320, 360, 411)) {
            for (fontScale in listOf(1f, 1.3f, 2f)) {
                rule.runOnIdle { phone = Phone(width, fontScale) }
                rule.waitForIdle()
                for (id in listOf("done", "failed", "stopped")) {
                    rule.onNodeWithTag("subagent_toggle_$id").assertHeightIsAtLeast(48.dp)
                    expectWhole(phone, "subagent_time_$id")
                    // With the usual font a goal takes two lines beside its time, and may be longer.
                    if (fontScale > 1f) expectWhole(phone, "subagent_goal_$id")
                }
            }
        }
    }

    private fun expectWhole(phone: Phone, tag: String) {
        val layouts = mutableListOf<TextLayoutResult>()
        rule.onNodeWithTag(tag, useUnmergedTree = true).fetchSemanticsNode()
            .config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        val layout = layouts.single()
        val cut = (0 until layout.lineCount).any { layout.isLineEllipsized(it) } || layout.didOverflowHeight
        val widest = (0 until layout.lineCount).maxOf { layout.getLineRight(it) - layout.getLineLeft(it) }
        assertTrue("$phone cuts \"${layout.layoutInput.text.text}\"", !cut && widest <= layout.size.width + 1)
    }
}
