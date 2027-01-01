package com.uesteibar.ortzi

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.isSpecified
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.ui.MdBlock
import com.uesteibar.ortzi.ui.parseMarkdownBlocks
import com.uesteibar.ortzi.ui.softEdge
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private fun AnnotatedString.colorAt(word: String): Color {
    val at = text.indexOf(word)
    return spanStyles.lastOrNull { it.item.color.isSpecified && at >= it.start && at < it.end }
        ?.item?.color ?: Color.Unspecified
}

private fun AnnotatedString.inkAt(word: String): Float =
    colorAt(word).let { if (it.isSpecified) it.alpha else 1f }

private fun List<MdBlock>.paragraph(at: Int = 0) = (this[at] as MdBlock.Paragraph).text

class SoftEdgeTest {
    @Test
    fun theNewestWordsAreTheLightestAndTheOldOnesKeepTheirInk() {
        val text = softEdge(parseMarkdownBlocks("one two three four five"), edge = 10, past = 0).paragraph()

        assertEquals(1f, text.inkAt("one"), 0f)
        assertEquals(1f, text.inkAt("two"), 0f)
        assertTrue(text.inkAt("four") > text.inkAt("five"))
        assertEquals(0.2f, text.inkAt("five"), 0.01f)
        assertEquals(0.7f, text.inkAt("four"), 0.01f)
    }

    @Test
    fun runsFromTheEndOverBlocksListsAndCode() {
        val blocks = softEdge(
            parseMarkdownBlocks("first words\n\n- item\n\n```\ncode line\n```"),
            edge = 20,
            past = 0,
        )

        val code = blocks[2] as MdBlock.Code
        val item = (blocks[1] as MdBlock.Items).items[0].paragraph()
        assertEquals("code line", code.code)
        assertTrue(code.drawn.inkAt("line") < code.drawn.inkAt("code"))
        assertTrue(code.drawn.inkAt("code") < item.inkAt("item"))
        assertTrue(item.inkAt("item") < blocks.paragraph().inkAt("words"))
        assertEquals(1f, blocks.paragraph().inkAt("first"), 0f)
    }

    @Test
    fun whatStandsAfterTheseBlocksCounts() {
        val text = softEdge(parseMarkdownBlocks("one two"), edge = 10, past = 10).paragraph()

        assertEquals(1f, text.inkAt("two"), 0f)
    }

    @Test
    fun quotesAndLinksFadeFromTheirOwnColour() {
        val blocks = softEdge(
            parseMarkdownBlocks("> quoted\n\nsee [the page](https://example.com) now"),
            edge = 100,
            past = 0,
        )

        val text = blocks.paragraph(1)
        val quote = (blocks[0] as MdBlock.Quote).blocks.paragraph()
        assertEquals(OrtziColors.Ink.copy(alpha = text.inkAt("page")), text.colorAt("page"))
        assertEquals(OrtziColors.Ink2.copy(alpha = quote.inkAt("quoted")), quote.colorAt("quoted"))
        // The link's own colour would cover that of its words.
        val link = text.getLinkAnnotations(0, text.length).single().item as LinkAnnotation.Url
        assertEquals("https://example.com", link.url)
        assertTrue(link.styles?.style?.color?.isSpecified != true)
    }
}
