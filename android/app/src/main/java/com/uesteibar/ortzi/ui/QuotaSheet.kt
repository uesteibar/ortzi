package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.hideFromAccessibility
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.QuotaBlock
import uniffi.ortzi_core.QuotaLevel
import uniffi.ortzi_core.QuotaLimit
import uniffi.ortzi_core.QuotaState

private const val TITLE = "Quota"
private const val TITLE_SIZE = 17
private const val NO_READING = "No reading"

/** The most bars in the meter. */
private const val BARS = 6
private const val STROKES = 20

/** A stroke or a bar that is not used. */
private val Off = OrtziColors.Ink.copy(alpha = 0.13f)

private val RowText = OrtziBaseTextStyle.copy(fontSize = 15.sp, lineHeight = 20.sp)
private val StrokesWidth = 118.dp

/** The faces of bots on the line of the provider: half stacked, each with a white edge. */
private val FaceSize = 22.dp
private val FaceOverlap = 4.dp
private val FaceEdge = 1.5.dp

/** Under this the strokes cannot be told apart, and the words take their room. */
private val LeastStrokesWidth = 60.dp
private val LeastNameWidth = 90.dp
private val ColumnGap = 10.dp

/** [plain] when the core gives no colour. */
private fun colourOf(level: QuotaLevel, plain: Color): Color = when (level) {
    QuotaLevel.PLAIN -> plain
    QuotaLevel.MID -> OrtziColors.Mid
    QuotaLevel.TIGHT -> OrtziColors.Bad
}

/** The meter, read aloud. */
private fun said(blocks: List<QuotaBlock>): String = blocks.joinToString(", ", prefix = "Quota. ") { block ->
    val name = listOfNotNull(block.name, block.account).joinToString(" ")
    "$name ${block.used?.let { "$it % used" } ?: NO_READING.lowercase()}"
}

/** One bar for each login, as high as what is used of its tightest limit. It opens the tally. */
@Composable
internal fun QuotaMeter(blocks: List<QuotaBlock>, onClick: () -> Unit) {
    val shown = blocks.take(BARS)
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(48.dp)
            .clip(CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = said(blocks) }
            .testTag("home_quota"),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(2.25.dp)) {
            for (block in shown) {
                key(block.id) { Bar(block.used?.toInt(), block.level, old = block.state is QuotaState.Old) }
            }
        }
    }
}

@Composable
private fun Bar(used: Int?, level: QuotaLevel, old: Boolean) {
    val share by animateFloatAsState(
        targetValue = (used ?: 0) / 100f,
        animationSpec = tween(OrtziMotion.ROW_MS, easing = OrtziMotion.Out),
        label = "quota",
    )
    Canvas(Modifier.size(width = 3.375.dp, height = 18.dp)) {
        val round = CornerRadius(size.width / 2)
        if (used == null) {
            drawCircle(Off, size.width / 2, Offset(size.width / 2, size.height - size.width / 2))
            return@Canvas
        }
        drawRoundRect(Off, cornerRadius = round)
        if (used > 0) {
            // What is used never reads as nothing.
            val height = (share * size.height).coerceAtLeast(size.width)
            val color = colourOf(level, plain = if (old) OrtziColors.Ink4 else OrtziColors.Ink2)
            drawRoundRect(color, Offset(0f, size.height - height), Size(size.width, height), round)
        }
    }
}

/** What is used of the quota of each AI provider. Its heading stays while the rest scrolls. */
@Composable
internal fun QuotaSheet(blocks: List<QuotaBlock>, onOpen: () -> Unit, onDismiss: () -> Unit) {
    LaunchedEffect(Unit) { onOpen() }
    OrtziSheet(onDismiss) {
        QuotaTally(blocks, rememberNowMs(), Modifier.navigationBarsPadding())
    }
}

