package com.uesteibar.ortzi

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextDecoration
import com.uesteibar.ortzi.theme.OrtziWeights
import com.uesteibar.ortzi.ui.MdAlign
import com.uesteibar.ortzi.ui.MdBlock
import com.uesteibar.ortzi.ui.parseMarkdownBlocks
import com.uesteibar.ortzi.ui.tableColumnWidths
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MarkdownBlocksTest {

    private fun parse(vararg lines: String) = parseMarkdownBlocks(lines.joinToString("\n"))

    private fun MdBlock.words(): String = (this as MdBlock.Paragraph).text.text

    private fun links(text: AnnotatedString): List<String> =
        text.getLinkAnnotations(0, text.length).map { (it.item as LinkAnnotation.Url).url }

    private fun parts(text: AnnotatedString, decoration: TextDecoration): List<String> =
        text.spanStyles.filter { it.item.textDecoration == decoration }
            .map { text.text.substring(it.start, it.end) }

    @Test
    fun aTableHasItsColumnsTheirAlignmentAndTheMarksInItsCells() {
        val table = parse(
            "| Host | Load | Notes |",
            "|:-----|-----:|:---:|",
            "| **edge-1** | 0.4 | [runbook](https://example.org/r) |",
            "| `edge-2` | 1.2 | a \\| b |",
        ).single() as MdBlock.Table
        assertEquals(listOf("Host", "Load", "Notes"), table.header.map { it.text })
        assertEquals(listOf(MdAlign.Start, MdAlign.End, MdAlign.Center), table.alignments)
        assertEquals(listOf("edge-1", "0.4", "runbook"), table.rows[0].map { it.text })
        assertEquals(listOf(" edge-2 ", "1.2", "a | b"), table.rows[1].map { it.text })
        assertEquals(OrtziWeights.SemiBold, table.rows[0][0].spanStyles.single().item.fontWeight)
        assertEquals(listOf("https://example.org/r"), links(table.rows[0][2]))
    }

    @Test
    fun aShortRowHasEmptyCells() {
        val table = parse("| a | b |", "|---|---|", "| 1 |").single() as MdBlock.Table
        assertEquals(listOf("1", ""), table.rows.single().map { it.text })
    }

    @Test
    fun headingsDrawWithoutTheirMarks() {
        val blocks = parse("# One", "## Two **bold**", "### Three", "", "words")
        assertEquals(
            listOf(1 to "One", 2 to "Two bold", 3 to "Three"),
            blocks.take(3).map { (it as MdBlock.Heading).level to it.text.text },
        )
        assertEquals("words", blocks[3].words())
    }

    @Test
    fun listsAreNumberedFromWhereTheyStartAndNest() {
        val list = parse(
            "3. first",
            "4. second",
            "   - inner [link](https://example.org/i)",
            "     1. innermost",
            "5. third",
        ).single() as MdBlock.Items
        assertEquals(3, list.start)
        assertEquals(3, list.items.size)
        val second = list.items[1]
        assertEquals("second", second[0].words())
        val inner = second[1] as MdBlock.Items
        assertNull(inner.start)
        assertEquals("inner link", inner.items.single()[0].words())
        assertEquals(1, (inner.items.single()[1] as MdBlock.Items).start)
    }

    @Test
    fun aQuoteHoldsItsOwnBlocks() {
        val quote = parse("> said", ">", "> - this").single() as MdBlock.Quote
        assertEquals("said", quote.blocks[0].words())
        assertEquals("this", (quote.blocks[1] as MdBlock.Items).items.single()[0].words())
    }

    @Test
    fun strikethroughAndRulesDraw() {
        val blocks = parse("keep ~~drop~~ and ~~[gone](https://example.org/g)~~", "", "---", "", "*after*")
        val struck = (blocks[0] as MdBlock.Paragraph).text
        assertEquals("keep drop and gone", struck.text)
        assertEquals(listOf("drop", "gone"), parts(struck, TextDecoration.LineThrough))
        assertEquals(MdBlock.Rule, blocks[1])
        val after = (blocks[2] as MdBlock.Paragraph).text
        assertEquals(FontStyle.Italic, after.spanStyles.single().item.fontStyle)
    }

    @Test
    fun codeIsOnlyTheCode() {
        val code = parse("```sh", "one --flag", "  two **not bold**", "```").single() as MdBlock.Code
        assertEquals("one --flag\n  two **not bold**", code.code)
        val indented = parse("```", "a", "", "```").single() as MdBlock.Code
        assertEquals("a\n", indented.code)
    }

    @Test
    fun rawHtmlShowsAsText() {
        val blocks = parse("<div onclick=\"x()\">", "a <b>word</b>", "</div>")
        assertEquals("<div onclick=\"x()\">\na <b>word</b>\n</div>", blocks.single().words())
    }

    @Test
    fun aHalfWrittenReplyKeepsItsShape() {
        val whole = listOf(
            "Before the table [the log](https://example.org/log).",
            "",
            "| a | b |",
            "|---|---|",
            "| 1 | 2 |",
            "",
            "```",
            "run",
            "```",
        ).joinToString("\n")
        var shapes = emptyList<String>()
        for (end in 0..whole.length) {
            val blocks = parseMarkdownBlocks(whole.substring(0, end))
            // A closing fence that is half there is not code.
            blocks.filterIsInstance<MdBlock.Code>().forEach { assertTrue(it.code, "run".startsWith(it.code)) }
            shapes = blocks.map { it.javaClass.simpleName }
        }
        assertEquals(listOf("Paragraph", "Table", "Code"), shapes)
    }

    @Test
    fun aWideTableKeepsItsWordsAndScrolls() {
        val widths = tableColumnWidths(intArrayOf(40, 90), intArrayOf(60, 900), wrapAt = 200, available = 220)
        assertEquals(listOf(60, 200), widths.toList())
    }

    @Test
    fun aNarrowTableFillsTheRowAndLongTextGetsTheRoomFirst() {
        val widths = tableColumnWidths(intArrayOf(40, 90), intArrayOf(60, 900), wrapAt = 200, available = 360)
        assertEquals(listOf(60, 300), widths.toList())
        val short = tableColumnWidths(intArrayOf(10, 10), intArrayOf(50, 150), wrapAt = 200, available = 400)
        assertEquals(listOf(100, 300), short.toList())
    }
}
