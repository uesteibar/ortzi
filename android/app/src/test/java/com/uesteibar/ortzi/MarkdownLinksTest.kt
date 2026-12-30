package com.uesteibar.ortzi

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.font.FontStyle
import com.uesteibar.ortzi.theme.OrtziWeights
import com.uesteibar.ortzi.ui.MdBlock
import com.uesteibar.ortzi.ui.cachedInlineMarkdown
import com.uesteibar.ortzi.ui.parseMarkdownBlocks
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MarkdownLinksTest {

    /** A reply that is one paragraph, as it is drawn. */
    private fun reply(markdown: String): AnnotatedString =
        (parseMarkdownBlocks(markdown).single() as MdBlock.Paragraph).text

    /** Each link as the words that carry it and the address it opens. */
    private fun links(text: AnnotatedString): List<Pair<String, String>> =
        text.getLinkAnnotations(0, text.length).map {
            text.text.substring(it.start, it.end) to (it.item as LinkAnnotation.Url).url
        }

    private fun boldParts(text: AnnotatedString): List<String> =
        text.spanStyles.filter { it.item.fontWeight == OrtziWeights.SemiBold }
            .map { text.text.substring(it.start, it.end) }

    @Test
    fun aMarkdownLinkShowsItsWordsAndOpensItsAddress() {
        val text = reply(
            "See [the setup\nguide](https://example.org/docs/setup), then [the page](<http://example.org/a> \"Title\").",
        )
        assertEquals("See the setup\nguide, then the page.", text.text)
        assertEquals(
            listOf(
                "the setup\nguide" to "https://example.org/docs/setup",
                "the page" to "http://example.org/a",
            ),
            links(text),
        )
    }

    @Test
    fun linksAndAddressesInsideBoldAndItalicAreLinks() {
        val text = reply(
            "**[Review the plan](https://example.org/plan)** and *https://example.org/b* or **see https://example.org/c**",
        )
        assertEquals("Review the plan and https://example.org/b or see https://example.org/c", text.text)
        assertEquals(
            listOf(
                "Review the plan" to "https://example.org/plan",
                "https://example.org/b" to "https://example.org/b",
                "https://example.org/c" to "https://example.org/c",
            ),
            links(text),
        )
        assertEquals(listOf("Review the plan", "see https://example.org/c"), boldParts(text))
    }

    @Test
    fun bracketsInTheWordsAndTheAddressStayWithTheLink() {
        val text = reply(
            "(read [note [1]](https://example.org/wiki/Item_(one))) and [**bold** words](https://example.org/d)",
        )
        assertEquals("(read note [1]) and bold words", text.text)
        assertEquals(
            listOf(
                "note [1]" to "https://example.org/wiki/Item_(one)",
                "bold words" to "https://example.org/d",
            ),
            links(text),
        )
        assertEquals(listOf("bold"), boldParts(text))
    }

    @Test
    fun anAddressAsTheWordsIsOneLink() {
        val text = reply("[https://example.org/shown](https://example.org/real)")
        assertEquals(listOf("https://example.org/shown" to "https://example.org/real"), links(text))
    }

    @Test
    fun anImageIsALinkToIt() {
        val text = reply("![a chart](https://example.org/c.png) ![](https://example.org/d.png)")
        assertEquals("a chart https://example.org/d.png", text.text)
        assertEquals(2, links(text).size)
    }

    @Test
    fun anAddressThatIsNoWebPageIsDroppedAndTheWordsStay() {
        val text = reply(
            "[a file](/tmp/notes.md), [a script](javascript:alert(1)), [a section](#top)",
        )
        assertEquals("a file, a script, a section", text.text)
        assertTrue(links(text).isEmpty())
    }

    @Test
    fun whatIsNotALinkStaysAsWritten() {
        for (written in listOf(
            "an array[0] (first)",
            "[see](the docs)",
            "[unfinished](https",
            "[no address]()",
        )) {
            assertEquals(written, reply(written).text)
        }
        val code = reply("`[a](https://example.org)`")
        assertTrue(links(code).isEmpty())
        assertEquals(" [a](https://example.org) ", code.text)
        assertEquals("[see] (https://example.org/f)", reply("\\[see] (https://example.org/f)").text)
    }

    @Test
    fun hisOwnWordsStayAsTypedWithTheAddressLinked() {
        val text = cachedInlineMarkdown("try [this](https://example.org/e)")
        assertEquals("try [this](https://example.org/e)", text.text)
        assertEquals(listOf("https://example.org/e" to "https://example.org/e"), links(text))
    }

    @Test
    fun hisOwnWordsKeepBoldItalicAndCode() {
        val text = cachedInlineMarkdown("a **bold https://example.org/f** and *soft* `x*y*z`, 2 * 3 * 4")
        assertEquals("a bold https://example.org/f and soft  x*y*z , 2 * 3 * 4", text.text)
        assertEquals(listOf("bold https://example.org/f"), boldParts(text))
        assertEquals(listOf("https://example.org/f"), links(text).map { it.second })
        assertEquals(
            listOf("soft"),
            text.spanStyles.filter { it.item.fontStyle == FontStyle.Italic }.map { text.text.substring(it.start, it.end) },
        )
    }

    @Test
    fun anAddressKeepsItsUnderscoresAndStars() {
        val text = reply("Read https://example.org/src/__init__.py and https://example.org/a*b*c today")
        assertEquals(
            listOf("https://example.org/src/__init__.py", "https://example.org/a*b*c"),
            links(text).map { it.second },
        )
    }
}
