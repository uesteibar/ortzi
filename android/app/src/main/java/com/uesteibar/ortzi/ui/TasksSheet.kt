package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import uniffi.ortzi_core.Task
import uniffi.ortzi_core.TaskKind

/**
 * The working mark and the count in the chat header, and the sheet with the tasks that it opens.
 * Both are gone with the last task, so that the next one starts closed.
 */
@Composable
internal fun TasksControl(
    conversationId: String,
    tasks: List<Task>,
    isStopping: (String) -> Boolean,
    stopError: (String) -> String?,
    onStopTask: (String) -> Unit,
) {
    if (tasks.isEmpty()) return
    var open by remember(conversationId) { mutableStateOf(false) }
    val label = Formatting.formatRunningTasksLabel(tasks.size)
    Row(
        modifier = Modifier
            .height(48.dp)
            .widthIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button) { open = true }
            .semantics { contentDescription = label }
            .padding(horizontal = 8.dp)
            .testTag("tasks_toggle"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
    ) {
        WorkingSpinner(size = 11.dp)
        Text(
            text = tasks.size.toString(),
            fontSize = 14.sp,
            color = OrtziColors.Ink3,
            maxLines = 1,
            modifier = Modifier.clearAndSetSemantics {},
        )
    }
    if (open) {
        TasksSheet(label, onDismiss = { open = false }) {
            TaskList(tasks, isStopping, stopError, onStopTask, Modifier.weight(1f, fill = false))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TasksSheet(
    title: String,
    onDismiss: () -> Unit,
    content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = OrtziColors.Bg,
        scrimColor = Color(0x4D141414),
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        dragHandle = { SheetDragHandle() },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(start = 8.dp, end = 8.dp, bottom = 12.dp)
                .testTag("tasks_sheet"),
        ) {
            Text(
                text = title,
                fontSize = 13.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = 14.dp, end = 14.dp, bottom = 6.dp).testTag("tasks_title"),
            )
            content()
        }
    }
}

/** One row for each task. It scrolls when the rows and an opened text need more than it has. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun TaskList(
    tasks: List<Task>,
    isStopping: (String) -> Boolean,
    stopError: (String) -> String?,
    onStopTask: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(1_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .testTag("tasks_list"),
    ) {
        tasks.forEachIndexed { index, task ->
            // By task, so that a row stays open when one above it ends.
            key(task.id) {
                if (index > 0) {
                    HorizontalDivider(
                        thickness = 1.dp,
                        color = OrtziColors.Line2,
                        modifier = Modifier.padding(horizontal = 14.dp),
                    )
                }
                TaskRow(task, nowMs, isStopping(task.id), stopError(task.id), onStop = { onStopTask(task.id) })
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TaskRow(task: Task, nowMs: Long, stopping: Boolean, error: String?, onStop: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    val inView = remember { BringIntoViewRequester() }
    // Opened text comes into view. A row taller than the list starts at its line.
    // With animations off on the device, the scroll does not glide.
    LaunchedEffect(open) {
        if (!open) return@LaunchedEffect
        withFrameNanos {} // The text has its size after this frame.
        inView.bringIntoView()
    }
    val full = when (task.kind) {
        TaskKind.PROCESS -> "command"
        TaskKind.SUBAGENT -> "goal"
    }
    val openRotation by animateFloatAsState(
        targetValue = if (open) 90f else 0f,
        animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
        label = "task_chevron_${task.id}",
    )
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .bringIntoViewRequester(inView)
            .testTag("task_row_${task.id}"),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clickable(
                    role = Role.Button,
                    onClickLabel = "${if (open) "Hide" else "Show"} full $full",
                ) { open = !open }
                .semantics {
                    stateDescription = if (open) "Expanded" else "Collapsed"
                }
                .testTag("task_toggle_${task.id}")
                .padding(
                    start = 14.dp,
                    end = if (task.canStop && !stopping) 4.dp else 14.dp,
                    top = 4.dp,
                    bottom = if (error != null) 2.dp else 4.dp,
                ),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            val iconRes = when (task.kind) {
                TaskKind.PROCESS -> R.drawable.ic_terminal
                TaskKind.SUBAGENT -> R.drawable.ic_bot
            }
            val kindLabel = when (task.kind) {
                TaskKind.PROCESS -> "Process"
                TaskKind.SUBAGENT -> "Subagent"
            }
            OrtziIcon(
                resId = iconRes,
                contentDescription = kindLabel,
                size = 15.dp,
                tint = OrtziColors.Ink3,
            )
            Row(
                modifier = Modifier.weight(1f),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = task.title,
                    fontSize = 13.5.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                OrtziIcon(
                    resId = R.drawable.ic_chevron_right,
                    contentDescription = null,
                    size = 14.dp,
                    tint = OrtziColors.Ink3,
                    modifier = Modifier.rotate(openRotation),
                )
            }
            Text(
                text = Formatting.formatElapsed(task.startedMs, nowMs),
                fontSize = 12.5.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
                modifier = Modifier.testTag("task_elapsed_${task.id}"),
            )
            if (task.canStop) {
                if (stopping) {
                    Text(
                        text = "Stopping…",
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        maxLines = 1,
                        modifier = Modifier
                            .padding(start = 2.dp)
                            // Its own node, as the control it takes the place of.
                            .semantics(mergeDescendants = true) {}
                            .testTag("task_stopping_${task.id}"),
                    )
                } else {
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier
                            .height(48.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable(role = Role.Button, onClick = onStop)
                            .padding(horizontal = 10.dp)
                            .semantics {
                                contentDescription = "Stop ${task.title}"
                            }
                            .testTag("task_stop_${task.id}"),
                    ) {
                        Text(
                            text = "Stop",
                            fontSize = 13.5.sp,
                            lineHeight = 18.sp,
                            fontWeight = OrtziWeights.MediumStrong,
                            color = OrtziColors.Ink2,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
        if (error != null) {
            Text(
                text = error,
                fontSize = 12.5.sp,
                lineHeight = 17.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 38.dp, end = 14.dp, bottom = 8.dp)
                    .testTag("task_error_${task.id}"),
            )
        }
        if (open) {
            TaskDetail(task)
        }
    }
}

/** The whole command of a process, or the whole goal of a sub-agent. */
@Composable
private fun TaskDetail(task: Task) {
    Column(modifier = Modifier.padding(start = 38.dp, end = 14.dp, bottom = 8.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(10.dp))
                .background(OrtziColors.Sunk)
                .border(1.dp, OrtziColors.Line2, RoundedCornerShape(10.dp))
                .heightIn(max = 240.dp)
                .testTag("task_detail_${task.id}")
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
        ) {
            SelectionContainer {
                Text(
                    text = task.detail,
                    fontSize = if (task.kind == TaskKind.PROCESS) 12.5.sp else 13.5.sp,
                    lineHeight = 19.sp,
                    fontFamily = if (task.kind == TaskKind.PROCESS) FontFamily.Monospace else null,
                    color = OrtziColors.Ink,
                )
            }
        }
        if (task.detailCut) {
            Text(
                text = "The gateway sent only the start",
                fontSize = 12.5.sp,
                lineHeight = 17.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier
                    .padding(top = 4.dp)
                    .testTag("task_cut_${task.id}"),
            )
        }
    }
}
