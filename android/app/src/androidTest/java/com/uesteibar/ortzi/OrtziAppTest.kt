package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAppTest {

    @get:Rule
    val rule = createDemoComposeRule()

    @Test
    fun productRule1_orbitRowShowsUnreadAndNotWorkingWhileSessionsWork() {
        rule.onNodeWithTag("bot_row_orbit").assertIsDisplayed()

        val orbitMark = rule.onNodeWithTag("bot_mark_orbit", useUnmergedTree = true)
        orbitMark.assertIsDisplayed()
        val markDesc = orbitMark.fetchSemanticsNode().config[SemanticsProperties.ContentDescription]
        assertEquals(listOf("Unread reply"), markDesc)

        // Quiet line under collapsed Orbit shows session work separately.
        rule.onNodeWithTag("else_orbit").assertIsDisplayed()
        rule.onNodeWithText("2 working", substring = true).assertIsDisplayed()
        rule.onNodeWithText("1 needs you", substring = true).assertIsDisplayed()
    }

    @Test
    fun needsYou_hasTwoRowsAndEachOpensRightConversationWithCard() {
        val junoNeed = rule.onNodeWithTag("need_c_juno")
        val merNeed = rule.onNodeWithTag("need_s_mer377")
        junoNeed.assertIsDisplayed()
        merNeed.assertIsDisplayed()

        // Open Juno question from Needs you
        junoNeed.performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Which slot do I book for the car inspection?").assertIsDisplayed()
        rule.onNodeWithText("Thu 31 Dec, 10:30").assertIsDisplayed()
        rule.onNodeWithText("Fri 8 Jan, 12:00").assertIsDisplayed()

        // Return home and open MER-377 approval from Needs you
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("need_s_mer377")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("need_s_mer377").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Orbit wants to run a command").assertIsDisplayed()
        rule.onNodeWithText("git push --force-with-lease origin mer-377").assertIsDisplayed()
        rule.onNodeWithText("Allow once").assertIsDisplayed()
    }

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
        val projectMark = rule.onNodeWithTag("project_mark_orbit:p_meridian", useUnmergedTree = true)
        projectMark.assertIsDisplayed()
        assertEquals(
            listOf("Needs you"),
            projectMark.fetchSemanticsNode().config[SemanticsProperties.ContentDescription],
        )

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
        rule.onNodeWithTag("project_mark_orbit:p_meridian", useUnmergedTree = true).assertIsDisplayed()
        rule.onAllNodes(hasTestTag("session_s_mer378")).assertCountEquals(0)
    }

    @Test
    fun steerOrderOnScreen_oldReplyThenSteerThenNewReplyThenStatusLine() {
        openSession("orbit", "s_mer378")

        val steerText = "Use a feature flag first"
        rule.onNodeWithTag("composer_input").performTextInput(steerText)
        rule.onNodeWithText("Queue").assertIsDisplayed()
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
    fun queue_inTrayNotTranscript_stopHoldsAndResumeTurnsIntoBubble() {
        openSession("orbit", "s_mer378")

        val queuedText = "When it is green, open the pull request."
        // Visible in queue tray and NOT in transcript items
        rule.onNodeWithTag("queue_tray").assertIsDisplayed()
        rule.onNodeWithText(queuedText).assertIsDisplayed()
        val transcriptNode = rule.onNodeWithTag("transcript_list").fetchSemanticsNode()
        val hasInTranscript = transcriptNode.children.any { child ->
            child.config.getOrElseNullable(SemanticsProperties.Text) { null }
                ?.any { it.text.contains(queuedText) } == true
        }
        assertTrue("Queued message must not be in transcript", !hasInTranscript)

        // With empty composer while turn runs, action button is Stop
        rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed().performClick()

        // Queue is now held with Resume button, and status line is gone
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Queue held")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("status_line")).assertCountEquals(0)
        rule.onNodeWithTag("resume_queue_button").assertIsDisplayed().performClick()

        // Queue tray disappears and the queued message becomes a user bubble in the transcript
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("queue_tray")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText(queuedText).assertIsDisplayed()
    }

    @Test
    fun approval_allowOnceDismissesCardShowsReceiptAndRemovesFromNeedsYou() {
        rule.onNodeWithTag("need_s_mer377").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithText("Allow once").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Allowed once ·", substring = true).assertIsDisplayed()

        // Navigate back to home: Needs you now has only Juno (one row less)
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("need_c_juno").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("need_s_mer377")).assertCountEquals(0)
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
    fun questionWaiting_composerIsCalmAndCardFieldAnswersWithReceipt() {
        rule.onNodeWithTag("need_c_juno").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }

        // Calm composer with normal placeholder: mic shown, no Send/Stop/Steer/Queue while empty
        rule.onAllNodes(hasTestTag("status_line")).assertCountEquals(0)
        rule.onAllNodes(hasText("Steer", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Stop the turn")).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Send as a steer")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("queue_button")).assertCountEquals(0)
        rule.onNodeWithText("Message Juno").assertIsDisplayed()
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onAllNodes(hasContentDescription("Send")).assertCountEquals(0)

        // The question card holds the "Another answer" field and sends the typed answer
        rule.onNodeWithText("Another answer").assertIsDisplayed()
        val answer = "Tuesday morning at 9"
        rule.onNodeWithTag("question_input").performTextInput(answer)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Send the answer").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Answered: $answer ·", substring = true).assertIsDisplayed()

        // The turn continues after the answer, so the composer returns to steer/stop state
        rule.onNodeWithTag("status_line").assertIsDisplayed()
        rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed()
        rule.onNodeWithText("Steer Juno").assertIsDisplayed()
    }

    @Test
    fun questionWaiting_textSentFromComposerAlsoAnswersWithReceipt() {
        rule.onNodeWithTag("need_c_juno").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }

        val answer = "Wednesday afternoon"
        rule.onNodeWithTag("composer_input").performTextInput(answer)
        rule.onAllNodes(hasText("Steer", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("queue_button")).assertCountEquals(0)
        rule.onNodeWithContentDescription("Send").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Answered: $answer ·", substring = true).assertIsDisplayed()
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
    fun faceWithPathsDrawsViaPathsBranchOnHomeAndInChatHeader() {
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
    }

    @Test
    fun faceWithImageDrawsViaImageBranchOnHomeAndInChatHeader() {
        val density = rule.activity.resources.displayMetrics.density
        // Scroll Home to Vesta, the fixture bot with a data-URL avatar picture (drawn in a 48dp rounded square)
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_vesta"))
        rule.onNodeWithTag("bot_row_vesta").assertIsDisplayed()
        val homeImgNodes = rule.onAllNodes(hasTestTag("face_image"), useUnmergedTree = true)
            .fetchSemanticsNodes()
        assertEquals(1, homeImgNodes.size)
        assertEquals(48f, homeImgNodes[0].layoutInfo.width / density, 1f)
        assertEquals(48f, homeImgNodes[0].layoutInfo.height / density, 1f)

        // Open Vesta's chat: top bar face draws via the image branch in a 24dp rounded square
        rule.onNodeWithTag("bot_hit_vesta").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        val headerImg = rule.onNodeWithTag("face_image").assertIsDisplayed().fetchSemanticsNode()
        assertEquals(24f, headerImg.layoutInfo.width / density, 1f)
        assertEquals(24f, headerImg.layoutInfo.height / density, 1f)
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

    private fun openSession(botId: String, sessionId: String) {
        rule.onNodeWithTag("bot_toggle_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_$sessionId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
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
