package com.uesteibar.ortzi.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.DisableSelection
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.AlloChatFontFamily
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay

private const val MARKDOWN_CACHE_LIMIT = 256
private const val INLINE_CACHE_LIMIT = 256

private val parsedMarkdownCache = object : LinkedHashMap<String, List<MdBlock>>(64, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, List<MdBlock>>): Boolean =
        size > MARKDOWN_CACHE_LIMIT
}

private val inlineMarkdownCache = object : LinkedHashMap<String, AnnotatedString>(64, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, AnnotatedString>): Boolean =
        size > INLINE_CACHE_LIMIT
}

private fun cachedReplyBlocks(markdown: String): List<MdBlock> {
    if (markdown.isEmpty()) return emptyList()
    synchronized(parsedMarkdownCache) {
        parsedMarkdownCache[markdown]?.let { return it }
    }
    val parsed = parseMarkdownBlocks(markdown)
    synchronized(parsedMarkdownCache) {
        parsedMarkdownCache[markdown] = parsed
    }
    return parsed
}

/** His own words in a bubble; replies go through [cachedReplyBlocks]. */
internal fun cachedInlineMarkdown(text: String): AnnotatedString {
    if (text.isEmpty()) return AnnotatedString("")
    synchronized(inlineMarkdownCache) {
        inlineMarkdownCache[text]?.let { return it }
    }
    val formatted = formatInlineMarkdown(text)
    synchronized(inlineMarkdownCache) {
        inlineMarkdownCache[text] = formatted
    }
    return formatted
}

/** The soft edge of a reply that comes in, as [softEdge] takes it. */
internal data class SoftEdge(val length: Int, val past: Int)

/**
 * [surface] is what the reply is drawn on: code and the table's fade are told apart from it.
 * [coming] is there while the reply comes in, and [markdown] is then the part that shows.
 */
@Composable
internal fun MarkdownReply(
    markdown: String,
    modifier: Modifier = Modifier,
    surface: Color = OrtziColors.Bg,
    coming: SoftEdge? = null,
) {
    // A part of a reply is shown for a frame: it does not go into the cache of whole replies.
    val parsed = remember(markdown, coming == null) {
        if (coming == null) cachedReplyBlocks(markdown) else parseMarkdownBlocks(markdown)
    }
    val blocks = remember(parsed, coming) {
        if (coming == null) parsed else softEdge(parsed, coming.length, coming.past)
    }
    SelectionContainer(modifier = modifier.fillMaxWidth()) {
        MarkdownBlocks(blocks, surface, OrtziColors.Ink, spacing = 12.dp)
    }
}

private val bodySize = 16.sp
private val bodyLineHeight = 25.sp

@Composable
private fun MarkdownBlocks(blocks: List<MdBlock>, surface: Color, color: Color, spacing: Dp) {
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(spacing),
    ) {
        blocks.forEach { block ->
            when (block) {
                is MdBlock.Paragraph -> BodyText(block.text, color)
                is MdBlock.Heading -> HeadingText(block, color)
                is MdBlock.Items -> ListItems(block, surface, color)
                is MdBlock.Quote -> Quote(block, surface)
                is MdBlock.Callout -> Callout(block, surface, color)
                is MdBlock.Formula -> Box(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 4.dp),
                ) { FormulaView(block.tex, color, 18.sp) }
                is MdBlock.Code -> CodeBlockView(
                    code = block.code,
                    drawn = block.drawn,
                    background = if (surface == OrtziColors.Sunk) OrtziColors.Sunk2 else OrtziColors.Sunk,
                )
                is MdBlock.Table -> TableView(block, surface, color)
                MdBlock.Rule -> Box(
                    Modifier.fillMaxWidth().height(1.dp).background(OrtziColors.Line),
                )
            }
        }
    }
}

@Composable
private fun BodyText(text: AnnotatedString, color: Color, modifier: Modifier = Modifier) {
    val marked = rememberMarked(text)
    Text(
        text = marked.text,
        fontFamily = AlloChatFontFamily,
        fontSize = bodySize,
        lineHeight = bodyLineHeight,
        color = color,
        onTextLayout = marked.onLayout,
        modifier = modifier.then(marked.modifier).offersCopyMessage(),
    )
}

