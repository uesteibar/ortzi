package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeRight
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAndroid2Test : Android2Screen() {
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
    fun swipeRight_marksReadSessionAndBotRowUnread() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer366")).fetchSemanticsNodes().isNotEmpty()
        }
        assertEquals(emptyList<String>(), rule.spokenOn("session_s_mer366"))

        // Swipe right on read session MER-366 marks it unread
        rule.onNodeWithTag("session_s_mer366").performTouchInput {
            swipeRight(
                startX = width * 0.18f,
                endX = width * 0.82f,
                durationMillis = 320L,
            )
        }
        rule.waitUntil(5_000) { rule.spokenOn("session_s_mer366") == listOf("Unread") }

        // Swipe right on read bot row Civic marks it unread too
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_civic"))
        assertEquals(emptyList<String>(), rule.spokenOn("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performTouchInput {
            swipeRight(
                startX = width * 0.20f,
                endX = width * 0.90f,
                durationMillis = 320L,
            )
        }
        rule.waitUntil(5_000) { rule.spokenOn("bot_hit_civic") == listOf("Unread") }
    }
}
