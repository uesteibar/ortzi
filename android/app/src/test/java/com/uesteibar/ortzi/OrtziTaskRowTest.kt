package com.uesteibar.ortzi

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.ui.TaskList
import com.uesteibar.ortzi.ui.TasksControl
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Task
import uniffi.ortzi_core.TaskKind

@RunWith(AndroidJUnit4::class)
class OrtziTaskRowTest {

    @get:Rule
    val rule = createComposeRule()

    private val command = (1..60).joinToString("\n") { "echo line $it" }
    private val tasks = listOf(
        Task("run", TaskKind.PROCESS, "echo line 1", command, false, 0L, false),
        Task("look", TaskKind.SUBAGENT, "Check the filters", "Check the filters\nReport each one.", true, 0L, true),
    )
    private val stopped = mutableListOf<String>()
    private var running by mutableStateOf(tasks)

    private fun showControl() {
        rule.setContent {
            TasksControl(
                conversationId = "c",
                tasks = running,
                isStopping = { false },
                stopError = { null },
                onStopTask = { stopped += it },
            )
        }
    }

    private fun openSheet() {
        showControl()
        rule.onNodeWithTag("tasks_toggle").performClick()
    }

    private fun tapSays(id: String): String? =
        rule.onNodeWithTag("task_toggle_$id").fetchSemanticsNode().config[SemanticsActions.OnClick].label

    private fun shown(tag: String): Boolean =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    @Test
    fun theControlSaysHowManyRunAndItsSheetGoesWithTheLastTask() {
        showControl()
        rule.onNodeWithContentDescription("2 tasks running")
            .assertIsDisplayed()
            .assertHeightIsAtLeast(48.dp)
            .assertWidthIsAtLeast(48.dp)
        assertTrue(!shown("tasks_sheet"))

        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.onNodeWithTag("tasks_title").assertIsDisplayed()
        rule.onNodeWithText("2 tasks running").assertIsDisplayed()

        running = tasks.drop(1)
        rule.onNodeWithText("1 task running").assertIsDisplayed()

        running = emptyList()
        rule.waitForIdle()
        assertTrue(!shown("tasks_sheet") && !shown("tasks_toggle"))
        // The next task starts with the sheet closed.
        running = tasks
        rule.waitForIdle()
        assertTrue(shown("tasks_toggle") && !shown("tasks_sheet"))
    }

    @Test
    fun aTapOnARowShowsTheWholeTextAndASecondOneHidesIt() {
        openSheet()
        rule.onNodeWithTag("task_toggle_run").assertHeightIsAtLeast(48.dp)
        assertEquals("Show full command", tapSays("run"))
        assertEquals("Show full goal", tapSays("look"))
        assertTrue(!shown("task_detail_run") && !shown("task_detail_look"))

        rule.onNodeWithTag("task_toggle_run").performClick()
        assertEquals("Hide full command", tapSays("run"))
        rule.onNodeWithText(command, useUnmergedTree = true).assertExists()
        rule.onNodeWithTag("task_toggle_look").performScrollTo().assertIsDisplayed()
        assertTrue(rule.onNodeWithTag("task_detail_run").getBoundsInRoot().height <= 240.dp)
        assertTrue(!shown("task_cut_run") && !shown("task_detail_look"))

        rule.onNodeWithTag("task_toggle_run").performScrollTo().performClick()
        assertTrue(!shown("task_detail_run"))
    }

    @Test
    fun stopDoesNotOpenTheRowAndACutGoalSaysSo() {
        openSheet()
        rule.onNodeWithTag("task_stop_look").performClick()
        assertEquals(listOf("look"), stopped)
        assertTrue(!shown("task_detail_look"))

        rule.onNodeWithTag("task_toggle_look").performClick()
        rule.onNodeWithText("The gateway sent only the start").assertIsDisplayed()

        // Closed and opened again, the sheet starts with every row closed.
        rule.pressBack()
        rule.waitUntil(5_000) { !shown("tasks_sheet") }
        rule.onNodeWithTag("tasks_toggle").performClick()
        assertTrue(shown("task_toggle_look") && !shown("task_detail_look"))
    }

    private fun top(tag: String) = rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot().top
    private fun bottom(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot().bottom

    @Test
    fun openingARowBringsItsTextIntoView() {
        openSheet()
        rule.onNodeWithTag("task_toggle_run").performClick()
        // Below the tall text of the first row: in view is only its line, at the bottom edge.
        rule.onNodeWithTag("task_toggle_look").performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue(bottom("task_detail_look") <= bottom("tasks_list") + 1.dp)
        assertTrue(top("task_toggle_look") >= top("tasks_list") - 1.dp)
    }

    @Test
    fun aTextTallerThanTheListStartsAtItsRow() {
        // As in a short window: the list has less room than the row and its text need.
        rule.setContent {
            Box(Modifier.height(200.dp)) {
                TaskList(tasks.reversed(), isStopping = { false }, stopError = { null }, onStopTask = {})
            }
        }
        rule.onNodeWithTag("task_toggle_run").performClick()
        rule.waitForIdle()
        assertTrue(abs((top("task_row_run") - top("tasks_list")).value) <= 5f)
    }
}
