package com.uesteibar.ortzi

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import com.uesteibar.ortzi.ui.TasksTray
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.ortzi_core.Task
import uniffi.ortzi_core.TaskKind

class OrtziTaskRowTest {

    @get:Rule
    val rule = createComposeRule()

    private val command = (1..60).joinToString("\n") { "echo line $it" }
    private val tasks = listOf(
        Task("run", TaskKind.PROCESS, "echo line 1", command, false, 0L, false),
        Task("look", TaskKind.SUBAGENT, "Check the filters", "Check the filters\nReport each one.", true, 0L, true),
    )
    private val stopped = mutableListOf<String>()

    private fun show(tasks: List<Task> = this.tasks) {
        rule.setContent {
            Column(Modifier.height(420.dp)) {
                TasksTray(
                    conversationId = "c",
                    tasks = tasks,
                    dockedToComposer = true,
                    isStopping = { false },
                    stopError = { null },
                    onStopTask = { stopped += it },
                    modifier = Modifier.weight(1f, fill = false),
                )
                Box(Modifier.fillMaxWidth().height(96.dp).testTag("below"))
            }
        }
        rule.onNodeWithTag("tasks_toggle").performClick()
    }

    private fun tapSays(id: String): String? =
        rule.onNodeWithTag("task_toggle_$id").fetchSemanticsNode().config[SemanticsActions.OnClick].label

    private fun shown(tag: String): Boolean =
        rule.onAllNodes(androidx.compose.ui.test.hasTestTag(tag), useUnmergedTree = true)
            .fetchSemanticsNodes().isNotEmpty()

    @Test
    fun aTapOnARowShowsTheWholeTextAndASecondOneHidesIt() {
        show()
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
        // The tall list leaves what is under it on the screen, whole.
        rule.onNodeWithTag("below").assertIsDisplayed().assertHeightIsAtLeast(96.dp)

        rule.onNodeWithTag("task_toggle_run").performScrollTo().performClick()
        assertTrue(!shown("task_detail_run"))
    }

    @Test
    fun stopDoesNotOpenTheRowAndACutGoalSaysSo() {
        show()
        rule.onNodeWithTag("task_stop_look").performClick()
        assertEquals(listOf("look"), stopped)
        assertTrue(!shown("task_detail_look"))

        rule.onNodeWithTag("task_toggle_look").performClick()
        rule.onNodeWithText("The gateway sent only the start").assertIsDisplayed()

        // Closed and opened again, the list starts with every row closed.
        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.onNodeWithTag("tasks_toggle").performClick()
        assertTrue(!shown("task_detail_look"))
    }

    private fun top(tag: String) = rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot().top
    private fun bottom(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot().bottom

    @Test
    fun openingARowBringsItsTextIntoView() {
        show()
        rule.onNodeWithTag("task_toggle_run").performClick()
        // Below the tall text of the first row: in view is only its line, at the bottom edge.
        rule.onNodeWithTag("task_toggle_look").performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue(bottom("task_detail_look") <= bottom("tasks_list") + 1.dp)
        assertTrue(top("task_toggle_look") >= top("tasks_list") - 1.dp)
    }

    @Test
    fun aTextTallerThanTheListStartsAtItsRowAndTheListLeavesRoomAbove() {
        show(tasks.reversed())
        rule.onNodeWithTag("task_toggle_run").performClick()
        rule.waitForIdle()
        assertTrue(abs((top("task_row_run") - top("tasks_list")).value) <= 5f)
        // 420 dp of chat and 96 dp of composer: the tray takes at most 60 % of the rest.
        assertTrue(rule.onNodeWithTag("tasks_tray").getBoundsInRoot().height <= (324 * 0.6f + 1f).dp)
    }
}
