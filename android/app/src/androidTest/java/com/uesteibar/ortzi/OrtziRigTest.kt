package com.uesteibar.ortzi

import android.util.Log
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziRigTest {

    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private fun rigArgs(): Pair<String, String> {
        val args = InstrumentationRegistry.getArguments()
        val url = args.getString(ARG_URL)
        val token = args.getString(ARG_TOKEN)
        assumeTrue(
            "Skipped without rig instrumentation arguments",
            !url.isNullOrBlank() && !token.isNullOrBlank(),
        )
        return url!! to token!!
    }

    @Test
    fun connectReadSendRestartAndDisconnect() {
        val (url, token) = rigArgs()
        assumeTrue(
            "Skipped during stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) != "true",
        )

        // 1. Connect with the rig address and token
        connectToRig(url, token)

        // Home opens with bots alpha, beta and default
        rule.onNodeWithTag("bot_row_alpha").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_default").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("connection_bar")).assertCountEquals(0)

        // 2. alpha opens with projects Atlas (2 sessions) and Borealis (1)
        rule.onNodeWithTag("bot_toggle_alpha").performClick()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasText("Atlas")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Borealis")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNode(projectHeaderMatcher("Atlas", "2")).assertIsDisplayed()
        rule.onNode(projectHeaderMatcher("Borealis", "1")).assertIsDisplayed()

        // Empty state: beta has no sessions and shows one quiet grey line
        rule.onNodeWithTag("bot_toggle_beta").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("no_sessions_beta")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("no_sessions_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_toggle_beta").performClick()

        // Empty bot chat + refused intent keeps typed text and shows snackbar
        rule.onNodeWithTag("bot_hit_default").performClick()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("chat_empty")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_empty").assertIsDisplayed()
        val keptText = "Keep my draft on refusal"
        rule.onNodeWithTag("composer_input").performTextInput(keptText)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Not built yet").assertIsDisplayed()
        rule.onNodeWithText(keptText).assertIsDisplayed()
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

        // 3. A session opens and shows its stored messages
        val sessionNodes = rule.onAllNodes(
            SemanticsMatcher("session row") { node ->
                node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                    ?.startsWith("session_") == true
            },
        ).fetchSemanticsNodes()
        assertTrue("Expected at least one session under alpha", sessionNodes.isNotEmpty())
        val firstSessionTag = sessionNodes.first().config[SemanticsProperties.TestTag]
        rule.onNodeWithTag(firstSessionTag).performClick()

        rule.waitUntil(15_000) {
            assertTrue(
                "Must not flash 'No messages yet' while loading a gateway session",
                rule.onAllNodes(hasTestTag("chat_empty")).fetchSemanticsNodes().isEmpty(),
            )
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(
                    SemanticsMatcher("transcript message") { node ->
                        node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                            ?.startsWith("msg_") == true
                    },
                ).fetchSemanticsNodes().isNotEmpty()
        }

        // 4. Send [[say Hello from the rig.]] -> bubble, status line, then reply "Hello from the rig."
        val prompt = "[[say Hello from the rig.]]"
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()

        var sawStatusLine = false
        val appState = (rule.activity.application as OrtziApp).ortziState
        rule.onNodeWithTag("composer_action").performClick()

        // Check status line immediately and during turn execution
        rule.waitUntil(30_000) {
            if (appState.conversation?.status != null ||
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
            ) {
                sawStatusLine = true
            }
            rule.onAllNodes(hasText("Hello from the rig.")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText(prompt).assertIsDisplayed()
        rule.onNodeWithText("Hello from the rig.").assertIsDisplayed()
        assertTrue("Expected status line during the turn", sawStatusLine)

        // Return home
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

        // 5. After an app restart, home opens directly without Connect
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        rule.onAllNodes(hasTestTag("connect_screen")).assertCountEquals(0)
        rule.onNodeWithTag("home_list").assertIsDisplayed()
        rule.waitUntil(30_000) {
            rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_beta")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_default")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isEmpty()
        }

        // Disconnect forgets credentials and returns to Connect; restart stays on Connect
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText(url).assertIsDisplayed()
        rule.onNodeWithText("Disconnect").assertIsDisplayed()
        rule.onNodeWithTag("gateway_disconnect").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("connect_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
    }

    @Test
    fun newSession_fromProjectDraftCreatesSessionAndBackShowsItOnHome() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        openAlphaOnHome()
        val countBefore = atlasCount(appState)

        rule.onNodeWithContentDescription("New session in alpha › Atlas").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithContentDescription("New session in alpha › Atlas. Change the place")
            .assertIsDisplayed()

        val prompt = "[[say Started from Atlas draft.]]"
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()

        rule.waitUntil(15_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                appState.openConversationId != null
        }
        val newId = appState.openConversationId!!
        waitTurnEnded(appState, expectedReplySubstring = "Started from Atlas draft.")
        rule.onNodeWithText("Started from Atlas draft.").assertIsDisplayed()

        // System Back returns to Home (never back to the empty draft) and shows the session in Atlas
        Espresso.pressBack()
        waitForHome()
        rule.onAllNodes(hasTestTag("draft_screen")).assertCountEquals(0)
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("session_$newId")).fetchSemanticsNodes().isNotEmpty() &&
                atlasCount(appState) == countBefore + 1
        }
        rule.onNodeWithTag("session_$newId").assertIsDisplayed()
        rule.onNode(projectHeaderMatcher("Atlas", (countBefore + 1).toString())).assertIsDisplayed()
    }

    @Test
    fun steer_showsAtOnceBelowReplyAndSettlesInOrderWithoutDoubles() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")
        val itemsBefore = appState.conversation!!.items.size

        val workPrompt = "Work. [[tool 6 | Checking.]] [[stream 12 0.2]]"
        sendInOpenChat(workPrompt)

        // Wait until "Checking." and the status line are both on screen while the tool runs
        rule.waitUntil(20_000) {
            rule.onAllNodes(hasText("Checking.")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }

        // Send a steer while the status line shows
        val steerText = "Use the other file."
        rule.onNodeWithTag("composer_input").performTextInput(steerText)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Send as a steer").assertIsDisplayed().performClick()

        // Steer bubble shows at once below "Checking." while the turn still runs
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(steerText)).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(
                    SemanticsMatcher("steer tag") { node ->
                        node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
                            ?.startsWith("steer_tag_") == true
                    },
                    useUnmergedTree = true,
                ).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("status_line").assertIsDisplayed()
        val checkingTopNow = rule.onNodeWithText("Checking.").fetchSemanticsNode().boundsInRoot.top
        val steerTopNow = rule.onNodeWithText(steerText).fetchSemanticsNode().boundsInRoot.top
        assertTrue(
            "Expected steer ($steerTopNow) immediately below Checking. ($checkingTopNow)",
            checkingTopNow < steerTopNow,
        )

        // Wait for turn end with part1 ... part12
        waitTurnEnded(appState, expectedReplySubstring = "part12")

        val turnItems = appState.conversation!!.items.drop(itemsBefore)
        assertEquals(
            "Expected 4 items for the steered turn (no doubles), got: $turnItems",
            4,
            turnItems.size,
        )
        val u1 = turnItems[0].body as ItemBody.User
        val r1 = turnItems[1].body as ItemBody.Reply
        val u2 = turnItems[2].body as ItemBody.User
        val r2 = turnItems[3].body as ItemBody.Reply
        assertEquals(workPrompt, u1.text)
        assertFalse(u1.steer)
        assertEquals("Checking.", r1.markdown)
        assertEquals(steerText, u2.text)
        assertTrue("Expected steer flag on steer bubble", u2.steer)
        for (i in 1..12) {
            assertTrue("Expected part$i in final reply: ${r2.markdown}", r2.markdown.contains("part$i"))
        }

        // Verify on-screen order and no duplicates
        rule.onAllNodes(hasText(workPrompt)).assertCountEquals(1)
        rule.onAllNodes(hasText("Checking.")).assertCountEquals(1)
        rule.onAllNodes(hasText(steerText)).assertCountEquals(1)
        val workTop = rule.onNodeWithText(workPrompt).fetchSemanticsNode().boundsInRoot.top
        val checkingTop = rule.onNodeWithText("Checking.").fetchSemanticsNode().boundsInRoot.top
        val steerTop = rule.onNodeWithText(steerText).fetchSemanticsNode().boundsInRoot.top
        val replyTop = rule.onNodeWithText("part12", substring = true).fetchSemanticsNode().boundsInRoot.top
        assertTrue(
            "Expected order work ($workTop) < checking ($checkingTop) < steer ($steerTop) < reply ($replyTop)",
            workTop < checkingTop && checkingTop < steerTop && steerTop < replyTop,
        )
    }

    @Test
    fun queue_twoMessagesEditFirstRemoveSecondRunsEditedOnly() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        sendInOpenChat("[[tool 10 | Checking.]] [[say First done.]]")
        rule.waitUntil(20_000) {
            appState.conversation?.status?.text == "Running a command" &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }

        // Queue two messages using the app's Queue button
        val firstQueued = "[[say First queued.]]"
        val secondQueued = "[[say Second dropped.]]"
        queueInOpenChat(firstQueued)
        rule.waitUntil(5_000) {
            appState.conversation?.queue?.messages?.size == 1 &&
                rule.onAllNodes(hasText(firstQueued)).fetchSemanticsNodes().isNotEmpty()
        }

        queueInOpenChat(secondQueued)
        rule.waitUntil(5_000) {
            appState.conversation?.queue?.messages?.size == 2 &&
                rule.onAllNodes(hasText(secondQueued)).fetchSemanticsNodes().isNotEmpty()
        }

        // Edit the first queued message
        val firstId = appState.conversation!!.queue.messages.first { it.text == firstQueued }.id
        val editedQueued = "[[say Edited queued.]]"
        rule.onNodeWithTag("queue_edit_$firstId").performClick()
        rule.waitUntil(5_000) {
            appState.editingQueuedId == firstId
        }
        rule.onNodeWithTag("composer_input").performTextReplacement(editedQueued)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Save queued message").assertIsDisplayed().performClick()
        rule.waitUntil(5_000) {
            appState.conversation?.queue?.messages?.any { it.text == editedQueued } == true &&
                rule.onAllNodes(hasText(editedQueued)).fetchSemanticsNodes().isNotEmpty()
        }

        // Remove the second queued message
        val secondId = appState.conversation!!.queue.messages.first { it.text == secondQueued }.id
        rule.onNodeWithTag("queue_remove_$secondId").performClick()
        rule.waitUntil(5_000) {
            val msgs = appState.conversation?.queue?.messages.orEmpty()
            msgs.size == 1 && msgs[0].text == editedQueued
        }

        // Wait for all turns to end
        waitTurnEnded(appState, expectedReplySubstring = "Edited queued.")
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("queue_tray")).fetchSemanticsNodes().isEmpty()
        }

        // The edited message ran; the original first text and removed second text never show
        rule.onNodeWithText("Edited queued.").assertIsDisplayed()
        rule.onAllNodes(hasText("Second dropped.", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasText("First queued.", substring = true)).assertCountEquals(0)
        val allText = appState.conversation!!.items.joinToString("\n") { item ->
            when (val b = item.body) {
                is ItemBody.User -> b.text
                is ItemBody.Reply -> b.markdown
                is ItemBody.Receipt -> b.text
            }
        }
        assertTrue("Expected Edited queued. in transcript:\n$allText", allText.contains("Edited queued."))
        assertFalse("Removed message must never appear:\n$allText", allText.contains("Second dropped"))
        assertFalse("Original unedited text must never appear:\n$allText", allText.contains("First queued"))
    }

    @Test
    fun stopAndResume_holdsQueueThenResumesIt() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        sendInOpenChat("[[stream 40 0.25]]")
        rule.waitUntil(20_000) {
            rule.onAllNodes(hasText("part1", substring = true)).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }

        val queuedPrompt = "[[say After resume.]]"
        queueInOpenChat(queuedPrompt)
        rule.waitUntil(5_000) {
            appState.conversation?.queue?.messages?.size == 1 &&
                rule.onAllNodes(hasTestTag("queue_tray")).fetchSemanticsNodes().isNotEmpty()
        }

        // Stop ends the turn and holds the queue
        rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed().performClick()
        rule.waitUntil(15_000) {
            val conv = appState.conversation
            conv != null &&
                conv.status == null &&
                conv.queue.held &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Queue held")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("resume_queue_button")).fetchSemanticsNodes().isNotEmpty()
        }

        // Wait past a gateway poll cycle (~2s) to ensure held queue stays held and does not bounce to working
        Thread.sleep(2_500L)
        rule.waitForIdle()
        rule.onNodeWithText("Queue held").assertIsDisplayed()
        rule.onNodeWithText(queuedPrompt).assertIsDisplayed()
        rule.onAllNodes(hasTestTag("status_line")).assertCountEquals(0)

        // Resume runs the held queued message
        rule.onNodeWithTag("resume_queue_button").performClick()
        waitTurnEnded(appState, expectedReplySubstring = "After resume.")
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("queue_tray")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("After resume.").assertIsDisplayed()
    }

    @Test
    fun approval_showsCardAndNeedsYouThenDenyClearsBoth() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        val sessionId = createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        sendInOpenChat("[[run tag | About to clean.]]")
        rule.waitUntil(20_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("rm -rf ./ortzi-rig-scratch-tag", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Deny").assertIsDisplayed()
        rule.onNodeWithText("Allow once").assertIsDisplayed()

        // Home shows the session under Needs you with the magenta mark
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasText("Needs you")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("need_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }
        val needMark = rule.onNodeWithTag("need_mark_$sessionId", useUnmergedTree = true)
        needMark.assertIsDisplayed()
        assertEquals(
            listOf("Needs you"),
            needMark.fetchSemanticsNode().config[SemanticsProperties.ContentDescription],
        )

        // Open from Needs you and Deny
        rule.onNodeWithTag("need_$sessionId").performClick()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Deny").performClick()

        // Card clears, receipt shows, and turn ends
        rule.waitUntil(20_000) {
            val conv = appState.conversation
            conv != null &&
                conv.request == null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Denied ·", substring = true).assertIsDisplayed()

        // Back on Home: Needs-you row is gone
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("need_$sessionId")).fetchSemanticsNodes().isEmpty()
        }
        rule.onAllNodes(hasTestTag("need_$sessionId")).assertCountEquals(0)
    }

    @Test
    fun question_showsChoicesTapBlueAnswersAndShowsReceipt() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        sendInOpenChat("[[ask Which colour? | red | blue]]")
        rule.waitUntil(20_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Which colour?").assertIsDisplayed()
        rule.onNodeWithText("red (Recommended)").assertIsDisplayed()
        rule.onNodeWithText("blue").assertIsDisplayed().performClick()

        rule.waitUntil(20_000) {
            val conv = appState.conversation
            conv != null &&
                conv.request == null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Answered: blue ·", substring = true))
                    .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Answered: blue ·", substring = true).assertIsDisplayed()
    }

    @Test
    fun archive_swipeIdleArchivesAndUndoRestores_workingRefusesWithReason() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        val sessionId = createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        // Return home: session is idle and visible under Atlas
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }

        // Swipe left to archive
        rule.onNodeWithTag("session_$sessionId").performTouchInput {
            swipeLeft(
                startX = width * 0.82f,
                endX = width * 0.15f,
                durationMillis = 320L,
            )
        }
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Archived").assertIsDisplayed()
        rule.onNodeWithTag("snackbar_undo").assertIsDisplayed().performClick()

        // Undo brings it back
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_$sessionId").assertIsDisplayed()

        // Make the session working, return home, and verify swipe refuses with its reason
        rule.onNodeWithTag("session_$sessionId").performClick()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        sendInOpenChat("[[tool 8 | Busy now.]]")
        rule.waitUntil(20_000) {
            appState.conversation?.status?.text == "Running a command" &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("session_mark_$sessionId"), useUnmergedTree = true)
                    .fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("session_$sessionId").performTouchInput {
            swipeLeft(
                startX = width * 0.80f,
                endX = width * 0.20f,
                durationMillis = 320L,
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Working. Stop it first").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("snackbar_undo")).assertCountEquals(0)
        rule.onNodeWithTag("session_$sessionId").assertIsDisplayed()
    }

    @Test
    fun effort_modelSheetChangesEffortAndSurvivesAppRestart() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        val sessionId = createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        // Open model sheet and switch effort to Low
        rule.onNodeWithTag("model_chip").assertIsDisplayed().performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("effort_low").assertIsDisplayed().performClick()
        Espresso.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isEmpty()
        }
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("model_chip") and hasText("Low", substring = true))
                .fetchSemanticsNodes().isNotEmpty()
        }

        // Allow session.mutate to settle on the gateway before full app restart
        Thread.sleep(1_500L)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        rule.waitUntil(30_000) {
            rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isEmpty()
        }
        openAlphaOnHome()
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_$sessionId").performClick()

        // Chip shows Low after reopening from the gateway
        rule.waitUntil(15_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("model_chip") and hasText("Low", substring = true))
                    .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNode(hasTestTag("model_chip") and hasText("Low", substring = true)).assertIsDisplayed()
    }

    @Test
    fun wrongToken_showsMessageAndStaysOnConnect() {
        val (url, _) = rigArgs()
        assumeTrue(
            "Skipped during stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) != "true",
        )

        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_token_input").performTextInput("wrong-token-for-test")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        // Wrong token must fail promptly (within 5 seconds) and name the token
        val startedMs = System.currentTimeMillis()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("connect_error")).fetchSemanticsNodes().isNotEmpty()
        }
        val elapsedMs = System.currentTimeMillis() - startedMs
        assertTrue("Expected wrong token to fail within 5s, took ${elapsedMs}ms", elapsedMs <= 5_000L)
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        val errorText = rule.onNodeWithTag("connect_error")
            .assertIsDisplayed()
            .fetchSemanticsNode()
            .config[SemanticsProperties.Text]
            .joinToString(" ") { it.text }
        assertTrue(
            "Expected connect error to name the token, got: $errorText",
            errorText.contains("token", ignoreCase = true),
        )
        rule.onNodeWithText(url).assertIsDisplayed()
    }

    @Test
    fun stopRigWhileHomeShown_showsOfflineAndKeepsRosterVisible() {
        val (url, token) = rigArgs()
        assumeTrue(
            "Runs only in stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) == "true",
        )

        connectToRig(url, token)
        rule.onNodeWithTag("bot_row_alpha").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_default").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("connection_bar")).assertCountEquals(0)

        // Signal the host runner to stop the rig now
        Log.i(LOG_TAG, READY_FOR_STOP)

        rule.waitUntil(30_000) {
            rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Offline")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("connection_bar").assertIsDisplayed()
        rule.onNodeWithText("Offline").assertIsDisplayed()
        // Last roster stays visible while offline
        rule.onNodeWithTag("bot_row_alpha").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_beta").assertIsDisplayed()
        rule.onNodeWithTag("bot_row_default").assertIsDisplayed()
    }

    private fun appState(): OrtziState =
        (rule.activity.application as OrtziApp).ortziState

    private fun skipInStopPhase() {
        assumeTrue(
            "Skipped during stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) != "true",
        )
    }

    private fun waitForHome() {
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun openAlphaOnHome() {
        if (rule.onAllNodes(hasContentDescription("New session in alpha › Atlas"))
                .fetchSemanticsNodes().isEmpty()
        ) {
            rule.onNodeWithTag("bot_toggle_alpha").performClick()
        }
        rule.waitUntil(10_000) {
            rule.onAllNodes(hasContentDescription("New session in alpha › Atlas"))
                .fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun atlasCount(state: OrtziState): Int =
        state.roster?.bots
            ?.firstOrNull { it.id == "alpha" }
            ?.projects
            ?.firstOrNull { it.name == "Atlas" }
            ?.count?.toInt() ?: 0

    private fun createAtlasSession(
        state: OrtziState,
        prompt: String,
        expectedReply: String? = null,
    ): String {
        openAlphaOnHome()
        rule.onNodeWithContentDescription("New session in alpha › Atlas").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(15_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                state.openConversationId != null
        }
        val id = state.openConversationId!!
        if (expectedReply != null) {
            waitTurnEnded(state, expectedReplySubstring = expectedReply)
        }
        return id
    }

    private fun sendInOpenChat(text: String) {
        rule.onNodeWithTag("composer_input").performTextInput(text)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
    }

    private fun queueInOpenChat(text: String) {
        rule.onNodeWithTag("composer_input").performTextInput(text)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("queue_button").assertIsDisplayed().performClick()
    }

    private fun waitTurnEnded(state: OrtziState, expectedReplySubstring: String) {
        rule.waitUntil(35_000) {
            val conv = state.conversation
            conv != null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText(expectedReplySubstring, substring = true))
                    .fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun projectHeaderMatcher(name: String, count: String): SemanticsMatcher =
        SemanticsMatcher("project header $name ($count)") { node ->
            val texts = node.config.getOrElseNullable(SemanticsProperties.Text) { null }
                ?.map { it.text }
                .orEmpty()
            name in texts && count in texts
        }

    private fun connectToRig(url: String, token: String) {
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_token_input").performTextInput(token)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        val appState = (rule.activity.application as OrtziApp).ortziState
        try {
            rule.waitUntil(30_000) {
                if (appState.connectError != null) {
                    throw AssertionError(
                        "Connect failed with error=${appState.connectError}, mode=${appState.sessionMode}, conn=${appState.roster?.connection}",
                    )
                }
                rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("bot_row_beta")).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("bot_row_default")).fetchSemanticsNodes().isNotEmpty()
            }
        } catch (e: Throwable) {
            throw AssertionError(
                "connectToRig failed: mode=${appState.sessionMode}, inProgress=${appState.connectInProgress}, " +
                    "error=${appState.connectError}, progress=${appState.connectProgressMessage}, " +
                    "rosterBots=${appState.roster?.bots?.map { it.id }}, conn=${appState.roster?.connection}",
                e,
            )
        }
    }

    companion object {
        const val ARG_URL = "ortzi_rig_url"
        const val ARG_TOKEN = "ortzi_rig_token"
        const val ARG_STOP_PHASE = "ortzi_rig_stop_phase"
        const val LOG_TAG = "OrtziRigTest"
        const val READY_FOR_STOP = "READY_FOR_STOP"
    }
}
