package com.uesteibar.ortzi.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.scaleIn
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziRadii
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Subagent
import uniffi.ortzi_core.SubagentState

/** From this font scale on, a time stands under its words, which take more lines. */
internal const val LARGE_FONT = 1.3f

/** Inside a row. The rows begin that much before the messages, so the signs stand under the text. */
internal val SUBAGENT_PADDING = 10.dp

/** How long the words of an end stay for a screen reader to find. */
private const val NEWS_MS = 10_000L

private val ItemBody.Subagents.runs get() = subagents.any { it.state == SubagentState.RUNNING }

/** Only a group that is over closes into its line. */
private val ItemBody.Subagents.closes get() = line != null && !runs

/**
 * What he has open after a tap on [id]: a row, or the line of a group. With a row open in it, a
 * group that runs counts as opened, so its end does not close it.
 */
internal fun toggledSubagents(open: Set<String>, item: Item, id: String): Set<String> {
    val body = item.body as? ItemBody.Subagents ?: return open
    val next = if (id in open) open - id else open + id
    return when {
        body.closes -> next
        body.subagents.any { it.id in next } -> next + item.id
        else -> next - item.id
    }
}

private fun word(state: SubagentState): String = when (state) {
    SubagentState.RUNNING -> "running"
    SubagentState.FINISHED -> "finished"
    SubagentState.FAILED -> "failed"
    SubagentState.STOPPED -> "stopped"
    SubagentState.ENDED -> "ended"
}

/**
 * The subagents that the bot started at one place: a row for each, and over a group the line into
 * which it closes when the last is over. [open] has the ids of what he has open here, [onToggle]
 * takes one. [onResize] is called right before the height changes: with `true` when a change begins,
 * and with `false` for each frame of a movement.
 */
