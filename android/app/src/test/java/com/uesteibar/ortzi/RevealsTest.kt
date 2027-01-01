package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part

private fun reply(markdown: String, streaming: Boolean = true, parts: List<Part> = emptyList()) =
    Item("r", 1L, ItemBody.Reply(markdown, parts, streaming, to = null))

private fun words(letters: Int) = "reply ".repeat(letters / 6 + 1).take(letters)

private class Clocked {
    var ms = 1000L
    val reveals = Reveals { ms }

    fun after(by: Long) {
        ms += by
    }

    /** What is on screen now: the shown letters, and how many of them are on the soft edge. */
    fun see(item: Item, still: Boolean = false): Pair<Int, Int> {
        val reveal = reveals.at(item, still)
        return if (reveal == null) {
            (item.body as ItemBody.Reply).markdown.length to 0
        } else {
            reveal.shown to reveal.shown - reveal.solid
        }
    }
}

class RevealsTest {
    @Test
    fun aBurstShowsAtASteadyPaceAndEndsWithin2s() = with(Clocked()) {
        val item = reply(words(3000))
        reveals.heard(item)

        after(500)
        assertTrue(see(item).first in 750..759)
        after(500)
        assertTrue(see(item).first in 1500..1509)
        after(999)
        assertTrue(see(item).first > 2990)
        after(1)
        assertEquals(3000, see(item).first)
        assertTrue(see(item).second > 0)
        after(239)
        assertTrue(see(item).second > 0)
        after(1)
        assertEquals(3000 to 0, see(item))
    }

    @Test
    fun goesNoSlowerThan240CharactersASecond() = with(Clocked()) {
        val item = reply(words(120))
        reveals.heard(item)

        after(499)
        assertTrue(see(item).first >= 119)
        after(1)
        assertEquals(120, see(item).first)
    }

    @Test
    fun theEdgeIsWhatShowedInTheLast240ms() = with(Clocked()) {
        val item = reply(words(2400))
        reveals.heard(item)

        after(1000)
        // 1200 characters a second.
        assertTrue(see(item).second in 288..294)
    }

    @Test
    fun neverShowsHalfAWord() = with(Clocked()) {
        val text = "Unquestionably extraordinary\nconsiderations, notwithstanding circumstantial evidence."
        val item = reply(text)
        reveals.heard(item)

        repeat(100) {
            val shown = see(item).first
            assertTrue("cut at $shown", shown == text.length || text[shown].isWhitespace())
            after(7)
        }
        assertEquals(text.length, see(item).first)
    }

    @Test
    fun goesOnAtItsPaceWhenTheTurnEnds() = with(Clocked()) {
        reveals.heard(reply(words(3000)))
        val done = reply(words(3000), streaming = false)
        reveals.heard(done)

        after(1000)
        assertTrue(see(done).first < 1600)
        after(1240)
        assertEquals(3000 to 0, see(done))
    }

    @Test
    fun aReplyThatCameAndEndedBeforeItWasDrawnStillComesIn() = with(Clocked()) {
        reveals.heard(Change.ItemAdded(reply("It")))
        reveals.heard(Change.ItemReplaced(reply(words(3000), streaming = false)))

        after(500)
        assertNotNull(reveals.at(reply(words(3000), streaming = false), still = false))
    }

    @Test
    fun takesANewPaceFromWhereItIsWhenMoreTextComes() = with(Clocked()) {
        reveals.heard(reply(words(2400)))
        after(1000)
        val longer = reply(words(5200))
        reveals.heard(longer)

        assertTrue(see(longer).first < 1210)
        after(1000)
        assertTrue(see(longer).first in 3200..3209)
        after(1000)
        assertEquals(5200, see(longer).first)
    }

    @Test
    fun aStreamSlowerThanThePaceIsNotHeldBack() = with(Clocked()) {
        // 160 characters a second.
        for (end in 8..480 step 8) {
            val item = reply(words(end))
            reveals.heard(item)
            after(49)
            assertEquals(end, see(item).first)
            after(1)
        }
    }

    @Test
    fun aReplyThatDoesNotStreamWhenItFirstShowsIsShownAtOnce() = with(Clocked()) {
        val item = reply(words(3000), streaming = false)
        reveals.heard(item)

        assertEquals(3000 to 0, see(item))
    }

    @Test
    fun withReducedMotionEveryReplyShowsAtOnce() = with(Clocked()) {
        val item = reply(words(3000))
        reveals.heard(item)

        assertEquals(3000 to 0, see(item, still = true))
    }

    @Test
    fun whatWasComingInShowsAtOnceAfterTheConversationIsLeft() = with(Clocked()) {
        reveals.heard(reply(words(3000)))
        reveals.clear()
        val done = reply(words(3000), streaming = false)
        reveals.heard(done)

        assertEquals(3000 to 0, see(done))
    }

    @Test
    fun runsOverTheWordsOfAReplyWithFilesAlone() = with(Clocked()) {
        val parts = listOf(
            Part.Markdown(words(1200)),
            Part.Unloaded("f", "Picture from example.com", reason = null, loads = false),
            Part.Markdown(words(1198)),
        )
        val item = reply("${words(1200)}\n\n${words(1198)}", parts = parts)
        reveals.heard(item)

        after(2000)
        assertEquals(2400, reveals.at(item, still = false)?.shown)
    }
}
