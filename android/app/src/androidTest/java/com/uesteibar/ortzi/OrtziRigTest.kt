package com.uesteibar.ortzi

import android.util.Log
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.Request

/** It stands for a key, a password and a code. */
private const val MADE_UP = "made-up-7f3a"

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

    private fun rigPasswordArgs(): Triple<String, String, String> {
        val args = InstrumentationRegistry.getArguments()
        val url = args.getString(ARG_URL)
        val username = args.getString(ARG_USERNAME)
        val password = args.getString(ARG_PASSWORD)
        assumeTrue(
            "Skipped without rig password instrumentation arguments",
            !url.isNullOrBlank() && !username.isNullOrBlank() && !password.isNullOrBlank(),
        )
        return Triple(url!!, username!!, password!!)
    }

    @Test
    fun connectWithPassword_refusedThenSignsInRestartsAndDisconnects() {
        val (url, username, password) = rigPasswordArgs()
        skipInStopPhase()

        // 1. Refused password shows the core's message, keeps address & username, empties password
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_username_input").performTextInput(username)
        rule.onNodeWithTag("connect_password_input").performTextInput("wrong-password-for-test")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        waitUntilOrExplain(10_000, "refused password error on Connect") {
            rule.onAllNodes(hasTestTag("connect_error")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithText("The gateway refused the username or the password").assertIsDisplayed()
        rule.onNodeWithText(url).assertIsDisplayed()
        rule.onNodeWithText(username).assertIsDisplayed()
        assertEquals(
            "Password field must be emptied after a refused sign-in",
            "",
            appState().connectState.password,
        )

        // 2. Valid password signs in and opens Home
        rule.onNodeWithTag("connect_password_input").performTextInput(password)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        waitUntilOrExplain(45_000, "home to open after password sign-in") {
            val state = appState()
            if (state.connectError != null) {
                throw AssertionError(
                    "Password sign-in failed with error=${state.connectError}, mode=${state.sessionMode}",
                )
            }
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_beta")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_default")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("connection_bar")).assertCountEquals(0)

        // 3. Restart signs in again with stored password credentials without showing Connect
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        rule.onAllNodes(hasTestTag("connect_screen")).assertCountEquals(0)
        rule.onNodeWithTag("home_list").assertIsDisplayed()
        waitUntilOrExplain(30_000, "bots to reconnect with stored password after restart") {
            rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_beta")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_default")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isEmpty()
        }

        // 4. Disconnect removes stored credentials and returns to Connect
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        waitUntilOrExplain(5_000, "gateway sheet to open on long press") {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("gateway_disconnect").performClick()
        waitUntilOrExplain(5_000, "connect screen after disconnect") {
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

        // 2. alpha opens with its sessions of today, and "See all" has the projects Atlas (2 sessions)
        // and Borealis (1)
        rule.onNodeWithTag("bot_toggle_alpha").performClick()
        waitUntilOrExplain(10_000, "alpha projects Atlas and Borealis to appear") {
            rule.onAllNodes(hasText("Atlas")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Borealis")).fetchSemanticsNodes().isNotEmpty()
        }
        openAllOfAlpha()
        rule.onNode(projectHeaderMatcher("Atlas", "2")).assertIsDisplayed()
        rule.onNode(projectHeaderMatcher("Borealis", "1")).assertIsDisplayed()
        rule.onNodeWithTag("all_up").performClick()
        waitForHome()

        // beta has no project and no session: "New session" is all that it shows
        rule.onNodeWithTag("bot_toggle_beta").performClick()
        waitForTag("new_session_beta")
        rule.onAllNodes(hasTestTag("see_all_beta")).assertCountEquals(0)
        rule.onNodeWithTag("bot_toggle_beta").performClick()

        // Empty bot chat + refused intent keeps typed text and shows snackbar
        rule.onNodeWithTag("bot_hit_default").performClick()
        waitUntilOrExplain(10_000, "default bot chat empty state") {
            rule.onAllNodes(hasTestTag("chat_empty")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_empty").assertIsDisplayed()
        val keptText = "Keep my draft on refusal"
        rule.onNodeWithTag("composer_input").performTextInput(keptText)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
        waitUntilOrExplain(5_000, "refused intent snackbar on default bot chat") {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Not built yet").assertIsDisplayed()
        rule.onNodeWithText(keptText).assertIsDisplayed()
        rule.onNodeWithTag("chat_up").performClick()
        waitUntilOrExplain(5_000, "return home from default bot chat") {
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

        waitUntilOrExplain(15_000, "stored messages to load in $firstSessionTag") {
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
        waitUntilOrExplain(45_000, "reply 'Hello from the rig.' and status line cleared") {
            val conv = appState.conversation
            if (conv?.status != null ||
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
            ) {
                sawStatusLine = true
            }
            val replyItem = conv?.items?.lastOrNull { item ->
                val b = item.body
                b is ItemBody.Reply && !b.streaming && b.markdown.contains("Hello from the rig.")
            }
            conv != null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                replyItem != null &&
                rule.onAllNodes(hasTestTag("msg_${replyItem.id}")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText(prompt).assertIsDisplayed()
        rule.onNodeWithText("Hello from the rig.").assertIsDisplayed()
        assertTrue("Expected status line during the turn", sawStatusLine)

        // Return home
        rule.onNodeWithTag("chat_up").performClick()
        waitUntilOrExplain(5_000, "return home after sending message") {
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
        waitUntilOrExplain(30_000, "bots to reconnect on home after restart") {
            rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_beta")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("bot_row_default")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isEmpty()
        }

        // Disconnect forgets credentials and returns to Connect; restart stays on Connect
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        waitUntilOrExplain(5_000, "gateway sheet to open on long press") {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText(url).assertIsDisplayed()
        rule.onNodeWithText("Disconnect").assertIsDisplayed()
        rule.onNodeWithTag("gateway_disconnect").performClick()
        waitUntilOrExplain(5_000, "connect screen after disconnect") {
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
        val alphaName = botName(appState, "alpha")
        openAlphaOnHome(appState)
        val countBefore = atlasCount(appState)

        rule.onNodeWithContentDescription("New session in $alphaName › Atlas").performClick()
        waitUntilOrExplain(5_000, "draft screen to open for Atlas") {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("draft_sentence").assertIsDisplayed()
        rule.onNodeWithContentDescription(DraftPlacePolicy.botAccessibilityLabel(alphaName))
            .assertIsDisplayed()
        rule.onNodeWithContentDescription(DraftPlacePolicy.projectAccessibilityLabel("Atlas"))
            .assertIsDisplayed()

        val prompt = "[[say Started from Atlas draft.]]"
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()

        waitUntilOrExplain(15_000, "chat screen to open for newly created Atlas session") {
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
        waitUntilOrExplain(10_000, "new session $newId to appear in Atlas with incremented count") {
            rule.onAllNodes(hasTestTag("session_$newId")).fetchSemanticsNodes().isNotEmpty() &&
                atlasCount(appState) == countBefore + 1
        }
        rule.onNodeWithTag("session_$newId").assertIsDisplayed()
        openAllOfAlpha()
        rule.onNode(projectHeaderMatcher("Atlas", (countBefore + 1).toString())).assertIsDisplayed()
    }

    @Test
    fun draft_openedAtOnceAfterConnectLearnsModelAndKeepsTypedText() {
        val (url, token) = rigArgs()
        skipInStopPhase()

        val appState = appState()
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_swap_method").performClick()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_token_input").performTextInput(token)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        // Open a new-session draft the instant the first online roster arrives, before models are listed
        var sawBlankModelOnOpen = false
        val typedText = "Draft text kept while models load"
        waitUntilOrExplain(45_000, "gateway to come online and open draft immediately") {
            if (appState.connectError != null) {
                throw AssertionError("Connect failed with error=${appState.connectError}")
            }
            val online = appState.sessionMode is SessionMode.Gateway &&
                appState.roster?.bots?.any { it.id == "alpha" } == true
            if (online && appState.activeDraft == null) {
                InstrumentationRegistry.getInstrumentation().runOnMainSync {
                    if (appState.activeDraft == null) {
                        appState.openDraft(PlaceRef(botId = "alpha", projectId = null))
                        val opened = appState.activeDraft
                        if (opened != null) {
                            sawBlankModelOnOpen = opened.modelName.isBlank()
                            appState.updateDraftForPlace(opened.draft.place, typedText)
                        }
                    }
                }
            }
            appState.activeDraft != null
        }

        assertTrue(
            "Expected draft to open right after Connect before models were listed, but modelName was '${appState.activeDraft?.modelName}'",
            sawBlankModelOnOpen,
        )
        waitUntilOrExplain(10_000, "draft_screen to appear") {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        val alphaName = botName(appState, "alpha")
        rule.onNodeWithTag("draft_sentence").assertIsDisplayed()
        rule.onNodeWithContentDescription(DraftPlacePolicy.botAccessibilityLabel(alphaName))
            .assertIsDisplayed()
        rule.onNodeWithContentDescription(DraftPlacePolicy.projectAccessibilityLabel(null))
            .assertIsDisplayed()
        rule.onNodeWithText(typedText).assertIsDisplayed()

        // Wait without leaving the draft: the model chip learns the model name and typed text stays
        waitUntilOrExplain(30_000, "draft chips to show fake-model and High") {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("model_chip") and hasText("fake-model"))
                    .fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("effort_chip") and hasText("High"))
                    .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("draft_screen").assertIsDisplayed()
        rule.onNode(hasTestTag("model_chip") and hasText("fake-model")).assertIsDisplayed()
        rule.onNode(hasTestTag("effort_chip") and hasText("High")).assertIsDisplayed()
        rule.onNodeWithText(typedText).assertIsDisplayed()
    }

    @Test
    fun steer_showsAtOnceBelowReplyAndSettlesInOrderWithoutDoubles() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")
        val itemsBefore = appState.conversation!!.items.size

        val workPrompt = "Work. [[tool 30 | Checking.]] [[stream 12 0.2]]"
        sendInOpenChat(workPrompt)

        // Wait until "Checking." reply and the status line are both on screen while the tool runs
        waitUntilOrExplain(45_000, "'Checking.' and status line both on screen before steering") {
            val hasCheckingReply = appState.conversation?.items?.drop(itemsBefore)?.any { item ->
                val b = item.body
                b is ItemBody.Reply && b.markdown.contains("Checking.")
            } == true
            hasCheckingReply &&
                rule.onAllNodes(hasText("Checking.")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }

        // Send a steer while the status line shows
        val steerText = "Use the other file."
        rule.onNodeWithTag("composer_input").performTextInput(steerText)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Send as a steer").assertIsDisplayed().performClick()

        // Steer bubble shows at once below "Checking." while the turn still runs
        waitUntilOrExplain(15_000, "steer bubble and steer tag immediately below 'Checking.'") {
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

        // Wait for turn end with part1 ... part12 (30s tool + 2.4s stream + load headroom)
        waitTurnEnded(appState, expectedReplySubstring = "part12", timeoutMs = 65_000)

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

        sendInOpenChat("[[tool 25 | Checking.]] [[say First done.]]")
        waitUntilOrExplain(45_000, "'Running a command' status line before queuing") {
            appState.conversation?.status?.text == "Running a command" &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }

        // Queue two messages using the app's Queue button
        val firstQueued = "[[say First queued.]]"
        val secondQueued = "[[say Second dropped.]]"
        queueInOpenChat(firstQueued)
        waitUntilOrExplain(15_000, "first queued message in tray") {
            appState.conversation?.queue?.messages?.size == 1 &&
                rule.onAllNodes(hasText(firstQueued)).fetchSemanticsNodes().isNotEmpty()
        }

        queueInOpenChat(secondQueued)
        waitUntilOrExplain(15_000, "second queued message in tray") {
            appState.conversation?.queue?.messages?.size == 2 &&
                rule.onAllNodes(hasText(secondQueued)).fetchSemanticsNodes().isNotEmpty()
        }

        // Edit the first queued message
        val firstId = appState.conversation!!.queue.messages.first { it.text == firstQueued }.id
        val editedQueued = "[[say Edited queued.]]"
        rule.onNodeWithTag("queue_edit_$firstId").performClick()
        waitUntilOrExplain(10_000, "composer to enter edit mode for queued message $firstId") {
            appState.editingQueuedId == firstId
        }
        rule.onNodeWithTag("composer_input").performTextReplacement(editedQueued)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Save queued message").assertIsDisplayed().performClick()
        waitUntilOrExplain(15_000, "edited queued message to appear in tray") {
            appState.conversation?.queue?.messages?.any { it.text == editedQueued } == true &&
                rule.onAllNodes(hasText(editedQueued)).fetchSemanticsNodes().isNotEmpty()
        }

        // Remove the second queued message
        val secondId = appState.conversation!!.queue.messages.first { it.text == secondQueued }.id
        rule.onNodeWithTag("queue_remove_$secondId").performClick()
        waitUntilOrExplain(15_000, "removed second queued message to leave tray") {
            val msgs = appState.conversation?.queue?.messages.orEmpty()
            msgs.size == 1 && msgs[0].text == editedQueued
        }

        // Wait for all turns to end (25s tool + queued turn + load headroom)
        waitTurnEnded(appState, expectedReplySubstring = "Edited queued.", timeoutMs = 60_000)
        waitUntilOrExplain(15_000, "queue tray to clear after queued turn ends") {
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
                is ItemBody.Peer -> b.markdown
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
        waitUntilOrExplain(45_000, "stream to start with 'part1' and status line") {
            val hasStreamReply = appState.conversation?.items?.any { item ->
                val b = item.body
                b is ItemBody.Reply && b.markdown.contains("part1")
            } == true
            hasStreamReply &&
                rule.onAllNodes(hasText("part1", substring = true)).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }

        val queuedPrompt = "[[say After resume.]]"
        queueInOpenChat(queuedPrompt)
        waitUntilOrExplain(15_000, "queued message to appear in tray before Stop") {
            appState.conversation?.queue?.messages?.size == 1 &&
                rule.onAllNodes(hasTestTag("queue_tray")).fetchSemanticsNodes().isNotEmpty()
        }

        // Stop ends the turn and holds the queue
        rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed().performClick()
        waitUntilOrExplain(30_000, "turn to stop and queue to show as held with Resume") {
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
        waitTurnEnded(appState, expectedReplySubstring = "After resume.", timeoutMs = 45_000)
        waitUntilOrExplain(15_000, "queue tray to clear after Resume") {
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
        waitUntilOrExplain(45_000, "approval request card to appear") {
            appState.conversation?.request is Request.Approval &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("rm -rf ./ortzi-rig-scratch-tag", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Deny").assertIsDisplayed()
        rule.onNodeWithText("Allow once").assertIsDisplayed()
        assertCalmComposer(expectedPlaceholder = "Message ${botName(appState, "alpha")}")

        // Home shows the session under Needs you with the magenta mark
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
        waitUntilOrExplain(20_000, "Needs you row for $sessionId on Home") {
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
        waitUntilOrExplain(20_000, "approval request card after opening from Needs you") {
            appState.conversation?.request is Request.Approval &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Deny").performClick()

        // Card clears, receipt shows, and turn ends
        waitUntilOrExplain(45_000, "approval card to clear and turn to end after Deny") {
            val conv = appState.conversation
            conv != null &&
                conv.request == null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Denied ·", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Denied ·", substring = true).assertIsDisplayed()

        // Back on Home: Needs-you row is gone
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
        waitUntilOrExplain(20_000, "Needs you row for $sessionId to clear on Home") {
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
        waitUntilOrExplain(45_000, "question request card to appear") {
            appState.conversation?.request is Request.Question &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Which colour?").assertIsDisplayed()
        rule.onNodeWithText("red (Recommended)").assertIsDisplayed()
        assertCalmComposer(expectedPlaceholder = "Message ${botName(appState, "alpha")}")
        rule.onNodeWithText("blue").assertIsDisplayed().performClick()

        waitUntilOrExplain(45_000, "question card to clear, turn to end, and 'Answered: blue' receipt on screen") {
            val conv = appState.conversation
            val hasReceipt = conv?.items?.any { item ->
                val b = item.body
                b is ItemBody.Receipt && b.text == "Answered: blue"
            } == true
            conv != null &&
                conv.request == null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                hasReceipt &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Answered: blue ·", substring = true))
                    .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Answered: blue ·", substring = true).assertIsDisplayed()
    }

    @Test
    fun question_typedAnswerInCardIsAcceptedAndShowsReceipt() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        sendInOpenChat("[[ask Which colour? | red | blue]]")
        waitUntilOrExplain(45_000, "question request card to appear for typed answer") {
            appState.conversation?.request is Request.Question &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Which colour?").assertIsDisplayed()
        assertCalmComposer(expectedPlaceholder = "Message ${botName(appState, "alpha")}")
        rule.onNodeWithText("Another answer").assertIsDisplayed()

        // Type "green" in the card's "Another answer" field and send
        rule.onNodeWithTag("question_input").performTextInput("green")
        Espresso.closeSoftKeyboard()
        rule.onAllNodes(hasText("Steer", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Send as a steer")).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Stop the turn")).assertCountEquals(0)
        rule.onNodeWithContentDescription("Send the answer").assertIsDisplayed().performClick()

        waitUntilOrExplain(45_000, "question card to clear, turn to end, and 'Answered: green' receipt on screen") {
            val conv = appState.conversation
            val hasReceipt = conv?.items?.any { item ->
                val b = item.body
                b is ItemBody.Receipt && b.text == "Answered: green"
            } == true
            conv != null &&
                conv.request == null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                hasReceipt &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Answered: green ·", substring = true))
                    .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Answered: green ·", substring = true).assertIsDisplayed()
    }

    /** A session on the rig, and what he can do there with a request that waits for him. */
    private inner class Asked(ready: String) {
        val state: OrtziState
        private val seen = mutableListOf<String>()

        init {
            val (url, token) = rigArgs()
            skipInStopPhase()
            connectToRig(url, token)
            state = appState()
            createAtlasSession(state, "[[say $ready]]", expectedReply = ready)
        }

        fun ask(prompt: String, title: String) {
            sendInOpenChat(prompt)
            waitUntilOrExplain(60_000, "the card '$title'") {
                state.conversation?.request != null &&
                    rule.onAllNodes(hasText(title, substring = true)).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
            }
            Espresso.closeSoftKeyboard()
        }

        /** Types a value that is made up to where the cursor is, and sends it. */
        fun give() {
            rule.onNodeWithTag("secret_input").assertIsFocused()
            InstrumentationRegistry.getInstrumentation().sendStringSync(MADE_UP)
            rule.onNodeWithTag("secret_input").performImeAction()
        }

        /** The turn went on with his answer, and nothing that the app holds has the value. */
        fun wentOn(receipt: String, result: String) {
            waitTurnEnded(state, expectedReplySubstring = result, timeoutMs = 60_000)
            seen += receipt
            val receipts = state.conversation!!.items.mapNotNull { (it.body as? ItemBody.Receipt)?.text }
            assertEquals(seen, receipts)
            rule.onAllNodes(hasTestTag("request_card")).assertCountEquals(0)
            assertFalse(state.conversation.toString().contains(MADE_UP))
        }
    }

    // `just android-rig-test` looks on the rig whether the first key came and the second did not.
    @Test
    fun request_aKeyGoesToTheGatewayOrIsSkipped() = with(Asked("Ready for a key.")) {
        ask("[[key 1]]", "needs an API key")
        rule.onNodeWithText("RIG_EXAMPLE_API_KEY_1").assertIsDisplayed()
        give()
        wentOn("Key sent", "\"success\": true")

        ask("[[key 2]]", "needs an API key")
        rule.onNodeWithText("Skip").performClick()
        wentOn("Skipped", "rig-key-2")
    }

    @Test
    fun request_passwordsReachSudoAndTheVault() = with(Asked("Ready for a password.")) {
        // The stand-in is the one that runs, before the first command with it.
        sendInOpenChat("[[sudo]]")
        waitTurnEnded(state, expectedReplySubstring = "tools/rig/bin/sudo")

        ask("[[sudo phone]]", "needs the sudo password")
        rule.onNodeWithText("sudo cat /etc/rig-phone.conf").assertIsDisplayed()
        give()
        wentOn("Password sent", "rig-sudo: a password came")

        ask("[[vault unlock]]", "Unlock Bitwarden")
        give()
        wentOn("Password sent", "bitwarden")
    }

    @Test
    fun request_aLoginAndACodeGoToTheirPage() = with(Asked("Ready for a page.")) {
        ask("[[page login]] [[vault save_login]]", "wants to save a login")
        rule.onNodeWithTag("login_name").assertIsFocused().performTextInput("someone@example.com")
        rule.onNodeWithTag("login_password").performTextInput(MADE_UP)
        rule.onNodeWithTag("login_password").performImeAction()
        wentOn("Login sent", "someone@example.com")

        ask("[[page code]] [[vault enter_code]]", "needs a one-time code")
        give()
        wentOn("Code sent", "filled_fields")
    }

    @Test
    fun request_severalChoicesGoTogetherAndAGuardedFileIsAnEdit() = with(Asked("Ready to pick.")) {
        ask("[[pick Which ones? | Android | macOS | Linux]]", "Which ones?")
        rule.onNodeWithText("Linux").performClick()
        rule.onNodeWithText("macOS").performClick()
        rule.onNodeWithText("Send").performScrollTo().performClick()
        wentOn("Answered: macOS, Linux", "\"macOS\", \"Linux\"")

        ask("[[write AGENTS.md | A rule.]]", "wants to edit a file")
        rule.onAllNodes(hasText("Always in this session")).assertCountEquals(0)
        rule.onNodeWithText("Deny").performClick()
        wentOn("Denied", "denied by the user")
    }

    @Test
    fun approvalDeny_turnContinuesAndComposerReturnsToSteer() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        connectToRig(url, token)

        val appState = appState()
        createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        sendInOpenChat("[[run tag | About to clean.]] [[stream 20 0.3]]")
        waitUntilOrExplain(45_000, "approval request card to appear before streaming continuation") {
            appState.conversation?.request is Request.Approval &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        val alphaName = botName(appState, "alpha")
        assertCalmComposer(expectedPlaceholder = "Message $alphaName")

        rule.onNodeWithText("Deny").performClick()

        // After Deny, the card clears and the turn streams on: composer returns to steer/stop state
        waitUntilOrExplain(30_000, "composer to return to steer/stop state while stream runs after Deny") {
            val conv = appState.conversation
            conv != null &&
                conv.request == null &&
                conv.composer.turnRunning &&
                rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasContentDescription("Stop the turn")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Steer $alphaName")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed()
        rule.onNodeWithText("Steer $alphaName").assertIsDisplayed()
        rule.onNodeWithTag("status_line").assertIsDisplayed()

        // Let the streamed continuation finish cleanly
        waitTurnEnded(appState, expectedReplySubstring = "part20", timeoutMs = 45_000)
        rule.onNodeWithText("Denied ·", substring = true).assertIsDisplayed()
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
        waitUntilOrExplain(20_000, "idle session $sessionId on Home before archive swipe") {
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
        waitUntilOrExplain(15_000, "archive snackbar and session $sessionId to leave Home") {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("Archived").assertIsDisplayed()
        rule.onNodeWithTag("snackbar_undo").assertIsDisplayed().performClick()

        // Undo brings it back
        waitUntilOrExplain(15_000, "session $sessionId to return to Home after Undo") {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_$sessionId").assertIsDisplayed()

        // Make the session working, return home, and verify swipe refuses with its reason
        rule.onNodeWithTag("session_$sessionId").performClick()
        waitUntilOrExplain(15_000, "chat screen for $sessionId before starting working turn") {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        sendInOpenChat("[[tool 25 | Busy now.]]")
        waitUntilOrExplain(45_000, "'Running a command' status line in $sessionId") {
            appState.conversation?.status?.text == "Running a command" &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_up").performClick()
        waitForHome()
        waitUntilOrExplain(20_000, "working mark on $sessionId on Home") {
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
        waitUntilOrExplain(10_000, "refusal snackbar on working session swipe") {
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

        // Open the effort sheet and take Low, which closes it
        rule.onNodeWithTag("effort_chip").assertIsDisplayed().performClick()
        waitForTag("effort_low")
        rule.onNodeWithTag("effort_low").assertIsDisplayed().performClick()
        waitUntilOrExplain(10_000, "effort sheet to dismiss") {
            rule.onAllNodes(hasTestTag("effort_sheet")).fetchSemanticsNodes().isEmpty()
        }
        waitUntilOrExplain(15_000, "effort chip to show Low before restart") {
            rule.onAllNodes(hasTestTag("effort_chip") and hasText("Low"))
                .fetchSemanticsNodes().isNotEmpty()
        }

        // Allow session.mutate to settle on the gateway before full app restart
        Thread.sleep(2_500L)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()

        waitUntilOrExplain(45_000, "home to reconnect after restart in effort test") {
            rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isEmpty()
        }
        openAlphaOnHome(appState())
        waitUntilOrExplain(15_000, "session $sessionId under alpha after restart") {
            rule.onAllNodes(hasTestTag("session_$sessionId")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_$sessionId").performClick()

        // Chip shows Low after reopening from the gateway
        waitUntilOrExplain(30_000, "effort chip to show Low after restart") {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("effort_chip") and hasText("Low"))
                    .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNode(hasTestTag("effort_chip") and hasText("Low")).assertIsDisplayed()
    }

    @Test
    fun model_pickInAChatShowsWhatTheGatewayTookAndTheKeptListSurvivesRestart() {
        val (url, token) = rigArgs()
        skipInStopPhase()
        // A stock rig offers one model. A second one is added to alpha through the gateway's own
        // config endpoint, and the config is put back afterwards.
        val config = rigConfig(url, token)
        writeRigConfig(url, token, config + secondProvider(config))
        try {
            connectToRig(url, token)
            val sessionId = createAtlasSession(appState(), "[[say Ready.]]", expectedReply = "Ready.")

            openModelSheet()
            rule.onNodeWithTag("model_search_input").performTextInput(SECOND_MODEL)
            val modelId = appState().let { state ->
                state.models(SECOND_MODEL, conversationId = sessionId)
                    .matches.single { it.name == SECOND_MODEL }.id
            }
            waitForTag("model_match_$modelId")
            rule.onNodeWithTag("model_match_$modelId").performClick()
            waitForChip(SECOND_MODEL)

            // Take the rig's first model off the list. His use of it would bring it back after a
            // restart, so only the stored preferences can keep it away.
            val firstId = appState().models(FIRST_MODEL, conversationId = sessionId)
                .matches.single { it.name == FIRST_MODEL && it.kept }.id
            openModelSheet()
            rule.onNodeWithTag("model_edit_list").performClick()
            waitForTag("model_edit_$firstId")
            rule.onNodeWithTag("model_edit_$firstId").assertIsOn().performClick()
            waitUntilOrExplain(10_000, "$FIRST_MODEL to leave the list") {
                appState().models("", conversationId = sessionId, all = true)
                    .groups.flatMap { it.models }.any { it.id == firstId && !it.kept }
            }
            Espresso.pressBack()

            // Allow session.mutate to settle on the gateway before full app restart
            Thread.sleep(2_500L)
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                (rule.activity.application as OrtziApp).recreateStateForRestart()
            }
            rule.activityRule.scenario.recreate()
            rule.waitForIdle()
            waitUntilOrExplain(45_000, "home to reconnect after restart in model test") {
                rule.onAllNodes(hasTestTag("bot_row_alpha")).fetchSemanticsNodes().isNotEmpty() &&
                    rule.onAllNodes(hasTestTag("connection_bar")).fetchSemanticsNodes().isEmpty()
            }
            openAlphaOnHome(appState())
            waitForTag("session_$sessionId")
            rule.onNodeWithTag("session_$sessionId").performClick()

            // The chip now comes from the gateway's session, not from the tap.
            waitForChip(SECOND_MODEL)
            openModelSheet()
            waitForTag("model_opt_$modelId")
            rule.onAllNodes(hasTestTag("model_opt_$firstId")).assertCountEquals(0)
        } finally {
            writeRigConfig(url, token, config)
        }
    }

    private fun openModelSheet() {
        waitForTag("model_chip")
        rule.onNodeWithTag("model_chip").performClick()
        waitForTag("model_sheet")
    }

    private fun waitForTag(tag: String) {
        waitUntilOrExplain(30_000, tag) {
            rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun waitForChip(modelName: String) {
        waitUntilOrExplain(30_000, "model chip to show $modelName") {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasTestTag("model_chip") and hasText(modelName, substring = true))
                    .fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun rigConfig(url: String, token: String): String =
        JSONObject(rigRequest("GET", "$url/api/config/raw?profile=alpha", token)).getString("yaml")

    private fun writeRigConfig(url: String, token: String, yaml: String) {
        val body = JSONObject().put("yaml_text", yaml).put("profile", "alpha")
        rigRequest("PUT", "$url/api/config/raw", token, body.toString())
    }

    /** A second provider on the rig's own fake model, which answers to any model name. */
    private fun secondProvider(config: String): String {
        val baseUrl = Regex("base_url: (\\S+)").find(config)!!.groupValues[1]
        return """
            |
            |custom_providers:
            |- name: rig-second-provider
            |  base_url: $baseUrl
            |  api_key: fake
            |  discover_models: false
            |  models:
            |    $SECOND_MODEL:
            |      context_length: 131072
            |
        """.trimMargin()
    }

    private fun rigRequest(method: String, address: String, token: String, body: String? = null): String {
        val connection = URL(address).openConnection() as HttpURLConnection
        try {
            connection.requestMethod = method
            connection.setRequestProperty("X-Hermes-Session-Token", token)
            if (body != null) {
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json")
                connection.outputStream.use { it.write(body.toByteArray()) }
            }
            assertEquals("$method on the rig config", 200, connection.responseCode)
            return connection.inputStream.bufferedReader().use { it.readText() }
        } finally {
            connection.disconnect()
        }
    }

    @Test
    fun wrongToken_showsMessageAndStaysOnConnect() {
        val (url, _) = rigArgs()
        assumeTrue(
            "Skipped during stop-rig phase",
            InstrumentationRegistry.getArguments().getString(ARG_STOP_PHASE) != "true",
        )

        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_swap_method").performClick()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_token_input").performTextInput("wrong-token-for-test")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        // Wrong token must fail promptly (within 5 seconds) and name the token
        val startedMs = System.currentTimeMillis()
        waitUntilOrExplain(5_000, "wrong-token connect error within 5s") {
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

        waitUntilOrExplain(30_000, "Offline banner after stopping rig") {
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
        waitUntilOrExplain(10_000, "home_list to be displayed") {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun botName(state: OrtziState, botId: String): String =
        checkNotNull(state.roster?.bots?.firstOrNull { it.id == botId }?.name) {
            "Bot '$botId' not found in roster: ${state.roster?.bots?.map { "${it.id}=${it.name}" }}"
        }

    private fun openAlphaOnHome(state: OrtziState = appState()) {
        val alphaName = botName(state, "alpha")
        val atlasDesc = "New session in $alphaName › Atlas"
        if (rule.onAllNodes(hasContentDescription(atlasDesc))
                .fetchSemanticsNodes().isEmpty()
        ) {
            rule.onNodeWithTag("bot_toggle_alpha").performClick()
        }
        waitUntilOrExplain(10_000, "$alphaName › Atlas '+' button on Home") {
            rule.onAllNodes(hasContentDescription(atlasDesc))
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
        val alphaName = botName(state, "alpha")
        openAlphaOnHome(state)
        rule.onNodeWithContentDescription("New session in $alphaName › Atlas").performClick()
        waitUntilOrExplain(5_000, "draft_screen for Atlas") {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
        waitUntilOrExplain(25_000, "chat_screen to open after creating Atlas session") {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                state.openConversationId != null
        }
        val id = state.openConversationId!!
        if (expectedReply != null) {
            waitTurnEnded(state, expectedReplySubstring = expectedReply)
        }
        return id
    }

    private fun assertCalmComposer(expectedPlaceholder: String) {
        rule.onAllNodes(hasTestTag("status_line")).assertCountEquals(0)
        rule.onAllNodes(hasText("Steer", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Stop the turn")).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Send as a steer")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("queue_button")).assertCountEquals(0)
        rule.onNodeWithText(expectedPlaceholder).assertIsDisplayed()
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onAllNodes(hasContentDescription("Send")).assertCountEquals(0)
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

    private fun waitTurnEnded(
        state: OrtziState,
        expectedReplySubstring: String,
        timeoutMs: Long = 45_000,
    ) {
        waitUntilOrExplain(timeoutMs, "turn to end with settled reply containing '$expectedReplySubstring'") {
            val conv = state.conversation
            val replyItem = conv?.items?.lastOrNull { item ->
                val body = item.body
                body is ItemBody.Reply && !body.streaming && body.markdown.contains(expectedReplySubstring)
            }
            conv != null &&
                conv.status == null &&
                !conv.composer.turnRunning &&
                replyItem != null &&
                rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasTestTag("msg_${replyItem.id}")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun waitUntilOrExplain(
        timeoutMs: Long,
        description: String,
        condition: () -> Boolean,
    ) {
        try {
            rule.waitUntil(timeoutMs, condition)
        } catch (e: Throwable) {
            val stateSummary = try {
                describeState(appState())
            } catch (ex: Throwable) {
                "<failed to read state: ${ex.message}>"
            }
            throw AssertionError(
                "Timed out after ${timeoutMs}ms waiting for: $description\n$stateSummary",
                e,
            )
        }
    }

    private fun describeState(state: OrtziState): String {
        val conv = state.conversation
        val lastItems = conv?.items?.takeLast(4)?.map { item ->
            val bodyStr = when (val b = item.body) {
                is ItemBody.User -> "User(steer=${b.steer}, text=${b.text.take(80)})"
                is ItemBody.Reply -> "Reply(streaming=${b.streaming}, md=${b.markdown.take(80)})"
                is ItemBody.Receipt -> "Receipt(${b.text})"
                is ItemBody.Peer -> "Peer(from=${b.from}, md=${b.markdown.take(80)})"
            }
            "${item.id}:$bodyStr"
        }
        val statusStr = conv?.status?.let { "Status(text=${it.text}, steps=${it.steps.size})" }
        val composerStr = conv?.composer?.let {
            "Composer(turnRunning=${it.turnRunning}, model=${it.modelName}, effort=${it.effort})"
        }
        val queueStr = conv?.queue?.let {
            "Queue(held=${it.held}, msgs=${it.messages.map { m -> "${m.id}:${m.text.take(40)}" }})"
        }
        val needsStr = state.roster?.needsYou?.map { "${it.conversationId}:${it.asked}" }
        val snackStr = state.snackbar?.let { "Snackbar(label=${it.label}, title=${it.title}, undo=${it.undoConversationId})" }
        return buildString {
            appendLine("  sessionMode=${state.sessionMode}, connectInProgress=${state.connectInProgress}, connectError=${state.connectError}")
            appendLine("  roster.connection=${state.roster?.connection}, needsYou=$needsStr")
            appendLine("  openConversationId=${state.openConversationId}, conv.id=${conv?.id}, conv.rev=${conv?.revision}, activeDraft=${state.activeDraft != null}")
            appendLine("  status=$statusStr")
            appendLine("  composer=$composerStr")
            appendLine("  request=${conv?.request}")
            appendLine("  queue=$queueStr")
            appendLine("  last4Items=$lastItems")
            append("  snackbar=$snackStr")
        }
    }

    private fun projectHeaderMatcher(name: String, count: String): SemanticsMatcher =
        SemanticsMatcher("project header $name ($count)") { node ->
            val texts = node.config.getOrElseNullable(SemanticsProperties.Text) { null }
                ?.map { it.text }
                .orEmpty()
            name in texts && count in texts
        }

    private fun openAllOfAlpha() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_alpha"))
        rule.onNodeWithTag("see_all_alpha").performClick()
        waitForTag("all_list")
    }

    private fun connectToRig(url: String, token: String) {
        rule.onNodeWithTag("connect_screen").assertIsDisplayed()
        rule.onNodeWithTag("connect_swap_method").performClick()
        rule.onNodeWithTag("connect_address_input").performTextInput(url)
        rule.onNodeWithTag("connect_token_input").performTextInput(token)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("connect_button").performClick()

        val appState = (rule.activity.application as OrtziApp).ortziState
        try {
            rule.waitUntil(45_000) {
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
        const val ARG_USERNAME = "ortzi_rig_username"
        const val ARG_PASSWORD = "ortzi_rig_password"
        const val ARG_STOP_PHASE = "ortzi_rig_stop_phase"
        const val LOG_TAG = "OrtziRigTest"
        const val READY_FOR_STOP = "READY_FOR_STOP"
        private const val FIRST_MODEL = "fake-model"
        private const val SECOND_MODEL = "rig-second"
    }
}
