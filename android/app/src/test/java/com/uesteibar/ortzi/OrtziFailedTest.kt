package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

/**
 * A turn that failed. In the fixture the turn of a message whose first word is "fail" does, after
 * a part of its reply when the second is "halfway". Which turn gets the line, and its words, are
 * the core's, and are tested there.
 */
@RunWith(AndroidJUnit4::class)
class OrtziFailedTest : AttachMenuScreen() {
    private fun items() = state.conversation?.items.orEmpty()

    /** Sends [text] and gives the id of the line of its failed turn. */
    private fun fail(text: String): String {
        openById(IDLE)
        rule.onNodeWithTag(INPUT).performTextReplacement(text)
        rule.waitForIdle()
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(10_000) {
            items().lastOrNull()?.let { it.body is ItemBody.Failed && rule.shows("failed_toggle_${it.id}") } == true
        }
        return items().last().id
    }

    private fun node(tag: String) = rule.onNodeWithTag(tag, useUnmergedTree = true)

    private fun bounds(tag: String) = node(tag).fetchSemanticsNode().boundsInRoot

    private fun says(tag: String): String = node(tag).fetchSemanticsNode()
        .config.getOrNull(SemanticsProperties.Text).orEmpty().joinToString("") { it.text }

    @Test
    fun theLineStandsWhereTheReplyWouldBe_andAPressShowsWhatTheProviderSaid() {
        val id = fail("fail")

        val line = says("failed_words_$id")
        assertTrue(
            line,
            Regex("Failed · ChatGPT or Codex Subscription has no quota left · resets (\\w+ )?\\d\\d:\\d\\d")
                .matches(line),
        )
        node("failed_toggle_$id").assertIsDisplayed().assertHeightIsAtLeast(48.dp)
        assertTrue("shut at first", !rule.shows("failed_said_$id"))
        val asked = items()[items().lastIndex - 1].id
        assertTrue("under his message", bounds("failed_toggle_$id").top >= bounds("user_bubble_$asked").bottom)
        assertTrue("on the bot's side", bounds("failed_toggle_$id").left < bounds("user_bubble_$asked").left)

        rule.onNodeWithTag("failed_toggle_$id").performClick()
        rule.waitForIdle()

        node("failed_said_$id").assertIsDisplayed()
        assertEquals("HTTP 429: The usage limit has been reached.", says("failed_said_$id"))

        rule.onNodeWithTag("failed_toggle_$id").performClick()
        rule.waitUntil(5_000) { !rule.shows("failed_said_$id") }
    }

    @Test
    fun afterAPartOfAReplyTheLineFollowsThatText() {
        val id = fail("fail halfway")

        val part = items().last { it.body is ItemBody.Reply }
        assertEquals(items()[items().lastIndex - 1].id, part.id)
        rule.onNodeWithTag("failed_toggle_$id").assertIsDisplayed()
        assertTrue(bounds("failed_toggle_$id").top >= bounds("msg_${part.id}").bottom)
    }
}