@Composable
internal fun QuotaTally(blocks: List<QuotaBlock>, nowMs: Long, modifier: Modifier = Modifier) {
    BoxWithConstraints(modifier.fillMaxWidth().padding(horizontal = 20.dp).testTag("quota_sheet")) {
        val columns = columnsFor(blocks, nowMs, maxWidth)
        Column {
            val title = @Composable { modifier: Modifier ->
                Text(
                    text = TITLE,
                    fontSize = TITLE_SIZE.sp,
                    lineHeight = 22.sp,
                    fontWeight = OrtziWeights.SemiBold,
                    modifier = modifier.semantics { heading() },
                )
            }
            if (columns.stacked) title(Modifier)
            Row(verticalAlignment = Alignment.Bottom) {
                if (columns.stacked) Spacer(Modifier.weight(1f)) else title(Modifier.weight(1f))
                if (blocks.any { it.limits.isNotEmpty() }) {
                    for ((word, width) in listOf("used" to columns.used, "resets" to columns.resets)) {
                        Text(
                            text = word,
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink3,
                            textAlign = TextAlign.End,
                            maxLines = 1,
                            modifier = Modifier
                                .padding(start = ColumnGap)
                                .width(width)
                                .clearAndSetSemantics {},
                        )
                    }
                }
            }
            Column(
                Modifier
                    .weight(1f, fill = false)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 20.dp)
                    .testTag("quota_list"),
            ) {
                if (blocks.isEmpty()) {
                    Text("No reading yet.", style = RowText, color = OrtziColors.Ink3, modifier = Modifier.padding(top = 14.dp))
                }
                for (block in blocks) {
                    key(block.id) { Block(block, nowMs, columns) }
                }
            }
        }
    }
}

/** How wide each column is, the same in every row. */
private class Columns(
    val used: Dp,
    val resets: Dp,
    /** Null: there is no room for the strokes. */
    val strokes: Dp?,
    /** The name has a line of its own, and so has the title. */
    val stacked: Boolean,
)

/** With a large font the strokes give way first, then the name moves over the numbers. */
@Composable
private fun columnsFor(blocks: List<QuotaBlock>, nowMs: Long, width: Dp): Columns {
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    fun widest(texts: List<String>, size: Int = 15): Dp = with(density) {
        val style = RowText.copy(fontSize = size.sp, fontWeight = OrtziWeights.Strong)
        (texts.maxOfOrNull { measurer.measure(it, style, softWrap = false).size.width } ?: 0).toDp() + 1.dp
    }
    val limits = blocks.flatMap { it.limits }
    val used = maxOf(widest(listOf("100%")), widest(listOf("used"), 13))
    val times = limits.mapNotNull { limit -> limit.resetsMs?.let { Formatting.formatReset(it, nowMs) } }
    val resets = maxOf(widest(times), widest(listOf("resets"), 13))
    val rest = width - used - resets - ColumnGap * 2
    val strokes = rest - maxOf(LeastNameWidth, widest(limits.map { it.name })) - ColumnGap
    return Columns(
        used = used,
        resets = resets,
        strokes = strokes.takeIf { it >= LeastStrokesWidth }?.coerceAtMost(StrokesWidth),
        // A name can go on in a second line, but not in the middle of a word.
        stacked = rest < maxOf(widest(limits.flatMap { it.name.split(' ') }), widest(listOf(TITLE), TITLE_SIZE)),
    )
}

