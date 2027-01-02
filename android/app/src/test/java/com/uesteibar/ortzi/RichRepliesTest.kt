package com.uesteibar.ortzi

import androidx.compose.ui.text.font.FontWeight
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.ui.MdBlock
import com.uesteibar.ortzi.ui.Plays
import com.uesteibar.ortzi.ui.Tex
import com.uesteibar.ortzi.ui.clock
import com.uesteibar.ortzi.ui.codeColour
import com.uesteibar.ortzi.ui.parseMarkdownBlocks
import com.uesteibar.ortzi.ui.parseTex
import com.uesteibar.ortzi.ui.playsAs
import com.uesteibar.ortzi.ui.shownEnd
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef

/** Task ticks, callouts, formulas and code colour in a reply, and which files play. */
class RichRepliesTest {

    private fun parse(vararg lines: String) = parseMarkdownBlocks(lines.joinToString("\n"))

    @Test
    fun aTaskListSaysOfEachItemWhetherItIsDone() {
        val list = parse("- [x] Find the noisy job", "- [ ] Give it a retry limit", "- plain").single() as MdBlock.Items
        assertEquals(listOf(true, false, null), list.ticks)
        assertEquals("Find the noisy job", (list.items[0].single() as MdBlock.Paragraph).text.text)
    }

    @Test
    fun aCalloutHasItsWordAndItsText() {
        val callout = parse("> [!WARNING]", "> The retry job has no limit.").single() as MdBlock.Callout
        assertEquals("Warning", callout.word)
        assertEquals("The retry job has no limit.", (callout.blocks.single() as MdBlock.Paragraph).text.text)
        assertTrue(parse("> [!OTHER] x").single() is MdBlock.Quote)
    }

    @Test
    fun aFormulaThatTheCoreMarkedIsDrawnAndOneThatDoesNotParseStaysAsWritten() {
        val line = (parse("Rate `\uE000r^2` and `\uE000\\frac{a}{b}` here").single() as MdBlock.Paragraph).text
        assertEquals("Rate r2 and a/b here", line.text)
        val block = parse("```math", "rate = \\frac{24}{102}", "```").single()
        assertTrue(block is MdBlock.Formula)
        val kept = parse("```math", "\\begin{matrix} a \\end{matrix}", "```").single() as MdBlock.Paragraph
        assertEquals("$$\\begin{matrix} a \\end{matrix}$$", kept.text.text)
        val inLine = (parse("Bad `\uE000\\frac{a`").single() as MdBlock.Paragraph).text
        assertEquals("Bad \$\\frac{a\$", inLine.text)
    }

    @Test
    fun theTeXThatThePhoneDrawsAndWhatItDoesNot() {
        val frac = parseTex("\\frac{a+1}{b}") as Tex.Row
        assertTrue(frac.items.single() is Tex.Frac)
        assertTrue(parseTex("\\alpha^2 \\leq \\sqrt[3]{x_1} \\to \\infty") != null)
        assertTrue(parseTex("\\left( \\mathbb{R} \\right) \\text{ per run}") != null)
        assertNull(parseTex("\\unknowncommand"))
        assertNull(parseTex("a & b \\\\ c"))
        assertNull(parseTex("\\frac{a"))
    }

    @Test
    fun aReplyThatShowsAtItsPaceEndsBeforeAFormula() {
        val text = "Rate `\uE000r^2` then\n\n```math\nx\n```\nend"
        assertEquals(5, shownEnd(text, 7))
        assertEquals(12, shownEnd(text, 12))
        assertEquals(18, shownEnd(text, 20))
        assertEquals(text.length, shownEnd(text, text.length))
    }

    @Test
    fun codeIsInWeightAndGreyAndStaysTheCode() {
        val code = "retry:\n  limit: 3   # was: none\n  name: \"job\""
        val drawn = codeColour(code, "yaml")
        assertEquals(code, drawn.text)
        val bold = drawn.spanStyles.filter { it.item.fontWeight == FontWeight.Bold }
            .map { drawn.text.substring(it.start, it.end) }
        assertEquals(listOf("retry", "limit", "name"), bold)
        val grey = drawn.spanStyles.filter { it.item.color == OrtziColors.Ink2 }
            .map { drawn.text.substring(it.start, it.end) }
        assertEquals(listOf("3", "\"job\""), grey)
        val comments = drawn.spanStyles.filter { it.item.color == OrtziColors.Ink3 }
            .map { drawn.text.substring(it.start, it.end) }
        assertEquals(listOf("# was: none"), comments)
    }

    private fun file(name: String, gone: String? = null) =
        FileRef("f", name, "", FileKind.FILE, 10u, null, true, gone)

    @Test
    fun aVideoOrASoundPlaysAndAnyOtherFileIsAChip() {
        assertEquals(Plays.VIDEO, playsAs(file("board-run.mp4")))
        assertEquals(Plays.SOUND, playsAs(file("summary.ogg")))
        assertEquals(Plays.SOUND, playsAs(file("note.OPUS")))
        assertNull(playsAs(file("board-run.wmv")))
        assertNull(playsAs(file("board-run.mov")))
        assertNull(playsAs(file("summary.ogg", gone = "No longer on the gateway")))
        assertEquals("1:05", clock(65_000))
    }
}
