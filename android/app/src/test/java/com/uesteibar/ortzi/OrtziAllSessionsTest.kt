package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Roster

/// The short list of an open bot, and "See all". In the fixture Juno has six idle sessions of the
/// last day, Ledger only an old one, and Civic no project and no session.
@RunWith(AndroidJUnit4::class)
class OrtziAllSessionsTest {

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

    private fun top(tag: String): Float =
        rule.onNodeWithTag(tag).fetchSemanticsNode().boundsInRoot.top

    private fun captureShot(fileName: String) {
        val pfd = InstrumentationRegistry.getInstrumentation()
            .uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$fileName")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun openBot(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_$botId"))
        rule.onNodeWithTag("bot_toggle_$botId").performClick()
        // "New session" is the last row, which need not be on the screen.
        rule.waitForIdle()
    }

    /** Holds the row of a bot and takes "See all sessions" from its menu. */
    private fun seeAllFromMenu(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_$botId"))
        rule.onNodeWithTag("bot_hit_$botId").performTouchInput { longClick() }
        await("menu_see_all")
        assertTrue("\"See all sessions\" comes after \"New session\"", top("menu_new_session") < top("menu_see_all"))
        rule.onNodeWithText("See all sessions").performClick()
        await("all_list")
        awaitGone("home_list")
    }

    private fun seeAll(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_$botId"))
        rule.onNodeWithTag("see_all_$botId").performClick()
        await("all_list")
        awaitGone("home_list")
    }

    private fun openInSeeAll(sessionId: String) {
        rule.onNodeWithTag("all_list").performScrollToNode(hasTestTag("session_$sessionId"))
        rule.onNodeWithTag("session_$sessionId").performClick()
        rule.waitUntil(5_000) { appState().conversation?.id == sessionId }
        await("chat_screen")
        awaitGone("all_list")
    }

    private fun place(list: LazyListState): Pair<Int, Int> =
        list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset

    private fun deliver(change: (BotRow) -> BotRow?) {
        val roster: Roster = checkNotNull(appState().roster)
        appState().deliverRosterAsCoreForTest(
            roster.copy(revision = roster.revision + 1u, bots = roster.bots.mapNotNull(change)),
        )
    }

    @Test
    fun openBot_showsItsRecentSessionsByProject_andSeeAll() {
        // Juno alone fits on the screen with all its rows.
        val start = checkNotNull(appState().roster)
        appState().deliverRosterAsCoreForTest(
            start.copy(
                revision = start.revision + 1u,
                needsYou = emptyList(),
                pinned = emptyList(),
                bots = start.bots.filter { it.id == "juno" },
            ),
        )
        awaitGone("bot_row_orbit")
        openBot("juno")

        val rows = listOf(
            "project_row_juno:p_home",
            "session_s_gift",
            "project_row_juno:none",
            "session_s_trains",
            "project_row_juno:p_paperwork",
            "session_s_insurance",
            "see_all_juno",
            "new_session_juno",
        )
        val tops = rows.map { top(it) }
        assertEquals(tops.sorted(), tops)
        // The sixth, and the projects with nothing to show, are only in "See all".
        listOf("session_s_parking", "project_row_juno:p_garden", "project_plus_juno:none")
            .forEach { assertTrue(it, !exists(it)) }
        rule.onNodeWithContentDescription("See all sessions of Juno").assertIsDisplayed()
        rule.onNodeWithTag("see_all_juno").assert(hasText("8"))

        rule.onNodeWithContentDescription("New session in Juno › Home").performClick()
        await("draft_screen")
        rule.onNodeWithContentDescription("Project: Home. Change").assertIsDisplayed()
    }

    @Test
    fun seeAll_showsOnlyWhenASessionOfTheBotIsNotInItsRows() {
        // The one session of Ledger is old, so its rows do not have it.
        openBot("ledger")
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("new_session_ledger"))
        rule.onNodeWithTag("see_all_ledger").assert(hasText("1"))
        assertTrue(top("see_all_ledger") < top("new_session_ledger"))
        assertTrue(!exists("project_row_ledger:p_2026"))

        // Empty projects hold no session, so there is nothing more to see.
        deliver { bot ->
            if (bot.id != "ledger") return@deliver bot
            bot.copy(
                projects = bot.projects.map { it.copy(count = 0u, sessions = emptyList()) },
                sessions = bot.sessions.copy(total = 0u),
            )
        }
        awaitGone("see_all_ledger")
        rule.onNodeWithTag("new_session_ledger").assertIsDisplayed()

        // Nor is there when the rows have every session.
        openBot("juno")
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_juno"))
        deliver { bot ->
            if (bot.id != "juno") return@deliver bot
            bot.copy(sessions = bot.sessions.copy(total = bot.shortList.sumOf { it.sessions.size }.toUInt()))
        }
        awaitGone("see_all_juno")
    }

    @Test
    fun theMenuOfABot_alwaysOpensSeeAll_alsoForABotWithNothing() {
        openBot("civic")
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("new_session_civic"))
        assertTrue(!exists("see_all_civic"))

        seeAllFromMenu("civic")
        rule.onNodeWithText("No sessions yet.").assertIsDisplayed()
        rule.onNodeWithTag("all_plus").assertIsDisplayed()

        // A bot that goes away closes its See all.
        deliver { bot -> bot.takeIf { it.id != "civic" } }
        await("home_list")
        awaitGone("all_sessions")

        seeAllFromMenu("ledger")
        rule.onNodeWithTag("project_row_ledger:p_2026").assertIsDisplayed()
        assertTrue(!exists("all_empty"))
    }

    @Test
    fun backFromAChat_returnsToSeeAllAsItWas_andThenToTheHomeAtItsPlace() {
        openBot("orbit")
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_orbit"))
        val home = place(appState().homeList)
        seeAll("orbit")
        rule.onNodeWithTag("all_filter").assertIsNotFocused()

        rule.onNodeWithTag("all_list").performScrollToNode(hasTestTag("session_s_mer296"))
        val list = place(checkNotNull(appState().allSessions).list)
        assertTrue("Expected a scrolled list", list.first > 0)
        // The header of the project stays while its sessions scroll.
        rule.onNodeWithTag("project_row_orbit:p_meridian").assertIsDisplayed()
        rule.onNodeWithTag("session_s_mer296").performClick()
        await("chat_screen")
        awaitGone("all_list")
        rule.pressBack()
        await("all_list")
        assertEquals(list, place(checkNotNull(appState().allSessions).list))

        rule.onNodeWithTag("all_filter").performTextInput("harbor")
        await("session_s_harbor_bug")
        Espresso.closeSoftKeyboard()
        openInSeeAll("s_harbor_bug")
        // Leaving the app takes nothing away.
        rule.activityRule.scenario.recreate()
        await("chat_screen")
        rule.waitForIdle()
        rule.pressBack()
        await("session_s_harbor_bug")
        rule.onNodeWithTag("all_filter").assert(hasText("harbor"))
        assertTrue(!exists("session_s_mer378"))

        rule.pressBack()
        await("home_list")
        awaitGone("all_sessions")
        assertEquals(home, place(appState().homeList))
    }

    @Test
    fun backFromADraftAndFromAChatStartedInAChat_goesStepByStep() {
        val density = rule.activity.resources.displayMetrics.density
        openBot("orbit")
        // An open Orbit leaves the empty project "Atlas" out. "See all" shows it, with its 48 dp "+".
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_orbit"))
        assertTrue(!exists("project_row_orbit:p_atlas"))
        seeAll("orbit")
        rule.onNodeWithTag("all_list").performScrollToNode(hasTestTag("project_row_orbit:p_atlas"))
        rule.onNodeWithTag("project_row_orbit:p_atlas").assertIsDisplayed()
        rule.onNodeWithText("Atlas").assertIsDisplayed()
        val plus = rule.onNodeWithTag("project_plus_orbit:p_atlas").assertIsDisplayed().fetchSemanticsNode()
        assertTrue("Expected empty project '+' width >= 48dp", plus.layoutInfo.width / density >= 47.9f)
        assertTrue("Expected empty project '+' height >= 48dp", plus.layoutInfo.height / density >= 47.9f)
        captureShot("ortzi-i3-15-empty-project.png")

        // Its "+" starts a draft for Orbit › Atlas.
        rule.onNodeWithTag("project_plus_orbit:p_atlas").performClick()
        await("draft_screen")
        rule.onNodeWithContentDescription("Bot: Orbit. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: Atlas. Change").assertIsDisplayed()
        rule.onNodeWithTag("draft_up").performClick()
        await("all_list")

        rule.onNodeWithTag("all_plus").performClick()
        await("draft_screen")
        rule.onNodeWithTag("draft_up").performClick()
        await("all_list")

        rule.onNodeWithTag("all_plus").performClick()
        await("draft_screen")
        rule.onNodeWithTag("composer_input").performTextInput("Look at the plan")
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) { appState().openConversationId?.startsWith("s_new") == true }

        Espresso.closeSoftKeyboard()
        rule.pressBack()
        await("all_list")
        assertEquals(null, appState().openConversationId)
    }

    @Test
    fun filter_showsMatchesOfACollapsedProject_andSaysWhenNothingMatches() {
        openBot("orbit")
        seeAll("orbit")
        rule.onNodeWithTag("project_toggle_orbit:p_meridian").performClick()
        awaitGone("session_s_mer378")

        rule.onNodeWithTag("all_filter").performTextInput("saved")
        await("session_s_mer378")
        rule.onNodeWithTag("session_s_mer366").assertIsDisplayed()
        assertTrue(!exists("project_row_orbit:p_harbor"))

        rule.onNodeWithTag("all_filter").performTextReplacement(" zebra ")
        await("all_no_match")
        rule.onNodeWithText("No session matches “zebra”.").assertIsDisplayed()

        rule.onNodeWithTag("all_filter").performTextReplacement("")
        await("project_row_orbit:p_meridian")
        assertTrue("Meridian is still collapsed", !exists("session_s_mer378"))
    }

    @Test
    fun rowsOfSeeAll_showTheTimeOrTheMark_andSwipeUndoAndMenuWork() {
        openBot("ledger")
        seeAll("ledger")
        await("session_time_s_q4")

        rule.onNodeWithTag("session_s_q4").performTouchInput {
            swipeLeft(startX = width * 0.82f, endX = width * 0.15f, durationMillis = 320L)
        }
        await("snackbar_undo")
        awaitGone("session_s_q4")
        rule.onNodeWithTag("snackbar_undo").performClick()
        await("session_s_q4")

        rule.onNodeWithTag("session_s_q4").performTouchInput { longClick() }
        await("row_menu_sheet")
        rule.onNodeWithText("Mark unread").performClick()
        rule.waitUntil(5_000) { rule.spokenOn("session_s_q4") == listOf("Unread") }
        awaitGone("session_time_s_q4")
    }

    @Test
    fun theFirstRequestOrPin_atTheTopOfHome_showsWhereItCanBeSeen() {
        await("home_list")
        val start = checkNotNull(appState().roster)
        val quiet = start.copy(needsYou = emptyList(), pinned = emptyList())
        appState().deliverRosterAsCoreForTest(quiet)
        awaitGone("need_c_juno")
        rule.onNodeWithText("Bots").assertIsDisplayed()

        // The first pin, which comes above the bots in the same way.
        awaitGone("pin_s_trip")
        appState().deliverRosterAsCoreForTest(quiet.copy(pinned = start.pinned))
        await("pin_s_trip")
        rule.onNodeWithText("Pinned").assertIsDisplayed()
        appState().deliverRosterAsCoreForTest(quiet)
        awaitGone("pin_s_trip")

        appState().deliverRosterAsCoreForTest(quiet.copy(needsYou = start.needsYou))
        await("need_c_juno")
        rule.onNodeWithText("Needs you").assertIsDisplayed()

        // The same when it comes while he is in a chat that he opened from there.
        appState().deliverRosterAsCoreForTest(quiet)
        awaitGone("need_c_juno")
        rule.onNodeWithTag("bot_hit_orbit").performClick()
        await("chat_screen")
        awaitGone("home_list")
        appState().deliverRosterAsCoreForTest(quiet.copy(needsYou = start.needsYou))
        rule.pressBack()
        await("need_c_juno")
        rule.onNodeWithText("Needs you").assertIsDisplayed()
    }
}