@Composable
private fun HeadingText(heading: MdBlock.Heading, color: Color) {
    val size = when (heading.level) {
        1 -> 20.sp
        2 -> 18.sp
        else -> bodySize
    }
    val marked = rememberMarked(heading.text)
    Text(
        text = marked.text,
        fontFamily = AlloChatFontFamily,
        fontWeight = OrtziWeights.SemiBold,
        fontSize = size,
        lineHeight = size * 1.4f,
        color = color,
        onTextLayout = marked.onLayout,
        modifier = Modifier.semantics { heading() }.then(marked.modifier).offersCopyMessage(),
    )
}

@Composable
private fun ListItems(list: MdBlock.Items, surface: Color, color: Color) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        list.items.forEachIndexed { index, blocks ->
            Row(modifier = Modifier.fillMaxWidth()) {
                val tick = list.ticks.getOrNull(index)
                if (tick != null) {
                    // As tall as a line of text, however large the system draws it.
                    Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(end = 10.dp)) {
                        BodyText(AnnotatedString(" "), color, Modifier.width(0.dp))
                        TaskBox(tick)
                    }
                } else if (list.start == null) {
                    // As tall as a line of text, however large the system draws it.
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier.padding(start = 7.dp, end = 9.dp),
                    ) {
                        BodyText(AnnotatedString(" "), color, Modifier.width(0.dp))
                        Canvas(modifier = Modifier.size(4.dp)) {
                            drawCircle(color = OrtziColors.Ink4)
                        }
                    }
                } else {
                    BodyText(
                        AnnotatedString("${list.start + index}."),
                        OrtziColors.Ink3,
                        Modifier.padding(end = 8.dp).widthIn(min = 16.dp),
                    )
                }
                Box(modifier = Modifier.weight(1f)) {
                    MarkdownBlocks(blocks, surface, color, spacing = 4.dp)
                }
            }
        }
    }
}

/** A task, read only: a box, filled with a tick when it is done. */
@Composable
private fun TaskBox(done: Boolean) {
    val shape = RoundedCornerShape(4.dp)
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(16.dp)
            .clip(shape)
            .then(if (done) Modifier.background(OrtziColors.Ink) else Modifier.border(1.5.dp, OrtziColors.Ink4, shape))
            .semantics { contentDescription = if (done) "Done" else "Not done" },
    ) {
        if (done) OrtziIcon(resId = R.drawable.ic_check, contentDescription = null, size = 12.dp, tint = OrtziColors.Bg)
    }
}

/** `> [!WARNING]`: a bar in ink, the word, and what it says. */
@Composable
private fun Callout(callout: MdBlock.Callout, surface: Color, color: Color) {
    Column(
        verticalArrangement = Arrangement.spacedBy(4.dp),
        modifier = Modifier
            .fillMaxWidth()
            .drawBehind { drawRect(OrtziColors.Ink, size = Size(2.dp.toPx(), size.height)) }
            .padding(start = 14.dp, top = 2.dp, bottom = 2.dp),
    ) {
        Text(
            text = callout.word,
            fontFamily = AlloChatFontFamily,
            fontWeight = OrtziWeights.SemiBold,
            fontSize = 15.sp,
            lineHeight = 21.sp,
            color = color,
            modifier = Modifier.offersCopyMessage(),
        )
        MarkdownBlocks(callout.blocks, surface, color, spacing = 8.dp)
    }
}

@Composable
private fun Quote(quote: MdBlock.Quote, surface: Color) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .drawBehind {
                drawRect(OrtziColors.Line, size = Size(2.dp.toPx(), size.height))
            }
            .padding(start = 14.dp),
    ) {
        MarkdownBlocks(quote.blocks, surface, OrtziColors.Ink2, spacing = 8.dp)
    }
}

