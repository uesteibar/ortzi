package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAppTest : AppScreen() {
    @Test
    fun seeAll_collapseMeridianKeepsCountAndOneMarkAndSurvivesRestart() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        openAllSessions("orbit")
        rule.onNodeWithTag("session_s_mer378").assertIsDisplayed()
        rule.onNodeWithTag("session_s_mer377").assertIsDisplayed()

        // Collapse Meridian
        rule.onNodeWithTag("project_toggle_orbit:p_meridian").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isEmpty()
        }

        // Count "41" and one Needs-you mark stay visible on the collapsed header
        rule.onNodeWithTag("project_toggle_orbit:p_meridian").assertIsDisplayed()
        rule.onNodeWithText("41").assertIsDisplayed()
        assertEquals(listOf("Needs you"), rule.spokenOn("project_toggle_orbit:p_meridian"))

        // Simulate app restart (fresh OrtziState + Activity recreation reading SharedPreferences)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        // Orbit is still open, and Meridian is still collapsed in "See all" with count and mark
        openAllSessions("orbit")
        rule.onNodeWithTag("project_row_orbit:p_meridian").assertIsDisplayed()
        rule.onNodeWithText("41").assertIsDisplayed()
        assertEquals(listOf("Needs you"), rule.spokenOn("project_toggle_orbit:p_meridian"))
        rule.onAllNodes(hasTestTag("session_s_mer378")).assertCountEquals(0)
    }

    @Test
    fun steerOrderOnScreen_oldReplyThenSteerThenNewReplyThenStatusLine() {
        openSession("orbit", "s_mer378")

        val steerText = "Use a feature flag first"
        rule.onNodeWithTag("composer_input").performTextInput(steerText)
        rule.onNodeWithText("Queue").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)
        rule.onNodeWithContentDescription("Send as a steer").assertIsDisplayed().performClick()

        // Wait for the new streamed reply to appear below the steer
        rule.waitUntil(8_000) {
            rule.onAllNodes(hasText("Understood. I apply", substring = true))
                .fetchSemanticsNodes().isNotEmpty()
        }

        // Verify top-to-bottom Y order on screen:
        // old reply -> steer -> new reply -> status line
        val oldReplyTop = rule.onNodeWithText("I added a test that compares", substring = true)
            .fetchSemanticsNode().boundsInRoot.top
        val steerTop = rule.onNodeWithText(steerText)
            .fetchSemanticsNode().boundsInRoot.top
        val newReplyTop = rule.onNodeWithText("Understood. I apply", substring = true)
            .fetchSemanticsNode().boundsInRoot.top
        val statusTop = rule.onNodeWithTag("status_line")
            .fetchSemanticsNode().boundsInRoot.top

        assertTrue("Expected oldReply ($oldReplyTop) < steer ($steerTop)", oldReplyTop < steerTop)
        assertTrue("Expected steer ($steerTop) < newReply ($newReplyTop)", steerTop < newReplyTop)
        assertTrue("Expected newReply ($newReplyTop) < status ($statusTop)", newReplyTop < statusTop)
    }

    @Test
    fun approvalWaiting_composerIsCalmAndSendingTextQueuesIt() {
        rule.onNodeWithTag("need_s_mer377").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }

        // Calm composer: no status line, no Steer wording, no Stop/Queue/Send while empty; mic shown
        rule.onAllNodes(hasTestTag("status_line")).assertCountEquals(0)
        rule.onAllNodes(hasText("Steer", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Stop the turn")).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Send as a steer")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("queue_button")).assertCountEquals(0)
        rule.onNodeWithText("Message Orbit").assertIsDisplayed()
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onAllNodes(hasContentDescription("Send")).assertCountEquals(0)

        // Typing swaps mic for Send (still calm: no Steer/Queue) and queues the message
        val queuedText = "Check the changelog next"
        rule.onNodeWithTag("composer_input").performTextInput(queuedText)
        rule.onAllNodes(hasText("Steer", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Send as a steer")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("queue_button")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)
        rule.onNodeWithContentDescription("Send").assertIsDisplayed().performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("queue_tray")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("queue_tray").assertIsDisplayed()
        rule.onNodeWithText(queuedText).assertIsDisplayed()
        rule.onNodeWithTag("request_card").assertIsDisplayed()
    }

    @Test
    fun allClickableTargetsAreAtLeast48DpOnHomeAndInChat() {
        val density = rule.activity.resources.displayMetrics.density

        // Home screen with Orbit expanded
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitForIdle()
        assertAllClickTargetsAtLeast48Dp("home", density)

        openAllSessions("orbit")
        assertAllClickTargetsAtLeast48Dp("see_all", density)
        rule.onNodeWithTag("all_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("all_sessions")).fetchSemanticsNodes().isEmpty()
        }
        // Home is where he left it, at "See all".
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("session_s_mer378"))

        // Chat screen: running turn with steer, status line, queue tray, composer
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        assertAllClickTargetsAtLeast48Dp("chat_s_mer378", density)

        // Approval card screen
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("need_s_mer377"))
        rule.onNodeWithTag("need_s_mer377").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        assertAllClickTargetsAtLeast48Dp("chat_approval", density)

        // Question card screen
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("need_c_juno"))
        rule.onNodeWithTag("need_c_juno").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        assertAllClickTargetsAtLeast48Dp("chat_question", density)
    }

    @Test
    fun faceWithPathsAndFaceWithImageDrawOnHomeAndInChatHeader() {
        val density = rule.activity.resources.displayMetrics.density

        // Orbit has empty paths and draws via the shape branch (no face_paths tag in its chat header)
        rule.onNodeWithTag("bot_hit_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("face_paths")).assertCountEquals(0)

        // Return Home and scroll to Tinker, the one fixture bot with custom SVG paths
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_tinker"))
        rule.onNodeWithTag("bot_row_tinker").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("face_paths"), useUnmergedTree = true).assertCountEquals(1)

        // Open Tinker's chat: top bar face also draws via the paths branch
        rule.onNodeWithTag("bot_hit_tinker").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("face_paths").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("face_image")).assertCountEquals(0)

        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isEmpty()
        }

        // Scroll Home to Vesta, the fixture bot with a data-URL avatar picture (drawn at 44 dp)
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_vesta"))
        rule.onNodeWithTag("bot_row_vesta").assertIsDisplayed()
        // The picture is read from the core away from the main thread, after the row is drawn.
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("face_image"), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()
        }
        val homeImgNodes = rule.onAllNodes(hasTestTag("face_image"), useUnmergedTree = true)
            .fetchSemanticsNodes()
        assertEquals(1, homeImgNodes.size)
        assertEquals(44f, homeImgNodes[0].layoutInfo.width / density, 1f)
        assertEquals(44f, homeImgNodes[0].layoutInfo.height / density, 1f)

        // Open Vesta's chat: top bar face draws via the image branch in a 30 dp rounded square
        rule.onNodeWithTag("bot_hit_vesta").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("face_image")).fetchSemanticsNodes().size == 1
        }
        val headerImg = rule.onNodeWithTag("face_image").assertIsDisplayed().fetchSemanticsNode()
        assertEquals(30f, headerImg.layoutInfo.width / density, 1f)
        assertEquals(30f, headerImg.layoutInfo.height / density, 1f)
        rule.onAllNodes(hasTestTag("face_paths")).assertCountEquals(0)
    }

    private fun openAllSessions(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_$botId"))
        rule.onNodeWithTag("see_all_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("all_list")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isEmpty()
        }
    }

    private fun assertAllClickTargetsAtLeast48Dp(screen: String, density: Float) {
        val nodes = rule.onAllNodes(hasClickAction(), useUnmergedTree = false)
            .fetchSemanticsNodes()
        assertTrue("Expected clickable nodes on $screen", nodes.isNotEmpty())
        val violations = mutableListOf<String>()
        for (node in nodes) {
            val wDp = node.layoutInfo.width / density
            val hDp = node.layoutInfo.height / density
            if (wDp < 47.9f || hDp < 47.9f) {
                val tag = node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                val desc = node.config.getOrElseNullable(SemanticsProperties.ContentDescription) { null }
                val text = node.config.getOrElseNullable(SemanticsProperties.Text) { null }
                violations.add("$screen: tag=$tag desc=$desc text=$text size=${wDp}x${hDp}dp")
            }
        }
        assertTrue("Clickable targets smaller than 48dp:\n${violations.joinToString("\n")}", violations.isEmpty())
    }
}
