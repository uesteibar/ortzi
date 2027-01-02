package com.uesteibar.ortzi.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import org.commonmark.ext.gfm.strikethrough.Strikethrough
import org.commonmark.ext.gfm.strikethrough.StrikethroughExtension
import org.commonmark.ext.gfm.tables.TableBlock
import org.commonmark.ext.gfm.tables.TableCell
import org.commonmark.ext.gfm.tables.TableHead
import org.commonmark.ext.gfm.tables.TableRow
import org.commonmark.ext.gfm.tables.TablesExtension
import org.commonmark.ext.task.list.items.TaskListItemMarker
import org.commonmark.ext.task.list.items.TaskListItemsExtension
import org.commonmark.node.BlockQuote
import org.commonmark.node.BulletList
import org.commonmark.node.Code
import org.commonmark.node.Emphasis
import org.commonmark.node.FencedCodeBlock
import org.commonmark.node.HardLineBreak
import org.commonmark.node.Heading
import org.commonmark.node.HtmlInline
import org.commonmark.node.Image
import org.commonmark.node.IndentedCodeBlock
import org.commonmark.node.Link
import org.commonmark.node.ListBlock
import org.commonmark.node.Node
import org.commonmark.node.OrderedList
import org.commonmark.node.Paragraph
import org.commonmark.node.SoftLineBreak
import org.commonmark.node.StrongEmphasis
import org.commonmark.node.Text
import org.commonmark.node.ThematicBreak
import org.commonmark.parser.Parser
import org.commonmark.parser.beta.InlineContentParser
import org.commonmark.parser.beta.InlineContentParserFactory
import org.commonmark.parser.beta.ParsedInline
import org.commonmark.parser.beta.Scanner

internal enum class MdAlign { Start, Center, End }

/** A reply, ready to draw. */
internal sealed interface MdBlock {
    data class Paragraph(val text: AnnotatedString) : MdBlock
    data class Heading(val level: Int, val text: AnnotatedString) : MdBlock

    /**
     * A list. [start] is the first number of a numbered one, and null for bullets. [ticks] says of
     * each item of a task list whether it is done, and is null for any other item.
     */
    data class Items(
        val start: Int?,
        val items: List<List<MdBlock>>,
        val ticks: List<Boolean?> = emptyList(),
    ) : MdBlock
    data class Quote(val blocks: List<MdBlock>) : MdBlock

    /** `> [!WARNING]`: a bar and its [word]. */
    data class Callout(val word: String, val blocks: List<MdBlock>) : MdBlock

    /** A formula on lines of its own. */
    data class Formula(val tex: Tex) : MdBlock
    /** [drawn] is [code] as it shows: lighter at its end while it comes in. */
    data class Code(val code: String, val drawn: AnnotatedString = AnnotatedString(code)) : MdBlock
    data class Table(
        val alignments: List<MdAlign>,
        val header: List<AnnotatedString>,
        val rows: List<List<AnnotatedString>>,
    ) : MdBlock

    data object Rule : MdBlock
}

private val ortziLinkStyles = TextLinkStyles(
    style = SpanStyle(
        color = OrtziColors.Ink,
        textDecoration = TextDecoration.Underline,
    ),
)

/** In a bubble of his. */
private val ownLinkStyles = TextLinkStyles(
    style = SpanStyle(
        color = OrtziColors.Bg,
        textDecoration = TextDecoration.Underline,
    ),
)

/** A link in struck words keeps the line through it. */
private val struckLinkStyles = TextLinkStyles(
    style = SpanStyle(
        color = OrtziColors.Ink,
        textDecoration = TextDecoration.combine(listOf(TextDecoration.Underline, TextDecoration.LineThrough)),
    ),
)

private val trailingLinkPunctuation = setOf('.', ',', ';', ':', '!', '?', '"', '\'', '>', ')', ']', '}')

/**
 * Matches a plain `http://` or `https://` address starting at [start], stripping trailing sentence
 * punctuation while keeping balanced closing delimiters such as Wikipedia-style `_(foo)`.
 */