internal const val COPY_CODE_LABEL = "Copy code"
internal const val COPIED_LABEL = "Copied"
private const val COPIED_MS = 1500L

/** Puts [code] on the clipboard. False when the system refuses it. */
internal fun copyToClipboard(context: Context, code: String): Boolean = runCatching {
    context.getSystemService(ClipboardManager::class.java)
        .setPrimaryClip(ClipData.newPlainText(null, code))
}.isSuccess

@Composable
internal fun CodeBlockView(
    code: String,
    background: Color = OrtziColors.Sunk,
    copy: ((String) -> Boolean)? = null,
    drawn: AnnotatedString = AnnotatedString(code),
) {
    val context = LocalContext.current
    var copied by remember(code) { mutableStateOf(false) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(COPIED_MS)
            copied = false
        }
    }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(background),
    ) {
        val scroll = rememberScrollState()
        Box(
            contentAlignment = Alignment.CenterStart,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                // A block that fits leaves a drag to the message.
                .horizontalScroll(scroll, enabled = scroll.canScrollForward || scroll.canScrollBackward)
                // The end of a long line can be scrolled clear of the button.
                .padding(start = 14.dp, end = 50.dp, top = 12.dp, bottom = 12.dp),
        ) {
            val marked = rememberMarked(drawn)
            Text(
                text = marked.text,
                fontFamily = FontFamily.Monospace,
                fontSize = 12.5.sp,
                lineHeight = 20.5.sp,
                color = OrtziColors.Ink,
                softWrap = false,
                onTextLayout = marked.onLayout,
                modifier = marked.modifier.offersCopyMessage(),
            )
        }
        DisableSelection {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .size(48.dp)
                    .background(background)
                    // A round press mark: the 48 dp target is square and stays unseen.
                    .clickable(
                        interactionSource = null,
                        indication = ripple(bounded = false, radius = 20.dp),
                        role = Role.Button,
                    ) {
                        copied = copy?.invoke(code) ?: copyToClipboard(context, code)
                    }
                    .semantics { contentDescription = if (copied) COPIED_LABEL else COPY_CODE_LABEL },
            ) {
                // The check comes in a little slower than the copy comes back.
                IconPlace(copied, inMs = { if (it) COPIED_IN_MS else OrtziMotion.QUICK_MS }) { done ->
                    OrtziIcon(
                        resId = if (done) R.drawable.ic_check else R.drawable.ic_copy,
                        contentDescription = null,
                        size = 18.dp,
                        tint = if (done) OrtziColors.Ink else OrtziColors.Ink3,
                    )
                }
            }
        }
    }
}

/** How long the check of a copy takes to come. */
private const val COPIED_IN_MS = 160

/** A column of long words is this many times the text's size before its words wrap. */
private const val COLUMN_WRAP_EMS = 13
private const val COLUMN_WORD_LIMIT = 6
private val tableSize = 15.sp
private val cellGap = 18.dp

/** The columns stay, and a table that does not fit scrolls sideways, with a fade while there is more. */
@Composable
private fun TableView(table: MdBlock.Table, surface: Color, color: Color) {
    BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
        val available = constraints.maxWidth
        val scroll = rememberScrollState()
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .drawWithContent {
                    drawContent()
                    if (scroll.canScrollForward) {
                        val fade = 28.dp.toPx()
                        drawRect(
                            brush = Brush.horizontalGradient(
                                listOf(surface.copy(alpha = 0f), surface),
                                startX = size.width - fade,
                                endX = size.width,
                            ),
                            topLeft = Offset(size.width - fade, 0f),
                            size = Size(fade, size.height),
                        )
                    }
                }
                .horizontalScroll(scroll, enabled = scroll.canScrollForward || scroll.canScrollBackward),
        ) {
            TableGrid(table, color, available)
        }
    }
}