@Composable
internal fun SubagentsItem(
    itemId: String,
    body: ItemBody.Subagents,
    open: Set<String>,
    onToggle: (String) -> Unit,
    onResize: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val shown = !body.closes || itemId in open
    // Before the layout of the same frame.
    DisposableEffect(body, open) {
        onResize(true)
        onDispose {}
    }
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(body.runs) {
        if (!body.runs) return@LaunchedEffect
        while (true) {
            nowMs = System.currentTimeMillis()
            delay(1_000L)
        }
    }
    Column(modifier = modifier.fillMaxWidth().testTag("subagents_$itemId")) {
        body.line?.let { line ->
            GroupLine(itemId, line, body, shown, onToggle = { onToggle(itemId) })
        }
        Fold(shown, onResize = { onResize(false) }) {
            Column {
                body.subagents.forEach { one ->
                    key(one.id) {
                        SubagentRow(
                            itemId,
                            one,
                            nowMs,
                            one.id in open,
                            onToggle = { onToggle(one.id) },
                            onResize = { onResize(false) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun GroupLine(
    itemId: String,
    line: String,
    body: ItemBody.Subagents,
    shown: Boolean,
    onToggle: () -> Unit,
) {
    val closes = body.closes
    val time = body.tookMs?.let { Formatting.formatElapsed(0L, it) }
    Row(
        modifier = Modifier
            .heightIn(min = 36.dp)
            .clip(RoundedCornerShape(OrtziRadii.R2))
            .then(
                if (closes) {
                    Modifier
                        .clickable(role = Role.Button, onClick = onToggle)
                        .semantics { stateDescription = if (shown) "Expanded" else "Collapsed" }
                } else {
                    Modifier
                },
            )
            .testTag("subagents_line_$itemId")
            .padding(horizontal = SUBAGENT_PADDING),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            text = listOfNotNull(line, time.takeIf { closes }).joinToString(" · "),
            fontSize = 13.5.sp,
            lineHeight = 19.sp,
            color = OrtziColors.Ink3,
            modifier = Modifier.weight(1f, fill = false),
        )
        if (closes) Chevron(shown)
    }
}

/** It points to what it opens: down, or with [opens] at -90 up. */
@Composable
internal fun Chevron(open: Boolean, opens: Float = 90f) {
    val rotation by animateFloatAsState(
        targetValue = if (open) opens else 0f,
        animationSpec = tween(durationMillis = 180, easing = OrtziMotion.Out),
        label = "subagent_chevron",
    )
    OrtziIcon(
        resId = R.drawable.ic_chevron_right,
        contentDescription = null,
        size = 14.dp,
        tint = OrtziColors.Ink3,
        modifier = Modifier.rotate(rotation),
    )
}

/** Opens and closes [content]. With the animations of the system off it does so at once. */
@Composable
internal fun Fold(
    open: Boolean,
    onResize: () -> Unit,
    ms: Int = OrtziMotion.ROW_MS,
    /** It opens as it is first drawn, as a row that comes. */
    opens: Boolean = false,
    content: @Composable () -> Unit,
) {
    var part by remember { mutableFloatStateOf(if (open && !opens) 1f else 0f) }
    val resize by rememberUpdatedState(onResize)
    LaunchedEffect(open) {
        val end = if (open) 1f else 0f
        if (part == end) return@LaunchedEffect
        animate(part, end, animationSpec = tween(ms, easing = OrtziMotion.Out)) { value, _ ->
            resize()
            part = value
        }
    }
    val there by remember { derivedStateOf { part > 0f } }
    if (!there && !open) return
    Box(
        modifier = Modifier
            .clipToBounds()
            .layout { measurable, constraints ->
                val placeable = measurable.measure(constraints)
                layout(placeable.width, (placeable.height * part).roundToInt()) { placeable.place(0, 0) }
            }
            .graphicsLayer { alpha = part },
    ) { content() }
}

@Composable
private fun SubagentRow(
    itemId: String,
    subagent: Subagent,
    nowMs: Long,
    open: Boolean,
    onToggle: () -> Unit,
    onResize: () -> Unit,
) {
    val state = subagent.state
    val end = subagent.endedMs ?: nowMs.takeIf { state == SubagentState.RUNNING }
    val time = end?.let { Formatting.formatElapsed(subagent.startedMs, it) }
    val said = word(state).replaceFirstChar(Char::uppercase)
        .takeIf { state != SubagentState.RUNNING && state != SubagentState.FINISHED }
    val large = LocalDensity.current.fontScale >= LARGE_FONT
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(OrtziRadii.R2))
            .clickable(role = Role.Button, onClick = onToggle)
            .semantics {
                contentDescription = listOfNotNull(subagent.goal, word(state), time).joinToString(", ")
                stateDescription = if (open) "Expanded" else "Collapsed"
            }
            .testTag("subagent_toggle_${subagent.id}")
            .padding(horizontal = SUBAGENT_PADDING, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        StateSign(state)
        val goal = @Composable { modifier: Modifier ->
            Text(
                text = subagent.goal,
                fontSize = 15.5.sp,
                lineHeight = 20.sp,
                maxLines = if (large) 4 else 2,
                overflow = TextOverflow.Ellipsis,
                modifier = modifier.testTag("subagent_goal_${subagent.id}"),
            )
        }
        val took = @Composable {
            Text(
                text = listOfNotNull(said, time).joinToString(" · "),
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                maxLines = if (large) 2 else 1,
                modifier = Modifier.testTag("subagent_time_${subagent.id}"),
            )
        }
        if (large) {
            Column(modifier = Modifier.weight(1f)) {
                goal(Modifier)
                took()
            }
        } else {
            goal(Modifier.weight(1f))
            took()
        }
        Chevron(open)
    }
    Fold(open, onResize, OrtziMotion.FOLD_MS) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = SUBAGENT_PADDING, end = SUBAGENT_PADDING, bottom = 10.dp)
                .clip(RoundedCornerShape(OrtziRadii.R3))
                .background(OrtziColors.Sunk)
                .padding(horizontal = 14.dp, vertical = 12.dp)
                .testTag("subagent_body_${subagent.id}"),
        ) {
            val found = subagent.found
            if (found != null) {
                Said(itemId, found, subagent.parts, margin = 14.dp, surface = OrtziColors.Sunk)
            } else {
                SelectionContainer {
                    Text(
                        text = subagent.task,
                        fontSize = 15.sp,
                        lineHeight = 23.sp,
                        color = OrtziColors.Ink2,
                    )
                }
            }
        }
    }
}

/** The dots while it runs, and then how it ended. The words of the row say it too. */
@Composable
private fun StateSign(state: SubagentState) {
    val running = state == SubagentState.RUNNING
    Box(
        modifier = Modifier.width(21.dp).clearAndSetSemantics {},
        contentAlignment = Alignment.Center,
    ) {
        SignMark(mark = if (running) Mark.WORKING else Mark.NONE)
        AnimatedVisibility(
            visible = !running,
            enter = fadeIn(tween(OrtziMotion.SIGN_MS, easing = OrtziMotion.Out)) +
                scaleIn(tween(OrtziMotion.SIGN_MS, easing = OrtziMotion.Out), initialScale = 0.6f),
            exit = ExitTransition.None,
        ) {
            val (icon, tint) = when (state) {
                SubagentState.FAILED -> R.drawable.ic_x to OrtziColors.Bad
                SubagentState.STOPPED, SubagentState.ENDED -> R.drawable.ic_minus to OrtziColors.Ink3
                else -> R.drawable.ic_check to OrtziColors.Ink2
            }
            OrtziIcon(resId = icon, contentDescription = null, size = 15.dp, tint = tint)
        }
    }
}

/** Says each end once, also of a row that is out of sight. The rows themselves are not live. */
@Composable
internal fun SubagentNews(items: List<Item>, modifier: Modifier = Modifier) {
    var ran by remember { mutableStateOf(emptySet<String>()) }
    var news by remember { mutableStateOf("") }
    LaunchedEffect(items) {
        val all = items.flatMap { (it.body as? ItemBody.Subagents)?.subagents.orEmpty() }
        val over = all.filter { it.state != SubagentState.RUNNING && it.id in ran }
        if (over.isNotEmpty()) news = over.joinToString(". ") { "Subagent ${word(it.state)}: ${it.goal}" }
        ran = all.filter { it.state == SubagentState.RUNNING }.mapTo(mutableSetOf()) { it.id }
    }
    LaunchedEffect(news) {
        delay(NEWS_MS)
        news = ""
    }
    Box(
        modifier = modifier
            .size(1.dp)
            .semantics {
                liveRegion = LiveRegionMode.Polite
                contentDescription = news
            }
            .testTag("subagent_news"),
    )
}