internal fun matchPlainHttpUrlEnd(text: String, start: Int): Int? {
    val isHttps = text.regionMatches(start, "https://", 0, 8, ignoreCase = false)
    val isHttp = !isHttps && text.regionMatches(start, "http://", 0, 7, ignoreCase = false)
    if (!isHttp && !isHttps) return null
    val schemeLen = if (isHttps) 8 else 7
    if (start > 0 && text[start - 1].isLetterOrDigit()) return null

    var end = start + schemeLen
    while (end < text.length && !text[end].isWhitespace() && text[end] != '<') {
        end++
    }
    while (end > start + schemeLen) {
        val last = text[end - 1]
        if (last !in trailingLinkPunctuation) break
        if (last == ')' && countChar(text, start, end, '(') >= countChar(text, start, end, ')')) break
        if (last == ']' && countChar(text, start, end, '[') >= countChar(text, start, end, ']')) break
        if (last == '}' && countChar(text, start, end, '{') >= countChar(text, start, end, '}')) break
        end--
    }
    return if (end > start + schemeLen) end else null
}

private fun countChar(text: String, start: Int, end: Int, target: Char): Int {
    var count = 0
    for (idx in start until end) {
        if (text[idx] == target) count++
    }
    return count
}

/** The marks that close bold, italic and struck words, which are not the end of an address. */
private val closingMarks = charArrayOf('*', '_', '~')

/**
 * A plain address in a reply. It is read before the marks around it are matched, so the
 * underscores and stars inside it stay part of it.
 */
private object PlainAddresses : InlineContentParserFactory {
    override fun getTriggerCharacters(): Set<Char> = setOf('h')

    override fun create() = InlineContentParser { state ->
        val scanner = state.scanner()
        val before = scanner.peekPreviousCodePoint()
        if (Character.isLetterOrDigit(before)) return@InlineContentParser ParsedInline.none()
        val start = scanner.position()
        val found = StringBuilder()
        var openBrackets = 0
        while (scanner.hasNext()) {
            val c = scanner.peek()
            if (c.isWhitespace() || c == '<' || c == '`') break
            if (c == '[') openBrackets++
            // The bracket that ends the words of a link is not part of the address.
            if (c == ']' && openBrackets-- == 0) break
            found.append(c)
            scanner.next()
        }
        var address = found.toString()
        while (true) {
            val end = matchPlainHttpUrlEnd(address, 0) ?: return@InlineContentParser ParsedInline.none()
            val trimmed = address.substring(0, end).trimEnd(*closingMarks)
            if (trimmed == address) break
            address = trimmed
        }
        scanner.setPosition(start)
        repeat(address.length) { scanner.next() }
        val link = Link(address, null)
        link.appendChild(Text(address))
        ParsedInline.of(link, scanner.position())
    }
}

private val parser: Parser = Parser.builder()
    .extensions(listOf(TablesExtension.create(), StrikethroughExtension.create(), TaskListItemsExtension.create()))
    // Without the HTML block, raw HTML is read as words and shows as text.
    .enabledBlockTypes(
        setOf(
            Heading::class.java,
            ThematicBreak::class.java,
            FencedCodeBlock::class.java,
            IndentedCodeBlock::class.java,
            BlockQuote::class.java,
            ListBlock::class.java,
        ),
    )
    .customInlineContentParserFactory(PlainAddresses)
    .build()

private val webPage = Regex("^https?://", RegexOption.IGNORE_CASE)

internal fun parseMarkdownBlocks(markdown: String): List<MdBlock> =
    blocksOf(parser.parse(markdown))

private fun Node.children(): Sequence<Node> = generateSequence(firstChild) { it.next }

private fun blocksOf(parent: Node): List<MdBlock> = parent.children().mapNotNull(::blockOf).toList()

private fun blockOf(node: Node): MdBlock? = when (node) {
    is Paragraph -> MdBlock.Paragraph(inlineOf(node))
    is Heading -> MdBlock.Heading(node.level, inlineOf(node))
    is BulletList -> MdBlock.Items(null, node.children().map(::blocksOf).toList(), ticksOf(node))
    is OrderedList -> MdBlock.Items(node.markerStartNumber ?: 1, node.children().map(::blocksOf).toList(), ticksOf(node))
    is BlockQuote -> calloutOf(node) ?: MdBlock.Quote(blocksOf(node))
    is FencedCodeBlock -> formulaOf(node) ?: codeOf(node).let { MdBlock.Code(it, codeColour(it, languageOf(node))) }
    is IndentedCodeBlock -> MdBlock.Code(node.literal.removeSuffix("\n"))
    is ThematicBreak -> MdBlock.Rule
    is TableBlock -> tableOf(node)
    else -> null
}

