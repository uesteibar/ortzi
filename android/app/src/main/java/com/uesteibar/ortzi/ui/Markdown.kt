package com.uesteibar.ortzi.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.AlloChatFontFamily
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights

private sealed interface ParsedMarkdownBlock {
    data class Paragraph(val text: AnnotatedString) : ParsedMarkdownBlock
    data class BulletList(val items: List<AnnotatedString>) : ParsedMarkdownBlock
    data class CodeBlock(val code: String) : ParsedMarkdownBlock
}

private const val MARKDOWN_CACHE_LIMIT = 256
private const val INLINE_CACHE_LIMIT = 256

private val parsedMarkdownCache = object : LinkedHashMap<String, List<ParsedMarkdownBlock>>(64, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, List<ParsedMarkdownBlock>>): Boolean =
        size > MARKDOWN_CACHE_LIMIT
}

private data class InlineCacheKey(val text: String, val bgValue: ULong)

private val inlineMarkdownCache = object : LinkedHashMap<InlineCacheKey, AnnotatedString>(64, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<InlineCacheKey, AnnotatedString>): Boolean =
        size > INLINE_CACHE_LIMIT
}

private fun cachedParsedMarkdownBlocks(markdown: String): List<ParsedMarkdownBlock> {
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

/** His own words in a bubble; replies go through [cachedParsedMarkdownBlocks]. */
internal fun cachedInlineMarkdown(
    text: String,
    inlineCodeBg: Color = OrtziColors.Sunk,
): AnnotatedString {
    if (text.isEmpty()) return AnnotatedString("")
    val key = InlineCacheKey(text, inlineCodeBg.value)
    synchronized(inlineMarkdownCache) {
        inlineMarkdownCache[key]?.let { return it }
    }
    val formatted = formatInlineMarkdown(text, inlineCodeBg, markdownLinks = false)
    synchronized(inlineMarkdownCache) {
        inlineMarkdownCache[key] = formatted
    }
    return formatted
}

private fun parseMarkdownBlocks(markdown: String): List<ParsedMarkdownBlock> {
    if (markdown.isEmpty()) return emptyList()
    val normalized = if (markdown.indexOf('\r') >= 0) markdown.replace("\r\n", "\n") else markdown
    val lines = normalized.split('\n')
    val blocks = ArrayList<ParsedMarkdownBlock>(4)
    var i = 0
    while (i < lines.size) {
        val line = lines[i]
        if (line.isBlank()) {
            i++
            continue
        }
        if (line.trimStart().startsWith("```")) {
            val codeLines = ArrayList<String>()
            i++
            while (i < lines.size && !lines[i].trimStart().startsWith("```")) {
                codeLines.add(lines[i])
                i++
            }
            if (i < lines.size) i++ // consume closing fence
            blocks.add(ParsedMarkdownBlock.CodeBlock(codeLines.joinToString("\n")))
            continue
        }
        if (isBulletLine(line)) {
            val items = ArrayList<AnnotatedString>()
            while (i < lines.size && isBulletLine(lines[i])) {
                items.add(formatInlineMarkdown(stripBullet(lines[i]), OrtziColors.Sunk))
                i++
            }
            blocks.add(ParsedMarkdownBlock.BulletList(items))
            continue
        }
        val paraLines = ArrayList<String>()
        while (
            i < lines.size &&
            lines[i].isNotBlank() &&
            !lines[i].trimStart().startsWith("```") &&
            !isBulletLine(lines[i])
        ) {
            paraLines.add(lines[i])
            i++
        }
        blocks.add(
            ParsedMarkdownBlock.Paragraph(
                formatInlineMarkdown(paraLines.joinToString("\n"), OrtziColors.Sunk),
            ),
        )
    }
    return blocks
}

private fun isBulletLine(line: String): Boolean {
    val trimmed = line.trimStart()
    return trimmed.startsWith("- ") || trimmed.startsWith("* ")
}

private fun stripBullet(line: String): String =
    line.trimStart().drop(2)

private val ortziLinkStyles = TextLinkStyles(
    style = SpanStyle(
        color = OrtziColors.Ink,
        textDecoration = TextDecoration.Underline,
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

private val webPage = Regex("^https?://", RegexOption.IGNORE_CASE)

private class MarkdownLink(val labelStart: Int, val labelEnd: Int, val address: String, val end: Int)

/** The index of the bracket that closes the one at [open], or -1. */
private fun closingIndex(text: String, open: Int, opening: Char, closing: Char): Int {
    var depth = 0
    for (idx in open until text.length) {
        if (text[idx] == opening) depth++
        if (text[idx] == closing && --depth == 0) return idx
    }
    return -1
}

/** `[words](address)`, with an optional `<address>` and `"title"`, whose `[` is at [start]. */
private fun matchMarkdownLink(text: String, start: Int): MarkdownLink? {
    val labelEnd = closingIndex(text, start, '[', ']')
    if (labelEnd < 0 || labelEnd + 1 >= text.length || text[labelEnd + 1] != '(') return null
    val close = closingIndex(text, labelEnd + 1, '(', ')')
    if (close < 0) return null
    var address = text.substring(labelEnd + 2, close).trim()
    val title = address.indexOf(" \"")
    if (title > 0 && address.endsWith('"')) address = address.substring(0, title).trim()
    address = address.removeSurrounding("<", ">")
    if (address.isEmpty() || address.any { it.isWhitespace() }) return null
    return MarkdownLink(start + 1, labelEnd, address, close + 1)
}

/**
 * [markdownLinks] draws `[words](address)` as the words that open the address. His own words are
 * not markdown, so they keep it as typed, with the plain address linked.
 */
fun formatInlineMarkdown(
    text: String,
    inlineCodeBg: Color = OrtziColors.Sunk,
    markdownLinks: Boolean = true,
): AnnotatedString = buildAnnotatedString {
    appendInline(text, inlineCodeBg, markdownLinks, inLink = false)
}

private fun AnnotatedString.Builder.appendInline(
    text: String,
    inlineCodeBg: Color,
    markdownLinks: Boolean,
    inLink: Boolean,
) {
    val len = text.length
    var i = 0
    var plainStart = 0

    fun flushPlain(end: Int) {
        if (end > plainStart) {
            append(text, plainStart, end)
        }
    }

    while (i < len) {
        val c = text[i]
        when (c) {
            '[', '!' -> {
                val open = if (c == '!') i + 1 else i
                val link = if (markdownLinks && !inLink && open < len && text[open] == '[') {
                    matchMarkdownLink(text, open)
                } else {
                    null
                }
                if (link != null) {
                    flushPlain(i)
                    val label = text.substring(link.labelStart, link.labelEnd).ifBlank { link.address }
                    // An address that is no web page is dropped, and its words stay.
                    if (webPage.containsMatchIn(link.address)) {
                        withLink(LinkAnnotation.Url(url = link.address, styles = ortziLinkStyles)) {
                            appendInline(label, inlineCodeBg, markdownLinks, inLink = true)
                        }
                    } else {
                        appendInline(label, inlineCodeBg, markdownLinks, inLink)
                    }
                    i = link.end
                    plainStart = i
                } else {
                    i++
                }
            }

            'h' -> {
                val urlEnd = if (inLink) null else matchPlainHttpUrlEnd(text, i)
                if (urlEnd != null) {
                    flushPlain(i)
                    val url = text.substring(i, urlEnd)
                    withLink(LinkAnnotation.Url(url = url, styles = ortziLinkStyles)) {
                        append(url)
                    }
                    i = urlEnd
                    plainStart = i
                } else {
                    i++
                }
            }

            '`' -> {
                val end = text.indexOf('`', i + 1)
                if (end > i + 1) {
                    flushPlain(i)
                    withStyle(
                        SpanStyle(
                            fontFamily = FontFamily.Monospace,
                            fontSize = 14.sp,
                            background = inlineCodeBg,
                        ),
                    ) {
                        append(' ')
                        append(text, i + 1, end)
                        append(' ')
                    }
                    i = end + 1
                    plainStart = i
                } else {
                    i++
                }
            }

            '*' -> {
                if (i + 1 < len && text[i + 1] == '*') {
                    val end = text.indexOf("**", i + 2)
                    if (end > i + 2) {
                        flushPlain(i)
                        withStyle(SpanStyle(fontWeight = OrtziWeights.SemiBold)) {
                            appendInline(text.substring(i + 2, end), inlineCodeBg, markdownLinks, inLink)
                        }
                        i = end + 2
                        plainStart = i
                    } else {
                        i++
                    }
                } else if (i + 1 < len && text[i + 1] != ' ') {
                    val end = text.indexOf('*', i + 1)
                    if (end > i + 1) {
                        flushPlain(i)
                        withStyle(SpanStyle(fontStyle = FontStyle.Italic)) {
                            appendInline(text.substring(i + 1, end), inlineCodeBg, markdownLinks, inLink)
                        }
                        i = end + 1
                        plainStart = i
                    } else {
                        i++
                    }
                } else {
                    i++
                }
            }

            else -> i++
        }
    }
    flushPlain(len)
}

@Composable
fun MarkdownReply(
    markdown: String,
    modifier: Modifier = Modifier,
) {
    val blocks = remember(markdown) { cachedParsedMarkdownBlocks(markdown) }
    SelectionContainer(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            blocks.forEach { block ->
                when (block) {
                    is ParsedMarkdownBlock.Paragraph -> {
                        Text(
                            text = block.text,
                            fontFamily = AlloChatFontFamily,
                            fontSize = 16.sp,
                            lineHeight = 25.sp,
                            color = OrtziColors.Ink,
                        )
                    }

                    is ParsedMarkdownBlock.BulletList -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            block.items.forEach { item ->
                                Row(modifier = Modifier.fillMaxWidth()) {
                                    Box(
                                        modifier = Modifier
                                            .padding(start = 7.dp, top = 11.dp, end = 9.dp),
                                    ) {
                                        Canvas(modifier = Modifier.size(4.dp)) {
                                            drawCircle(color = OrtziColors.Ink3)
                                        }
                                    }
                                    Text(
                                        text = item,
                                        fontFamily = AlloChatFontFamily,
                                        fontSize = 16.sp,
                                        lineHeight = 25.sp,
                                        color = OrtziColors.Ink,
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                            }
                        }
                    }

                    is ParsedMarkdownBlock.CodeBlock -> {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(OrtziColors.Sunk)
                                .horizontalScroll(rememberScrollState())
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                        ) {
                            Text(
                                text = block.code,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 12.5.sp,
                                lineHeight = 20.5.sp,
                                color = OrtziColors.Ink,
                                softWrap = false,
                            )
                        }
                    }
                }
            }
        }
    }
}
