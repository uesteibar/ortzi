package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziRadii
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Step
import uniffi.ortzi_core.StatusLine

/** The key of the status line among the rows of the chat. */
internal const val STATUS_KEY = "status_line"

/** A step that took less says no time. */
private const val SHORT_MS = 1_000L

/** The steps are at most this high, and at most this part of the window. */
private val LIST_HEIGHT = 340.dp
private const val LIST_PART = 0.42f
private val STEP_HEIGHT = 48.dp

/** So many steps show also where the chat has no room for them over the line. */
private const val LEAST_STEPS = 3
private val TEXT_HEIGHT = 240.dp

/** A frame more than the steps take to open. */
private const val UNFOLD_MS = OrtziMotion.ROW_MS + 20L

/** The whole text of a step is open under a name of its own: the id of a step opens its list. */
private fun textOf(step: Step) = "text:${step.id}"

/**
 * The line of a turn that is over comes a moment before its status line goes. The start tells two
 * turns apart whose model numbers its calls anew.
 */
internal fun staysIn(items: List<Item>, status: StatusLine): Boolean {
    val first = status.steps.firstOrNull() ?: return false
    val last = items.lastOrNull { it.body is ItemBody.Worked }?.body as? ItemBody.Worked
    return last?.steps.orEmpty().any { it.id == first.id && it.startedMs == first.startedMs }
}

/** What he has open in the steps of the turns of one chat. Kept there, as rows out of sight are not. */
@Stable
internal class OpenSteps(private val chat: LazyListState) {
    /** A list is open when any of its steps is in here: an older page puts others before them. */
    var ids by mutableStateOf(emptySet<String>())
        private set

    /** Where he scrolled a list to, by its first step. At its end a list is not in here. */
    val places = mutableMapOf<String, Pair<Int, Int>>()

    val viewHeight by derivedStateOf { chat.layoutInfo.viewportSize.height }

    /** Opens the first of [pressed], or closes all of them. */
    fun toggle(pressed: List<String>) {
        val rest = ids - pressed.toSet()
        ids = if (rest.size == ids.size) rest + pressed.first() else rest
    }

    /** What the view holds over the line of [key]. In a short chat the line goes down, so also that. */
    fun room(key: Any, line: Int): Int {
        val info = chat.layoutInfo
        val item = info.visibleItemsInfo.firstOrNull { it.key == key } ?: return 0
        val lowest = info.visibleItemsInfo.first()
        val free = if (lowest.index == 0) lowest.offset.coerceAtLeast(0) else 0
        return info.viewportEndOffset - info.afterContentPadding - item.offset + free - line
    }

    /** The chat keeps the lower end of a row whose height changes. This once it keeps the upper one. */
    fun holdTop(key: Any) {
        val info = chat.layoutInfo
        val item = info.visibleItemsInfo.firstOrNull { it.key == key } ?: return
        if (item.index + 1 < info.totalItemsCount) {
            chat.requestScrollToItem(item.index + 1, -(item.offset + item.size))
        }
    }
}