/** What a formula in a line begins with, inside its code: the core writes it (core/src/math.rs). */
internal const val FORMULA = '\uE000'
/** A formula on lines of its own is a fenced block of this language. */
private const val FORMULAS = "math"
private val calloutMark = Regex("^\\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)]\\s*", RegexOption.IGNORE_CASE)

private fun languageOf(node: FencedCodeBlock): String = node.info.orEmpty().trim().substringBefore(' ')

/** A formula that parses, or what the bot wrote when it does not. */
private fun formulaOf(node: FencedCodeBlock): MdBlock? {
    if (languageOf(node) != FORMULAS) return null
    val tex = node.literal.trim()
    return parseTex(tex)?.let { MdBlock.Formula(it) } ?: MdBlock.Paragraph(AnnotatedString("$$$tex$$"))
}

/** Each item of a list: done, not done, or no task. */
private fun ticksOf(list: ListBlock): List<Boolean?> = list.children().map { item ->
    val marker = item.firstChild as? TaskListItemMarker ?: item.firstChild?.firstChild as? TaskListItemMarker
    marker?.isChecked
}.toList()

private fun calloutOf(quote: BlockQuote): MdBlock? {
    val first = quote.firstChild as? Paragraph ?: return null
    val head = StringBuilder()
    val texts = ArrayList<Node>()
    var node = first.firstChild
    while (node is Text) {
        head.append(node.literal)
        texts.add(node)
        node = node.next
    }
    val mark = calloutMark.find(head) ?: return null
    val rest = head.substring(mark.range.last + 1)
    texts.forEach { it.unlink() }
    if (rest.isNotEmpty()) {
        first.prependChild(Text(rest))
    } else if (first.firstChild is SoftLineBreak || first.firstChild is HardLineBreak) {
        first.firstChild.unlink()
    }
    if (first.firstChild == null) first.unlink()
    val word = mark.groupValues[1].lowercase().replaceFirstChar { it.uppercase() }
    return MdBlock.Callout(word, blocksOf(quote))
}

private fun codeOf(node: FencedCodeBlock): String {
    val code = node.literal.removeSuffix("\n")
    if (node.closingFenceLength != null) return code
    // While a reply streams, a closing fence that is half there is not code.
    val last = code.substringAfterLast('\n')
    val halfFence = last.isNotEmpty() && last.all { it.toString() == node.fenceCharacter }
    return if (halfFence) code.substringBeforeLast('\n', "") else code
}

private fun tableOf(table: TableBlock): MdBlock.Table {
    val alignments = ArrayList<MdAlign>()
    var header = emptyList<AnnotatedString>()
    val rows = ArrayList<List<AnnotatedString>>()
    for (section in table.children()) {
        for (row in section.children().filterIsInstance<TableRow>()) {
            val cells = row.children().filterIsInstance<TableCell>().toList()
            if (section is TableHead) {
                header = cells.map(::inlineOf)
                cells.forEach {
                    alignments.add(
                        when (it.alignment) {
                            TableCell.Alignment.CENTER -> MdAlign.Center
                            TableCell.Alignment.RIGHT -> MdAlign.End
                            else -> MdAlign.Start
                        },
                    )
                }
            } else {
                rows.add(cells.map(::inlineOf))
            }
        }
    }
    return MdBlock.Table(alignments, header, rows)
}

private fun inlineOf(node: Node): AnnotatedString = buildAnnotatedString {
    appendChildren(node, inLink = false, struck = false)
}

private fun AnnotatedString.Builder.appendChildren(parent: Node, inLink: Boolean, struck: Boolean) {
    for (node in parent.children()) {
        when (node) {
            is Text -> append(node.literal)
            is SoftLineBreak, is HardLineBreak -> append('\n')
            is Code -> if (node.literal.startsWith(FORMULA)) {
                appendFormula(node.literal.drop(1).trimEnd())
            } else {
                appendCode(node.literal, OrtziColors.Sunk)
            }
            is TaskListItemMarker -> {}
            is HtmlInline -> append(node.literal)
            is Emphasis -> withStyle(SpanStyle(fontStyle = FontStyle.Italic)) {
                appendChildren(node, inLink, struck)
            }
            is StrongEmphasis -> withStyle(SpanStyle(fontWeight = OrtziWeights.SemiBold)) {
                appendChildren(node, inLink, struck)
            }
            is Strikethrough -> withStyle(SpanStyle(textDecoration = TextDecoration.LineThrough)) {
                appendChildren(node, inLink, struck = true)
            }
            is Link -> appendLink(node, node.destination, inLink, struck)
            is Image -> appendLink(node, node.destination, inLink, struck)
            else -> appendChildren(node, inLink, struck)
        }
    }
}

