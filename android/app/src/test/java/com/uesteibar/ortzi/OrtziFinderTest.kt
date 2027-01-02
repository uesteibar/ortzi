package com.uesteibar.ortzi

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** The finder with nothing typed. In the fixture two chats need him and two are unread. */
@RunWith(AndroidJUnit4::class)
class OrtziFinderTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun await(tag: String) {
        rule.waitUntil(5_000) { rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun top(text: String) = rule.onNodeWithText(text).fetchSemanticsNode().boundsInRoot.top

    private fun topOfRow(id: String) =
        rule.onNodeWithTag("search_conv_$id").fetchSemanticsNode().boundsInRoot.top

    private fun openSearch() {
        rule.onNodeWithTag("home_search").performClick()
        await("search_conv_c_juno")
    }

    @Test
    fun whatWaitsStandsAboveRecentAndOpensAsTheOtherRowsDo() {
        openSearch()

        val tops = listOf(top("Waiting for you")) +
            listOf("c_juno", "s_mer377", "c_orbit", "s_ortzi_stack").map(::topOfRow) +
            top("Recent") +
            topOfRow("s_mer378")
        assertEquals(tops.sorted(), tops)
        rule.onAllNodes(hasTestTag("search_conv_c_juno")).assertCountEquals(1)

        rule.onNodeWithTag("search_conv_s_ortzi_stack").performClick()
        rule.waitUntil(5_000) { appState().conversation?.id == "s_ortzi_stack" }
    }

    @Test
    fun theGroupIsGoneWithAQueryAndInSightAgainWithoutIt() {
        openSearch()

        rule.onNodeWithTag("search_input").performTextInput("orbit")
        rule.waitForIdle()
        rule.onAllNodes(hasText("Waiting for you")).assertCountEquals(0)

        rule.onNodeWithTag("search_clear").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Waiting for you").assertIsDisplayed()
    }
}
