package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeRight
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAndroid2Test {

    @get:Rule
    val rule = createDemoComposeRule()

    @Test
    fun search_queryFiltersOpensConversationShowsNewSessionRowAndBackCloses() {
        // Open search from Home top bar
        rule.onNodeWithTag("home_search").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("search_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        // Close IME if open so the full empty-query list is visible. "Recent" holds the five
        // sessions active last, the latest first, above the bot chats
        Espresso.closeSoftKeyboard()
        rule.onNodeWithText("Recent").assertIsDisplayed()
        val tops = listOf("s_mer378", "s_ortzi_audit", "s_mer377", "s_gift", "s_ortzi_stack")
            .map { rule.onNodeWithTag("search_conv_$it").fetchSemanticsNode().boundsInRoot.top }
        assertEquals(tops.sorted(), tops)
        rule.onNodeWithTag("search_list").performScrollToNode(hasText("Bot chats"))
        val botChatsTop = rule.onNodeWithText("Bot chats").fetchSemanticsNode().boundsInRoot.top
        val lastRecent = rule.onNodeWithTag("search_conv_s_ortzi_stack").fetchSemanticsNode()
        assertTrue(lastRecent.boundsInRoot.top < botChatsTop)
        rule.onAllNodes(hasText("Sessions")).assertCountEquals(0)

        // System Back closes search
        Espresso.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

        // Re-open search and query a place ("meri"): shows matching sessions AND "New session" row
        rule.onNodeWithTag("home_search").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("search_input")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("search_input").performTextInput("meri")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("search_list").performScrollToNode(hasTestTag("search_new_orbit_p_meridian"))
        rule.onNodeWithText("New session").assertIsDisplayed()
        rule.onNodeWithTag("search_new_orbit_p_meridian").assertIsDisplayed()

        // Filter to "saved": shows MER-378 and More ("Saved searches idea" with reason "Chat"), hides Juno
        rule.onNodeWithTag("search_clear").performClick()
        rule.onNodeWithTag("search_input").performTextInput("saved")
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("search_conv_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("search_conv_c_juno")).assertCountEquals(0)
        rule.onNodeWithText("Saved searches idea").assertIsDisplayed()
        rule.onNodeWithText("Chat").assertIsDisplayed()

        // Tap opens the conversation and expands its bot/project in the tree
        rule.onNodeWithTag("search_conv_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("MER-378 · Saved views: server").assertIsDisplayed()

        // Returning home shows Orbit & Meridian opened
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun draft_everyEntryPointShowsRightPlaceOnChip() {
        // 1. "New session" row inside an open bot -> Orbit (no project)
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("new_session_orbit")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("new_session_orbit").performClick()
        assertDraftPlace("Orbit", null)
        rule.onNodeWithTag("draft_up").performClick()
        waitForHome()

        // 2. "+" on a project header -> Orbit › Meridian
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        assertDraftPlace("Orbit", "Meridian")
        rule.onNodeWithTag("draft_up").performClick()
        waitForHome()

        // 3. "+" in the top bar of a conversation -> same bot and project (Orbit › Meridian)
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_plus")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_plus").performClick()
        assertDraftPlace("Orbit", "Meridian")
        // Back on empty draft returns to the chat, then Up returns home
        rule.onNodeWithTag("draft_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()

        // 4. "+" in the top bar of home -> opens draft directly with most recent place (Orbit › Meridian)
        rule.onNodeWithTag("home_plus").performClick()
        assertDraftPlace("Orbit", "Meridian")
        rule.onNodeWithTag("draft_up").performClick()
        waitForHome()

        // 5. "New session" in the long-press sheet of a bot row -> Juno (no project)
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_juno"))
        rule.onNodeWithTag("bot_hit_juno").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("menu_new_session")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("menu_new_session").performClick()
        assertDraftPlace("Juno", null)
        rule.onNodeWithTag("draft_up").performClick()
        waitForHome()

        // 6. "New session" row of search -> Orbit › Meridian
        rule.onNodeWithTag("home_search").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("search_input")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("search_input").performTextInput("meri")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("search_list").performScrollToNode(hasTestTag("search_new_orbit_p_meridian"))
        rule.onNodeWithTag("search_new_orbit_p_meridian").performClick()
        assertDraftPlace("Orbit", "Meridian")
    }

    @Test
    fun draft_sendInOrbitMeridianCreatesWorkingFirstSessionAndBackGoesHome() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("project_plus_orbit:p_meridian")).fetchSemanticsNodes().isNotEmpty()
        }
        assertEquals(48u, orbitTotal())

        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        assertDraftPlace("Orbit", "Meridian")

        val prompt = "Check the rollout checklist"
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        rule.onNodeWithTag("composer_action").performClick()

        // Opens the new conversation with the sent message (both title and user bubble)
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasText(prompt)).assertCountEquals(2)

        // The reply lasts under three seconds, and a new session is "Working" only while a turn
        // runs. Two queued messages follow it, so a slow way to Home still finds it working.
        val state = (rule.activity.application as OrtziApp).ortziState
        rule.runOnUiThread {
            val id = checkNotNull(state.conversation).id
            for (next in listOf("Then the second list", "Then the third list")) {
                state.updateDraft(id, next)
                state.queueComposer(id)
            }
        }
        rule.waitUntil(5_000) { state.conversation?.queue?.messages?.size == 2 }

        // System Back goes to Home, never back to the empty draft
        Espresso.closeSoftKeyboard()
        Espresso.pressBack()
        waitForHome()
        rule.onAllNodes(hasTestTag("draft_screen")).assertCountEquals(0)

        // One session more, and it is first in Meridian (above MER-377/MER-378) and working
        assertEquals(49u, orbitTotal())
        val newRowNode = rule.onNodeWithText(prompt).fetchSemanticsNode()
        val mer377Node = rule.onNodeWithTag("session_s_mer377").fetchSemanticsNode()
        assertTrue(
            "Expected new session (${newRowNode.boundsInRoot.top}) above MER-377 (${mer377Node.boundsInRoot.top})",
            newRowNode.boundsInRoot.top < mer377Node.boundsInRoot.top,
        )
        // New session row has a Working mark while turn runs
        val newRowTag = newRowNode.config[SemanticsProperties.TestTag]
        val newSessionId = newRowTag.removePrefix("session_")
        assertTrue("Expected session_ tag, got $newRowTag", newRowTag.startsWith("session_"))
        val workingMark = rule.onNodeWithTag("session_mark_$newSessionId", useUnmergedTree = true)
        workingMark.assertIsDisplayed()
        assertEquals(
            listOf("Working"),
            workingMark.fetchSemanticsNode().config[SemanticsProperties.ContentDescription],
        )
    }

    @Test
    fun swipeAndLongPress_archiveAnIdleSessionWithUndoAndRefuseAWorkingOne() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer366")).fetchSemanticsNodes().isNotEmpty()
        }
        assertEquals(48u, orbitTotal())

        // Short slow swipe (< 40% width, starting safely inside 24 dp edge guard) does not archive
        rule.onNodeWithTag("session_s_mer366").performTouchInput {
            swipeLeft(
                startX = width * 0.78f,
                endX = width * 0.58f,
                durationMillis = 450L,
            )
        }
        rule.waitForIdle()
        rule.onNodeWithTag("session_s_mer366").assertIsDisplayed()
        assertEquals(48u, orbitTotal())
        rule.onAllNodes(hasTestTag("home_snackbar")).assertCountEquals(0)

        // A working session is refused: it stays, and the reason has no Undo
        rule.onNodeWithTag("session_s_mer378").performTouchInput {
            swipeLeft(
                startX = width * 0.80f,
                endX = width * 0.20f,
                durationMillis = 320L,
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_mer378").assertIsDisplayed()
        rule.onNodeWithText("Working. Stop it first").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("snackbar_undo")).assertCountEquals(0)

        // Full swipe (> 40% width) archives the idle session
        rule.onNodeWithTag("session_s_mer366").performTouchInput {
            swipeLeft(
                startX = width * 0.82f,
                endX = width * 0.15f,
                durationMillis = 320L,
            )
        }
        // The refusal's snackbar may still be up: the archive's is the one with Undo
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("snackbar_undo")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("session_s_mer366")).assertCountEquals(0)
        assertEquals(47u, orbitTotal())
        rule.onNodeWithText("Archived").assertIsDisplayed()
        rule.onNodeWithTag("snackbar_undo").assertIsDisplayed().performClick()

        // Undo restores the session and the number of "See all" returns to 48
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer366")).fetchSemanticsNodes().isNotEmpty()
        }
        assertSeeAllOfOrbitShows("48")

        // A long press offers three actions on a session row
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("session_s_mer366"))
        rule.onNodeWithTag("session_s_mer366").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("row_menu_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("menu_open").assertIsDisplayed()
        rule.onNodeWithText("Open").assertIsDisplayed()
        rule.onNodeWithTag("menu_unread").assertIsDisplayed()
        rule.onNodeWithText("Mark unread").assertIsDisplayed()
        rule.onNodeWithTag("menu_archive").assertIsDisplayed()
        rule.onNodeWithText("Archive").assertIsDisplayed()

        // Archive works from the sheet
        rule.onNodeWithTag("menu_archive").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("session_s_mer366")).assertCountEquals(0)
        rule.onNodeWithText("Archived").assertIsDisplayed()
        rule.onNodeWithTag("snackbar_undo").assertIsDisplayed()
        assertSeeAllOfOrbitShows("47")
    }

    @Test
    fun swipeRight_marksReadSessionAndBotRowUnread() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer366")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("session_mark_s_mer366"), useUnmergedTree = true).assertCountEquals(0)

        // Swipe right on read session MER-366 marks it unread
        rule.onNodeWithTag("session_s_mer366").performTouchInput {
            swipeRight(
                startX = width * 0.18f,
                endX = width * 0.82f,
                durationMillis = 320L,
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_mark_s_mer366"), useUnmergedTree = true)
                .fetchSemanticsNodes().isNotEmpty()
        }
        val sesMark = rule.onNodeWithTag("session_mark_s_mer366", useUnmergedTree = true)
        assertEquals(
            listOf("Unread reply"),
            sesMark.fetchSemanticsNode().config[SemanticsProperties.ContentDescription],
        )

        // Swipe right on read bot row Civic marks it unread too
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_civic"))
        rule.onAllNodes(hasTestTag("bot_mark_civic"), useUnmergedTree = true).assertCountEquals(0)
        rule.onNodeWithTag("bot_hit_civic").performTouchInput {
            swipeRight(
                startX = width * 0.20f,
                endX = width * 0.90f,
                durationMillis = 320L,
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("bot_mark_civic"), useUnmergedTree = true)
                .fetchSemanticsNodes().isNotEmpty()
        }
        val botMark = rule.onNodeWithTag("bot_mark_civic", useUnmergedTree = true)
        assertEquals(
            listOf("Unread reply"),
            botMark.fetchSemanticsNode().config[SemanticsProperties.ContentDescription],
        )
    }

    private fun assertDraftPlace(botName: String, projectName: String?) {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithContentDescription(DraftPlacePolicy.botAccessibilityLabel(botName))
            .assertIsDisplayed()
        rule.onNodeWithContentDescription(DraftPlacePolicy.projectAccessibilityLabel(projectName))
            .assertIsDisplayed()
    }

    private fun waitForHome() {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun assertSeeAllOfOrbitShows(count: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_orbit"))
        rule.onNode(hasTestTag("see_all_orbit") and hasText(count)).assertIsDisplayed()
    }

    private fun orbitTotal(): UInt {
        val state = (rule.activity.application as OrtziApp).ortziState
        return state.roster!!.bots.first { it.id == "orbit" }.sessions.total
    }
}
