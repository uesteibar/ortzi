package com.uesteibar.ortzi

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.isSpecified
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** What was said, found by the search: the group, and a result that opens at its message. */
@RunWith(AndroidJUnit4::class)
class OrtziSaidTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val long = "s_long"
    private val site = "s_harbor_pub"

    /** A text with a part marked on it. */
    private val marked = SemanticsMatcher("has a mark") { node ->
        node.config.getOrNull(SemanticsProperties.Text).orEmpty().any { text ->
            text.spanStyles.any { it.item.background.isSpecified && it.item.color.isSpecified }
        }
    }

    private fun search(words: String) {
        rule.onNodeWithTag("home_search").performClick()
        await(hasTestTag("search_input"))
        rule.onNodeWithTag("search_input").performTextInput(words)
    }

    private fun await(matcher: SemanticsMatcher) = rule.waitUntil(10_000) {
        rule.onAllNodes(matcher, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()
    }

    private fun open(words: String, conversationId: String) {
        search(words)
        await(hasTestTag("search_said_$conversationId"))
        rule.onNodeWithTag("search_said_$conversationId").performClick()
        await(marked)
        rule.waitForIdle()
    }

    /** The first mark, where it is on the screen. */
    private fun markOf(node: SemanticsNode): Pair<String, Rect> {
        val layouts = mutableListOf<TextLayoutResult>()
        node.config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        val text = layouts.single().layoutInput.text
        val range = text.spanStyles.first { it.item.background.isSpecified && it.item.color.isSpecified }
        val box = layouts.single().getBoundingBox(range.start)
        return text.text.substring(range.start, range.end) to box.translate(node.positionInRoot)
    }

    private fun expectMarkInSight(says: String, word: String) {
        val inChat = marked and hasAnyAncestor(hasTestTag("transcript_list"))
        val node = rule.onAllNodes(inChat, useUnmergedTree = true).fetchSemanticsNodes().first()
        val text = node.config[SemanticsProperties.Text].single().text
        assertTrue("on \"$text\"", text.contains(says))
        val (mark, box) = markOf(node)
        assertEquals(word, mark)
        val view = rule.onNodeWithTag("transcript_list").fetchSemanticsNode().boundsInRoot
        assertTrue("$box is not in $view", box.top >= view.top && box.bottom <= view.bottom)
        assertTrue("$box is not in $view", box.left >= view.left && box.right <= view.right)
    }

    @Test
    fun theChatsInWhichItWasSaidAreAGroup_thatIsReadWithItsWords() {
        search("heron")
        await(hasTestTag("search_said_$long"))
        await(hasText("In messages"))
        val spoken = rule.onNodeWithTag("search_said_$long").fetchSemanticsNode()
            .config[SemanticsProperties.Text].map { it.text }
        assertEquals(
            listOf(
                "Home server migration log",
                "Sentinel",
                "You: Keep the heron camera on the old disk until spring.",
            ),
            spoken.take(3),
        )
        val quiet = rule.onNodeWithTag("search_said_s_mer90").fetchSemanticsNode()
            .config[SemanticsProperties.Text].map { it.text }
        assertTrue("$quiet", "Archived" in quiet)

        // What was said is asked for a moment after what is known here: nothing matches only then.
        rule.onNodeWithTag("search_clear").performClick()
        rule.onNodeWithTag("search_input").performTextInput("zebra crossing")
        await(hasText("Nothing matches"))
        rule.onAllNodes(hasText("In messages")).assertCountEquals(0)
    }

    @Test
    fun aResultOpensAtItsMessageFarAbove_andTheMarkGoesWithTheChat() {
        open("heron", long)
        expectMarkInSight("Keep the heron camera", "heron")

        // Back goes where it does from any chat that the search opened.
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("chat_up").performClick()
        await(hasTestTag("home_list"))
        rule.runOnUiThread { state().openConversation(long) }
        await(hasTestTag("transcript_list"))
        rule.waitForIdle()
        rule.onAllNodes(marked, useUnmergedTree = true).assertCountEquals(0)
    }

    @Test
    fun inAMessageTallerThanTheScreenTheWordsAreInSight() {
        open("watches heron", long)
        expectMarkInSight("Camera 45 watches", "watches")
    }

    @Test
    fun aMessageOfAnotherBotOpensForItsWords() {
        open("renews", site)
        expectMarkInSight("The domain renews in January.", "renews")
    }

    private fun state(): OrtziState = (rule.activity.application as OrtziApp).ortziState
}
