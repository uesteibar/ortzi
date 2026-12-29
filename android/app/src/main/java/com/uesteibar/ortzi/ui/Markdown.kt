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
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights

private sealed interface MarkdownBlock {
    data class Paragraph(val text: String) : MarkdownBlock
    data class BulletList(val items: List<String>) : MarkdownBlock
    data class CodeBlock(val code: String) : MarkdownBlock
}

private fun parseMarkdownBlocks(markdown: String): List<MarkdownBlock> {
    if (markdown.isEmpty()) return emptyList()
    val lines = markdown.replace("\r\n", "\n").split('\n')
    val blocks = mutableListOf<MarkdownBlock>()
    var i = 0
    while (i < lines.size) {
        val line = lines[i]
        if (line.isBlank()) {
            i++
            continue
        }
        if (line.trimStart().startsWith("```")) {
            val codeLines = mutableListOf<String>()
            i++
            while (i < lines.size && !lines[i].trimStart().startsWith("```")) {
                codeLines.add(lines[i])
                i++
            }
            if (i < lines.size) i++ // consume closing fence
            blocks.add(MarkdownBlock.CodeBlock(codeLines.joinToString("\n")))
            continue
        }
        if (isBulletLine(line)) {
            val items = mutableListOf<String>()
            while (i < lines.size && isBulletLine(lines[i])) {
                items.add(stripBullet(lines[i]))
                i++
            }
            blocks.add(MarkdownBlock.BulletList(items))
            continue
        }
        val paraLines = mutableListOf<String>()
        while (
            i < lines.size &&
            lines[i].isNotBlank() &&
            !lines[i].trimStart().startsWith("```") &&
            !isBulletLine(lines[i])
        ) {
            paraLines.add(lines[i])
            i++
        }
        blocks.add(MarkdownBlock.Paragraph(paraLines.joinToString("\n")))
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

fun formatInlineMarkdown(
    text: String,
    inlineCodeBg: Color = OrtziColors.Sunk,
): AnnotatedString = buildAnnotatedString {
    var i = 0
    while (i < text.length) {
        val urlEnd = matchPlainHttpUrlEnd(text, i)
        when {
            urlEnd != null -> {
                val url = text.substring(i, urlEnd)
                withLink(LinkAnnotation.Url(url = url, styles = ortziLinkStyles)) {
                    append(url)
                }
                i = urlEnd
            }

            text[i] == '`' -> {
                val end = text.indexOf('`', i + 1)
                if (end > i + 1) {
                    withStyle(
                        SpanStyle(
                            fontFamily = FontFamily.Monospace,
                            fontSize = 14.sp,
                            background = inlineCodeBg,
                        ),
                    ) {
                        append(" ")
                        append(text.substring(i + 1, end))
                        append(" ")
                    }
                    i = end + 1
                } else {
                    append(text[i])
                    i++
                }
            }

            text.startsWith("**", i) -> {
                val end = text.indexOf("**", i + 2)
                if (end > i + 2) {
                    withStyle(SpanStyle(fontWeight = OrtziWeights.SemiBold)) {
                        append(text.substring(i + 2, end))
                    }
                    i = end + 2
                } else {
                    append(text[i])
                    i++
                }
            }

            text[i] == '*' && (i + 1 < text.length && text[i + 1] != ' ') -> {
                val end = text.indexOf('*', i + 1)
                if (end > i + 1) {
                    withStyle(SpanStyle(fontStyle = FontStyle.Italic)) {
                        append(text.substring(i + 1, end))
                    }
                    i = end + 1
                } else {
                    append(text[i])
                    i++
                }
            }

            else -> {
                append(text[i])
                i++
            }
        }
    }
}

@Composable
fun MarkdownReply(
    markdown: String,
    modifier: Modifier = Modifier,
) {
    val blocks = remember(markdown) { parseMarkdownBlocks(markdown) }
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        blocks.forEach { block ->
            when (block) {
                is MarkdownBlock.Paragraph -> {
                    Text(
                        text = formatInlineMarkdown(block.text, OrtziColors.Sunk),
                        fontSize = 16.sp,
                        lineHeight = 25.sp,
                        color = OrtziColors.Ink,
                    )
                }

                is MarkdownBlock.BulletList -> {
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
                                    text = formatInlineMarkdown(item, OrtziColors.Sunk),
                                    fontSize = 16.sp,
                                    lineHeight = 25.sp,
                                    color = OrtziColors.Ink,
                                    modifier = Modifier.weight(1f),
                                )
                            }
                        }
                    }
                }

                is MarkdownBlock.CodeBlock -> {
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