/** The one status line of a running turn. */
@Composable
internal fun StatusSteps(status: StatusLine, open: OpenSteps, onHold: () -> Unit, modifier: Modifier = Modifier) {
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(status.startedAtMs) {
        while (true) {
            delay(1_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    val large = LocalDensity.current.fontScale >= LARGE_FONT
    Steps(STATUS_KEY, status.steps, nowMs, open, onHold, modifier) { shown, press ->
        val words = if (shown) status.openText else status.text
        Row(
            modifier = Modifier
                .heightIn(min = STEP_HEIGHT)
                .clip(RoundedCornerShape(OrtziRadii.R3))
                .then(press)
                .testTag("status_line")
                .padding(horizontal = SUBAGENT_PADDING),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            SignMark(mark = Mark.WORKING)
            val alpha = remember(words) { Animatable(0f) }
            LaunchedEffect(alpha) {
                alpha.animateTo(1f, tween(OrtziMotion.CHANGE_MS, easing = OrtziMotion.Out))
            }
            val said = @Composable { modifier: Modifier ->
                Words(words, status.command && !shown, 15.sp, modifier.graphicsLayer { this.alpha = alpha.value })
            }
            val time = @Composable {
                // A time that counts would be read again and again.
                Text(
                    text = Formatting.formatElapsed(status.startedAtMs, nowMs),
                    fontSize = 14.sp,
                    lineHeight = 20.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                    modifier = Modifier.clearAndSetSemantics {},
                )
            }
            if (large) {
                Column(modifier = Modifier.weight(1f, fill = false)) {
                    said(Modifier)
                    time()
                }
            } else {
                said(Modifier.weight(1f, fill = false))
                time()
            }
            if (status.steps.isNotEmpty()) Chevron(shown, opens = -90f)
        }
    }
}

/** The small line that stays after a turn. */
@Composable
internal fun WorkedSteps(
    itemId: String,
    body: ItemBody.Worked,
    open: OpenSteps,
    onHold: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Steps(itemId, body.steps, nowMs = 0L, open, onHold, modifier) { shown, press ->
        Row(
            modifier = Modifier
                .heightIn(min = 40.dp)
                .clip(RoundedCornerShape(OrtziRadii.R3))
                .then(press)
                .testTag("worked_$itemId")
                .padding(horizontal = SUBAGENT_PADDING),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = body.line,
                fontSize = 13.5.sp,
                lineHeight = 19.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.weight(1f, fill = false),
            )
            Chevron(shown, opens = -90f)
        }
    }
}

/** A line, and the steps that open over it. [line] takes whether they are open, and the press. */
@Composable
private fun Steps(
    key: String,
    steps: List<Step>,
    nowMs: Long,
    open: OpenSteps,
    onHold: () -> Unit,
    modifier: Modifier,
    line: @Composable (Boolean, Modifier) -> Unit,
) {
    val shown = steps.any { it.id in open.ids }
    val density = LocalDensity.current
    var linePx by remember { mutableIntStateOf(0) }
    // What the view had for the steps when he pressed the line: they go no higher.
    var room by remember { mutableIntStateOf(Int.MAX_VALUE) }
    val block = remember { BringIntoViewRequester() }
    val scope = rememberCoroutineScope()
    // The text of a step opens under it, and it stays under the finger. Before the layout with it.
    var holds by remember { mutableStateOf(false) }
    if (holds) {
        SideEffect {
            open.holdTop(key)
            holds = false
        }
    }
    Column(modifier = modifier.fillMaxWidth().bringIntoViewRequester(block)) {
        if (steps.isNotEmpty()) {
            Fold(shown, onResize = {}) {
                val window = LocalWindowInfo.current.containerSize.height
                val height = with(density) {
                    minOf(LIST_HEIGHT.toPx(), window * LIST_PART, open.viewHeight - linePx.toFloat())
                        .coerceAtMost(maxOf(room.toFloat(), STEP_HEIGHT.toPx() * LEAST_STEPS))
                        .coerceAtLeast(STEP_HEIGHT.toPx())
                        .toDp()
                }
                StepList(steps, nowMs, height, open, block, onResize = { open.holdTop(key) }) { step ->
                    holds = true
                    onHold()
                    open.toggle(listOf(textOf(step)))
                }
            }
        }
        val press = Modifier
            .onSizeChanged { linePx = it.height }
            .clickable(role = Role.Button) {
                open.places.remove(steps.first().id)
                if (!shown) {
                    room = open.room(key, linePx)
                    scope.launch {
                        delay(UNFOLD_MS)
                        block.bringIntoView()
                    }
                }
                open.toggle(steps.map { it.id })
            }
            .semantics { stateDescription = if (shown) "Expanded" else "Collapsed" }
        line(shown, if (steps.isEmpty()) Modifier else press)
    }
}

@Composable
private fun StepList(
    steps: List<Step>,
    nowMs: Long,
    height: Dp,
    open: OpenSteps,
    block: BringIntoViewRequester,
    onResize: () -> Unit,
    onPress: (Step) -> Unit,
) {
    val first = steps.first().id
    // It starts at its end, or where he left it, and follows what comes while he is at the end.
    val list = remember {
        val (index, offset) = open.places[first] ?: (steps.lastIndex to 0)
        LazyListState(index, offset)
    }
    val laidOut = remember { intArrayOf(steps.size) }
    SideEffect {
        if (steps.size == laidOut[0]) return@SideEffect
        if (!list.canScrollForward) list.requestScrollToItem(steps.lastIndex)
        laidOut[0] = steps.size
    }
    LaunchedEffect(first) {
        snapshotFlow {
            (list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset).takeIf { list.canScrollForward }
        }.collect { place ->
            if (place == null) open.places.remove(first) else open.places[first] = place
        }
    }
    LazyColumn(
        state = list,
        modifier = Modifier.fillMaxWidth().heightIn(max = height).testTag("steps_list"),
    ) {
        items(steps, key = { it.id }) { step ->
            StepRow(
                step = step,
                nowMs = if (step.endedMs == null) nowMs else 0L,
                open = textOf(step) in open.ids,
                block = block,
                onResize = onResize,
                onPress = { onPress(step) },
            )
        }
    }
}

private fun took(step: Step, nowMs: Long): String? {
    val from = step.startedMs ?: return null
    val to = step.endedMs ?: nowMs
    return if (to - from < SHORT_MS) null else Formatting.formatElapsed(from, to)
}

@Composable
private fun StepRow(
    step: Step,
    nowMs: Long,
    open: Boolean,
    block: BringIntoViewRequester,
    onResize: () -> Unit,
    onPress: () -> Unit,
) {
    val time = took(step, nowMs)
    val large = LocalDensity.current.fontScale >= LARGE_FONT
    val full = remember { BringIntoViewRequester() }
    var pressed by remember { mutableStateOf(false) }
    // Opened text comes into the view, and the line under the steps does not leave it.
    val still = motionIsOff()
    LaunchedEffect(open) {
        if (open && pressed) {
            withFrameNanos {}
            // Once it has opened.
            if (!still) delay(OrtziMotion.FOLD_MS.toLong())
            full.bringIntoView()
            block.bringIntoView()
        }
    }
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = STEP_HEIGHT)
                .clip(RoundedCornerShape(OrtziRadii.R2))
                .clickable(role = Role.Button) {
                    pressed = true
                    onPress()
                }
                .semantics {
                    // Not the time that counts, as in the line.
                    val ran = if (step.endedMs == null) "running" else time
                    contentDescription =
                        listOfNotNull(step.line, "failed".takeIf { step.failed }, ran).joinToString(", ")
                    stateDescription = if (open) "Expanded" else "Collapsed"
                }
                .testTag("step_${step.id}")
                .padding(horizontal = SUBAGENT_PADDING, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            Box(modifier = Modifier.width(21.dp), contentAlignment = Alignment.Center) {
                if (step.failed) {
                    OrtziIcon(resId = R.drawable.ic_x, contentDescription = null, size = 15.dp, tint = OrtziColors.Ink3)
                }
            }
            val ran = @Composable {
                Text(
                    text = time.orEmpty(),
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                    modifier = Modifier.testTag("step_time_${step.id}"),
                )
            }
            if (large) {
                Column(modifier = Modifier.weight(1f)) {
                    Words(step.line, step.command, 14.5.sp, lines = 2)
                    if (time != null) ran()
                }
            } else {
                Words(step.line, step.command, 14.5.sp, Modifier.weight(1f))
                ran()
            }
        }
        // Each frame of the fold keeps the line under the finger.
        Fold(open, onResize, OrtziMotion.FOLD_MS) {
            Column(
                modifier = Modifier
                    .bringIntoViewRequester(full)
                    .padding(start = SUBAGENT_PADDING, end = SUBAGENT_PADDING, bottom = 8.dp),
            ) {
                SelectionContainer(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = TEXT_HEIGHT)
                        .clip(RoundedCornerShape(OrtziRadii.R2))
                        .background(OrtziColors.Sunk)
                        .testTag("step_text_${step.id}")
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                ) {
                    Text(
                        text = step.text ?: step.line,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 12.5.sp,
                        lineHeight = 20.5.sp,
                        color = OrtziColors.Ink,
                    )
                }
                if (step.textCut) {
                    Text(
                        text = "Only the start is shown",
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        modifier = Modifier.padding(start = 12.dp, top = 4.dp),
                    )
                }
            }
        }
    }
}

/** What a step is about: a command as it is typed, anything else in words. */
@Composable
private fun Words(text: String, command: Boolean, size: TextUnit, modifier: Modifier = Modifier, lines: Int = 1) {
    // Android scales a small text more than a large one, and its line with it. Both have one height.
    val lineHeight = 20.sp
    val height = with(LocalDensity.current) { (size.toPx() * lineHeight.value / size.value).toDp() }
    Text(
        text = text,
        fontSize = if (command) size * 0.9f else size,
        fontFamily = if (command) FontFamily.Monospace else null,
        lineHeight = lineHeight,
        color = OrtziColors.Ink2,
        maxLines = lines,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier.heightIn(min = height).wrapContentHeight(),
    )
}