@Composable
private fun TableGrid(table: MdBlock.Table, color: Color, available: Int) {
    val columns = table.header.size
    val rows = listOf(table.header) + table.rows
    // Ems of the text as it is drawn: the system scales a large sp value less than a small one.
    val wrapAt = with(LocalDensity.current) { tableSize.toPx() * COLUMN_WRAP_EMS }.toInt()
    Layout(
        content = {
            rows.forEachIndexed { row, cells ->
                cells.forEachIndexed { column, text ->
                    TableCellView(
                        text = text,
                        header = row == 0,
                        align = table.alignments.getOrElse(column) { MdAlign.Start },
                        lastColumn = column == columns - 1,
                        lastRow = row == rows.lastIndex,
                        color = color,
                    )
                }
            }
        },
    ) { cells, _ ->
        // A column is never narrower than its heading or its longest word.
        val floor = IntArray(columns)
        val natural = IntArray(columns)
        cells.forEachIndexed { index, cell ->
            val column = index % columns
            val widest = cell.maxIntrinsicWidth(Constraints.Infinity)
            val least = if (index < columns) widest else cell.minIntrinsicWidth(Constraints.Infinity)
            floor[column] = maxOf(floor[column], least.coerceAtMost(wrapAt * COLUMN_WORD_LIMIT))
            natural[column] = maxOf(natural[column], widest.coerceAtMost(wrapAt * COLUMN_WORD_LIMIT))
        }
        val widths = tableColumnWidths(floor, natural, wrapAt, available)
        val heights = IntArray(rows.size) { row ->
            (0 until columns).maxOf { column ->
                cells[row * columns + column].maxIntrinsicHeight(widths[column])
            }
        }
        val placed = cells.mapIndexed { index, cell ->
            cell.measure(Constraints.fixed(widths[index % columns], heights[index / columns]))
        }
        layout(widths.sum(), heights.sum()) {
            var y = 0
            for (row in rows.indices) {
                var x = 0
                for (column in 0 until columns) {
                    placed[row * columns + column].place(x, y)
                    x += widths[column]
                }
                y += heights[row]
            }
        }
    }
}

/**
 * The widths of a table's columns in px. A column takes what its words need, and long text wraps at
 * [wrapAt]. Room that is left goes first to the columns that wrap, then to all of them.
 */
internal fun tableColumnWidths(floor: IntArray, natural: IntArray, wrapAt: Int, available: Int): IntArray {
    val widths = IntArray(floor.size) { maxOf(floor[it], minOf(natural[it], wrapAt)) }
    fun share(room: Int, weights: IntArray) {
        val total = weights.sumOf { it.toLong() }
        if (room <= 0 || total == 0L) return
        for (i in widths.indices) widths[i] += (room.toLong() * weights[i] / total).toInt()
    }
    val wanted = IntArray(widths.size) { maxOf(0, natural[it] - widths[it]) }
    share(minOf(available - widths.sum(), wanted.sum()), wanted)
    share(available - widths.sum(), widths.copyOf())
    return widths
}

@Composable
private fun TableCellView(
    text: AnnotatedString,
    header: Boolean,
    align: MdAlign,
    lastColumn: Boolean,
    lastRow: Boolean,
    color: Color,
) {
    Box(
        modifier = Modifier
            .drawBehind {
                if (!lastRow) {
                    val line = 1.dp.toPx()
                    drawRect(OrtziColors.Line, Offset(0f, size.height - line), Size(size.width, line))
                }
            }
            .padding(end = if (lastColumn) 0.dp else cellGap, top = if (header) 2.dp else 8.dp, bottom = 8.dp),
    ) {
        val marked = rememberMarked(text)
        Text(
            text = marked.text,
            fontFamily = AlloChatFontFamily,
            fontWeight = if (header) OrtziWeights.SemiBold else null,
            fontSize = tableSize,
            lineHeight = tableSize * 1.5f,
            color = if (header) OrtziColors.Ink2 else color,
            softWrap = !header,
            textAlign = when (align) {
                MdAlign.Start -> TextAlign.Start
                MdAlign.Center -> TextAlign.Center
                MdAlign.End -> TextAlign.End
            },
            onTextLayout = marked.onLayout,
            modifier = Modifier.fillMaxWidth().then(marked.modifier).offersCopyMessage(),
        )
    }
}
