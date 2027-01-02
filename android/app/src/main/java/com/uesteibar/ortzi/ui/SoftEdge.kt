package com.uesteibar.ortzi.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.isSpecified
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import com.uesteibar.ortzi.theme.OrtziColors

private val WORD = Regex("\\S+")

/**
 * [blocks] with the words of the last [edge] characters lighter: full ink at the oldest, none at the
 * newest. [past]: how many of those characters stand after these blocks.
 */
internal fun softEdge(blocks: List<MdBlock>, edge: Int, past: Int): List<MdBlock> {
    // How far from the newest character the text at hand ends. The texts come newest first.
    var behind = past

    fun soft(text: AnnotatedString, color: Color): AnnotatedString {
        if (behind >= edge) return text
        val drawn = soften(text, color, behind, edge)
        behind += text.length
        return drawn
    }

    fun <T> newestFirst(list: List<T>, of: (T) -> T): List<T> = list.asReversed().map(of).asReversed()

    fun of(blocks: List<MdBlock>, color: Color): List<MdBlock> = newestFirst(blocks) { block ->
        when (block) {
            is MdBlock.Paragraph -> block.copy(text = soft(block.text, color))
            is MdBlock.Heading -> block.copy(text = soft(block.text, color))
            is MdBlock.Items -> block.copy(items = newestFirst(block.items) { of(it, color) })
            is MdBlock.Quote -> block.copy(blocks = of(block.blocks, OrtziColors.Ink2))
            is MdBlock.Callout -> block.copy(blocks = of(block.blocks, color))
            // A formula is drawn whole.
            is MdBlock.Formula -> block
            is MdBlock.Code -> block.copy(drawn = soft(block.drawn, OrtziColors.Ink))
            is MdBlock.Table -> {
                val rows = newestFirst(block.rows) { row -> newestFirst(row) { soft(it, color) } }
                block.copy(header = newestFirst(block.header) { soft(it, OrtziColors.Ink2) }, rows = rows)
            }
            MdBlock.Rule -> block
        }
    }

    return of(blocks, OrtziColors.Ink)
}

/** [text], drawn in [color], that ends [behind] characters from the newest one. */
private fun soften(text: AnnotatedString, color: Color, behind: Int, edge: Int): AnnotatedString {
    val keep = (text.length - (edge - behind)).coerceAtLeast(0)
    val links = text.getLinkAnnotations(0, text.length)
    return buildAnnotatedString {
        append(text.text)
        text.spanStyles.forEach { addStyle(it.item, it.start, it.end) }
        for (range in links) {
            val link = range.item as LinkAnnotation.Url
            val style = link.styles?.style
            if (range.end <= keep || style == null) {
                addLink(link, range.start, range.end)
            } else {
                // A link's own colour would cover the edge: its words carry the colour instead.
                addStyle(SpanStyle(color = style.color), range.start, range.end)
                val bare = TextLinkStyles(style = style.copy(color = Color.Unspecified))
                addLink(LinkAnnotation.Url(url = link.url, styles = bare), range.start, range.end)
            }
        }
        for (word in WORD.findAll(text.text.substring(keep))) {
            val from = keep + word.range.first
            val to = keep + word.range.last + 1
            val away = behind + (text.length - to) + (to - from) / 2f
            val own = links.lastOrNull { it.start <= from && it.end >= to }
                ?.let { (it.item as LinkAnnotation.Url).styles?.style?.color }
                ?: text.spanStyles.lastOrNull { it.item.color.isSpecified && it.start <= from && it.end >= to }
                    ?.item?.color
                ?: color
            val ink = if (own.isSpecified) own else color
            addStyle(SpanStyle(color = ink.copy(alpha = (away / edge).coerceAtMost(1f))), from, to)
        }
    }
}