/** Words that open an address. An address that is no web page is dropped, and the words stay. */
private fun AnnotatedString.Builder.appendLink(node: Node, address: String, inLink: Boolean, struck: Boolean) {
    if (address.isEmpty()) {
        // Brackets with no address are not a link, and stay as written.
        append('[')
        appendChildren(node, inLink, struck)
        append("]()")
        return
    }
    val words = buildAnnotatedString { appendChildren(node, inLink = true, struck) }
    val shown = if (words.text.isBlank()) AnnotatedString(address) else words
    if (inLink || !webPage.containsMatchIn(address)) {
        append(shown)
    } else {
        val styles = if (struck) struckLinkStyles else ortziLinkStyles
        withLink(LinkAnnotation.Url(url = address, styles = styles)) { append(shown) }
    }
}

/** A formula in a line, or what the bot wrote when it does not parse here. */
private fun AnnotatedString.Builder.appendFormula(tex: String) {
    val parsed = parseTex(tex)
    if (parsed == null) append("$$tex$") else appendTex(parsed)
}

/**
 * Where a reply that shows at its pace may end, at [at] or before: not inside a formula, which would
 * show as code by halves.
 */
internal fun shownEnd(markdown: String, at: Int): Int {
    if (FORMULA !in markdown && "```$FORMULAS" !in markdown) return at
    for (found in formulaSpans.findAll(markdown)) {
        val start = found.range.first + (found.groups[2]?.value?.length ?: 0)
        if (start >= at) break
        if (at <= found.range.last) return start
    }
    return at
}

private val formulaSpans = Regex("(`+)\uE000[\\s\\S]*?\\1|(^|\n)[ \t]*(`{3,})math\n[\\s\\S]*?\n[ \t]*\\3")

private fun AnnotatedString.Builder.appendCode(code: String, background: Color) {
    withStyle(
        SpanStyle(fontFamily = FontFamily.Monospace, fontSize = 14.sp, background = background),
    ) {
        append(' ')
        append(code)
        append(' ')
    }
}

/**
 * His own words are not a document: `code`, web addresses, **bold** and *italic* are marked up, and
 * the rest stays as typed. The colours are those of an ink bubble.
 */
fun formatInlineMarkdown(text: String): AnnotatedString = buildAnnotatedString { appendOwnWords(text) }

private fun AnnotatedString.Builder.appendOwnWords(text: String) {
    var i = 0
    var plainStart = 0

    /** Appends what is before the mark at [i], then the marked words, and goes on after [end]. */
    fun marked(end: Int, append: () -> Unit) {
        if (i > plainStart) append(text, plainStart, i)
        append()
        i = end
        plainStart = end
    }

    fun styled(style: SpanStyle, mark: String): Boolean {
        val end = text.indexOf(mark, i + mark.length)
        if (end <= i + mark.length) return false
        val words = text.substring(i + mark.length, end)
        marked(end + mark.length) { withStyle(style) { appendOwnWords(words) } }
        return true
    }

    while (i < text.length) {
        val found = when (text[i]) {
            'h' -> matchPlainHttpUrlEnd(text, i)?.let { end ->
                val url = text.substring(i, end)
                marked(end) {
                    withLink(LinkAnnotation.Url(url = url, styles = ownLinkStyles)) { append(url) }
                }
                true
            } ?: false
            '`' -> {
                val end = text.indexOf('`', i + 1)
                if (end > i + 1) {
                    val code = text.substring(i + 1, end)
                    marked(end + 1) { appendCode(code, OrtziColors.OnInkCode) }
                    true
                } else {
                    false
                }
            }
            '*' -> when (text.getOrNull(i + 1)) {
                '*' -> styled(SpanStyle(fontWeight = OrtziWeights.SemiBold), "**")
                ' ', null -> false
                else -> styled(SpanStyle(fontStyle = FontStyle.Italic), "*")
            }
            else -> false
        }
        if (!found) i++
    }
    if (text.length > plainStart) append(text, plainStart, text.length)
}
