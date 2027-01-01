package com.uesteibar.ortzi

import android.content.res.Configuration
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.OpenSteps
import com.uesteibar.ortzi.ui.STATUS_KEY
import com.uesteibar.ortzi.ui.StatusSteps
import com.uesteibar.ortzi.ui.WorkedSteps
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.StatusLine
import uniffi.ortzi_core.Step

private const val WORKED = "Worked for 11m 14s · 12 steps"

/** The steps of a turn on a narrow phone, with the usual text and with large text. */
@RunWith(AndroidJUnit4::class)
class OrtziStepsFontTest {

    @get:Rule
    val rule = createComposeRule()

    private val now = System.currentTimeMillis()

    private fun step(id: String, line: String, command: Boolean, endedMs: Long?) =
        Step(id, command, line, text = null, textCut = false, startedMs = now - 131_000L, endedMs, failed = false)

    private fun cut(text: String): Boolean {
        val layouts = mutableListOf<TextLayoutResult>()
        rule.onNodeWithText(text, useUnmergedTree = true)
            .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
        val layout = layouts.single()
        return layout.isLineEllipsized(layout.lineCount - 1) || layout.didOverflowHeight
    }

    private fun height(tag: String) = rule.onNodeWithTag(tag).fetchSemanticsNode().size.height.toFloat()

    @Test
    fun largeTextCutsNoWordOfTheLineAndNoTime() {
        var fontScale by mutableFloatStateOf(1f)
        val command = "cargo test --workspace --locked --no-fail-fast -- views:: --test-threads 4"
        val steps = listOf(
            step("read", "Read contract.md", command = false, endedMs = now),
            step("run", command, command = true, endedMs = null),
        )
        val runs = StatusLine(command, true, "Running a command", now - 674_000L, steps)
        var status by mutableStateOf(runs)
        rule.setContent {
            val context = LocalContext.current
            val configuration = LocalConfiguration.current
            val density = remember(configuration, fontScale) {
                val config = Configuration(configuration).apply { this.fontScale = fontScale }
                Density(context.createConfigurationContext(config))
            }
            val chat = rememberLazyListState()
            val open = remember { OpenSteps(chat) }
            CompositionLocalProvider(LocalDensity provides density) {
                OrtziTheme {
                    LazyColumn(modifier = Modifier.size(360.dp, 640.dp), state = chat, reverseLayout = true) {
                        item(key = STATUS_KEY) { StatusSteps(status, open, onHold = {}) }
                        item(key = "kept") {
                            val before = listOf(step("before", "Read notes.md", command = false, endedMs = now))
                            WorkedSteps("kept", ItemBody.Worked(WORKED, before), open, onHold = {})
                        }
                    }
                }
            }
        }
        for (scale in listOf(1f, 1.3f, 2f)) {
            rule.runOnIdle { fontScale = scale }
            rule.waitForIdle()
            assertTrue("$scale cuts the line that stays", !cut(WORKED))
            rule.onNodeWithTag("status_line").assertHeightIsAtLeast(48.dp)
            // The line has one height, whatever it says.
            val usual = height("status_line")
            rule.runOnIdle { status = runs.copy(text = "Working", command = false) }
            rule.waitForIdle()
            assertEquals("$scale", usual, height("status_line"), 1f)
            rule.runOnIdle { status = runs }

            rule.onNodeWithTag("status_line").performClick()
            rule.waitForIdle()
            assertEquals("$scale", usual, height("status_line"), 1f)
            assertTrue("$scale cuts the words of the line", !cut("Running a command"))
            for (id in listOf("read", "run")) {
                rule.onNodeWithTag("step_$id").assertHeightIsAtLeast(48.dp).assertIsDisplayed()
                rule.onNodeWithTag("step_time_$id", useUnmergedTree = true).assertIsDisplayed()
            }
            assertTrue("$scale", !cut("Read contract.md"))
            rule.onNodeWithTag("status_line").performClick()
            rule.waitForIdle()
        }
    }
}
