package com.uesteibar.ortzi

import androidx.compose.ui.test.SemanticsNodeInteraction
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
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/// The fixture starts with "Shaping" (Orbit) and "Weekend in Lisbon" (Juno) pinned, and with one
/// archived session that is pinned too and shows in "Pinned" once it is restored.
@RunWith(AndroidJUnit4::class)
class OrtziSessionPinTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun exists(tag: String): Boolean =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    private fun await(tag: String) {
        rule.waitUntil(5_000) { exists(tag) }
    }

    private fun awaitGone(tag: String) {
        rule.waitUntil(5_000) { !exists(tag) }
    }

    private fun longPress(tag: String): SemanticsNodeInteraction {
        val node = rule.onNodeWithTag(tag)
        node.performTouchInput { longClick() }
        await("row_menu_sheet")
        return node
    }

    private fun openArchivedFromSearch() {
        rule.onNodeWithTag("home_search").performClick()
        await("search_input")
        rule.onNodeWithTag("search_input").performTextInput("push")
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(ARCHIVED_TITLE)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText(ARCHIVED_TITLE).performClick()
        rule.waitUntil(5_000) { appState().conversation?.id == "s_mer90" }
    }

    @Test
    fun pinnedSection_standsBetweenNeedsYouAndBots_andItsRowOpensTheSession() {
        await("pin_s_trip")
        rule.onNodeWithTag("pin_s_ortzi_shape").assertIsDisplayed()
        val needsYou = rule.onNodeWithText("Needs you").fetchSemanticsNode().boundsInRoot
        val pinned = rule.onNodeWithText("Pinned").fetchSemanticsNode().boundsInRoot
        val bots = rule.onNodeWithText("Bots").fetchSemanticsNode().boundsInRoot
        assertTrue("Pinned stands under Needs you", needsYou.bottom <= pinned.top)
        assertTrue("Pinned stands above the bots", pinned.bottom <= bots.top)

        rule.onNodeWithTag("pin_s_trip").performClick()
        rule.waitUntil(5_000) { appState().conversation?.id == "s_trip" }
    }

    @Test
    fun firstPin_atTheTopOfHome_showsWhereItCanBeSeen() {
        await("pin_s_trip")
        val start = checkNotNull(appState().roster)
        // Nothing needs him, so the bots stand at the top of the list.
        appState().deliverRosterAsCoreForTest(start.copy(needsYou = emptyList(), pinned = emptyList()))
        awaitGone("pin_s_trip")
        rule.onNodeWithText("Bots").assertIsDisplayed()

        appState().deliverRosterAsCoreForTest(start.copy(needsYou = emptyList()))

        await("pin_s_trip")
        rule.onNodeWithText("Pinned").assertIsDisplayed()
    }

    @Test
    fun longPress_unpinsAndPins_andTheSectionGoesWithTheLastPin() {
        await("pin_s_trip")
        longPress("pin_s_trip")
        rule.onNodeWithText("Unpin").performClick()
        awaitGone("pin_s_trip")

        longPress("pin_s_ortzi_shape")
        rule.onNodeWithText("Unpin").performClick()
        awaitGone("pin_s_ortzi_shape")
        rule.onAllNodes(hasText("Pinned")).assertCountEquals(0)

        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        await("session_s_mer366")
        longPress("session_s_mer366")
        rule.onNodeWithText("Pin to top").performClick()
        await("pin_s_mer366")
        // The session stays in its project too, with the pin beside its title.
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("session_s_mer366"))
        assertTrue(exists("session_pin_s_mer366"))
    }

    private fun askForKey() {
        await("composer_input")
        rule.onNodeWithTag("composer_input").performTextInput("ask key")
        rule.onNodeWithContentDescription("Send").performClick()
        await("request_card")
        Espresso.closeSoftKeyboard()
    }

    @Test
    fun pinnedSession_thatWaitsForHim_showsItsCard() {
        await("pin_s_trip")
        rule.onNodeWithTag("pin_s_trip").performClick()
        askForKey()

        rule.onNodeWithTag("chat_up").performClick()
        await("pin_s_trip")
        rule.onNodeWithTag("pin_s_trip").performClick()
        await("request_card")
        rule.onNodeWithTag("secret_input").assertIsDisplayed()
    }

    @Test
    fun archivedSession_onceRestored_showsACard() {
        openArchivedFromSearch()
        await("chat_archived")
        rule.onNodeWithTag("chat_restore").performClick()
        askForKey()
        rule.onNodeWithTag("secret_input").assertIsDisplayed()
    }

    @Test
    fun pinnedRow_swipeArchivesAndUndoBringsItBack() {
        await("pin_s_trip")
        rule.onNodeWithTag("pin_s_trip").performTouchInput {
            swipeLeft(startX = width * 0.82f, endX = width * 0.15f, durationMillis = 320L)
        }
        await("home_snackbar")
        awaitGone("pin_s_trip")
        rule.onNodeWithTag("snackbar_undo").performClick()
        await("pin_s_trip")
    }

    @Test
    fun archivedSession_opensFromSearchWithoutAnInput_andRestoreGivesItBack() {
        openArchivedFromSearch()
        await("chat_archived")
        rule.onNodeWithText("Archived").assertIsDisplayed()
        rule.onNodeWithText("Send a push when a session waits for an answer.").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_box")).assertCountEquals(0)

        rule.onNodeWithTag("chat_restore").performClick()
        await("composer_box")
        rule.onAllNodes(hasTestTag("chat_archived")).assertCountEquals(0)

        rule.onNodeWithTag("chat_up").performClick()
        await("pin_s_mer90")
    }

    @Test
    fun backFromANewSessionStartedInAnArchivedChat_returnsToIt() {
        openArchivedFromSearch()
        await("chat_archived")
        rule.onNodeWithTag("chat_plus").performClick()
        await("draft_screen")

        rule.onNodeWithTag("draft_up").performClick()

        await("chat_archived")
        assertTrue(appState().openConversationId == "s_mer90")
    }

    private companion object {
        const val ARCHIVED_TITLE = "MER-90 · Push notifications"
    }
}