private fun noteOf(block: QuotaBlock, nowMs: Long): String? {
    val state = block.state
    block.note?.let { note ->
        return block.noteUntilMs?.let { "$note until ${Formatting.formatReset(it, nowMs)}" } ?: note
    }
    return when (state) {
        is QuotaState.Live -> null
        is QuotaState.Old -> "read at ${Formatting.formatClock(state.readMs)}"
        is QuotaState.Reading -> "Reading…"
        is QuotaState.None -> NO_READING
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Block(block: QuotaBlock, nowMs: Long, columns: Columns) {
    // The names of the bots that the faces stand for. Null: an account is said in words.
    val bots = block.account?.takeIf { block.faces.isNotEmpty() }
    var named by remember { mutableStateOf(false) }
    Column(Modifier.padding(top = 14.dp).testTag("quota_block_${block.id}")) {
        FlowRow(
            modifier = Modifier.fillMaxWidth().semantics(mergeDescendants = true) { heading() },
        ) {
            // The faces stay with the name, and go under it when there is no room.
            FlowRow(Modifier.align(Alignment.CenterVertically)) {
                Text(
                    text = buildAnnotatedString {
                        withStyle(SpanStyle(fontWeight = OrtziWeights.SemiBold)) { append(block.name) }
                        block.account?.takeIf { bots == null }?.let { account ->
                            withStyle(SpanStyle(color = OrtziColors.Ink3)) { append("  $account") }
                        }
                    },
                    fontSize = 15.5.sp,
                    lineHeight = 26.sp,
                    modifier = Modifier.align(Alignment.CenterVertically).padding(end = ColumnGap),
                )
                if (bots != null) {
                    Faces(
                        block,
                        bots,
                        onClick = { named = !named },
                        Modifier.align(Alignment.CenterVertically).padding(end = ColumnGap),
                    )
                }
            }
            // The note is at the right, also when it has a line of its own: it takes the rest of its
            // line, and asks for all its width before it is broken.
            noteOf(block, nowMs)?.let { note ->
                Box(Modifier.weight(1f).align(Alignment.CenterVertically), contentAlignment = Alignment.CenterEnd) {
                    Text(
                        text = note,
                        fontSize = 14.sp,
                        lineHeight = 26.sp,
                        color = OrtziColors.Ink3,
                        modifier = Modifier.width(IntrinsicSize.Max),
                    )
                }
            }
        }
        if (bots != null && named) {
            Text(
                text = bots,
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.padding(bottom = 3.dp),
            )
        }
        for (limit in block.limits) {
            Limit(limit, old = block.state is QuotaState.Old, nowMs, columns)
        }
    }
}

/**
 * The pictures of the bots of a login, and how many more there are. A press shows their names. The
 * place that takes a touch is 48 dp, as for all that is pressed, and takes no room in the layout.
 */
@Composable
private fun Faces(block: QuotaBlock, names: String, onClick: () -> Unit, modifier: Modifier) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = modifier
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = names }
            .testTag("quota_faces"),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(-FaceOverlap)) {
            for (face in block.faces) {
                BotFace(face, FaceSize, Modifier.testTag("quota_face"), edge = FaceEdge)
            }
        }
        if (block.moreFaces > 0u) {
            Text(
                text = "+${block.moreFaces}",
                fontSize = 13.sp,
                lineHeight = 26.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.padding(start = 5.dp).semantics { hideFromAccessibility() },
            )
        }
    }
}

@Composable
private fun Limit(limit: QuotaLimit, old: Boolean, nowMs: Long, columns: Columns) {
    val time = limit.resetsMs?.let { Formatting.formatReset(it, nowMs) }
    val spoken = "${limit.name}: ${limit.used} % used" + time?.let { ", resets $it" }.orEmpty()
    val name = @Composable { modifier: Modifier ->
        Text(limit.name, style = RowText, color = OrtziColors.Ink2, modifier = modifier)
    }
    Column(
        verticalArrangement = Arrangement.Center,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 32.dp)
            // One stop for TalkBack, which says this in place of the texts in it.
            .semantics(mergeDescendants = true) { contentDescription = spoken }
            .testTag("quota_limit"),
    ) {
        if (columns.stacked) name(Modifier)
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (columns.stacked) Spacer(Modifier.weight(1f)) else name(Modifier.weight(1f))
            columns.strokes?.let {
                Strokes(limit.strokes.toInt(), limit.level, old, Modifier.padding(start = ColumnGap).width(it))
            }
            Number(
                text = "${limit.used}%",
                width = columns.used,
                color = colourOf(limit.level, plain = OrtziColors.Ink),
                weight = if (limit.low) OrtziWeights.Strong else OrtziWeights.Medium,
            )
            Number(
                text = time.orEmpty(),
                width = columns.resets,
                color = if (limit.out) OrtziColors.Ink else OrtziColors.Ink3,
                weight = if (limit.out) OrtziWeights.Strong else OrtziWeights.Regular,
            )
        }
    }
}

@Composable
private fun Number(text: String, width: Dp, color: Color, weight: FontWeight) {
    Text(
        text = text,
        style = RowText,
        color = color,
        fontWeight = weight,
        textAlign = TextAlign.End,
        maxLines = 1,
        modifier = Modifier.padding(start = ColumnGap).width(width),
    )
}

/** Twenty strokes, and one comes on for each 5 % that is used. The core counts them. */
@Composable
private fun Strokes(on: Int, level: QuotaLevel, old: Boolean, modifier: Modifier) {
    Canvas(modifier.height(12.dp)) {
        val stroke = Size(2.5.dp.toPx(), size.height)
        val step = (size.width - stroke.width) / (STROKES - 1)
        val lit = colourOf(level, plain = if (old) OrtziColors.Ink4 else OrtziColors.Ink)
        repeat(STROKES) { i ->
            val color = if (i >= on) Off else lit
            drawRoundRect(color, Offset(i * step, 0f), stroke, CornerRadius(stroke.width / 2))
        }
    }
}
