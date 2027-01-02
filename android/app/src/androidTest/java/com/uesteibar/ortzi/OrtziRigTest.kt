package com.uesteibar.ortzi

import android.view.ViewTreeObserver
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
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
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.lifecycle.Lifecycle
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.net.HttpURLConnection
import java.net.URI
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

        // 2b. When a real push daemon and fake relay are supplied by `just android-rig-test`,
        // verify device registration, presence, per-bot settings patch, and device removal on disconnect.
        val pushArgs = rigPushArgs()
        if (pushArgs != null) {
            val (daemonUrl, relayUrl, daemonToken) = pushArgs
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                appState().setPushEnvironmentForTest(
                    object : PushEnvironment {
                        override fun relayUrl(): String = relayUrl
                        override fun availability(): PushAvailability = PushAvailability.READY
                        override fun notificationsPermitted(): Boolean = true
                        override fun needsRuntimePermission(): Boolean = true
                        override fun deviceModel(): String = "Ortzi Rig Emulator"
                        override fun fetchFcmToken(onResult: (String?) -> Unit) =
                            onResult("rig-test-fcm-token")
                    },
                )
            }

            // Open Settings -> Notifications and save the push daemon address.
            rule.onNodeWithTag("home_title").performTouchInput { longClick() }
            waitUntilOrExplain(5_000, "gateway sheet to open for push setup") {
                rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
            }
            rule.onNodeWithTag("settings_notifications").performClick()
            waitUntilOrExplain(5_000, "notifications sheet to open") {
                rule.onAllNodes(hasTestTag("notifications_sheet")).fetchSemanticsNodes().isNotEmpty()
            }
            rule.onNodeWithTag("notifications_push_address_input").performTextReplacement(daemonUrl)
            Espresso.closeSoftKeyboard()
            rule.onNodeWithTag("notifications_push_address_save").performClick()

            // Wait for settings to load from GET /v1/settings and device registration via fake relay.
            waitUntilOrExplain(20_000, "alpha bot row to load from push daemon") {
                rule.onAllNodes(hasTestTag("notif_chat_alpha")).fetchSemanticsNodes().isNotEmpty()
            }
            waitUntilOrExplain(20_000, "phone device to register with push daemon") {
                val status = daemonHttp("GET", "$daemonUrl/v1/status", daemonToken)
                status?.optInt("devices", 0)?.let { it >= 1 } == true
            }

            // Presence beat from the active app reaches the daemon (verified via a second probe device).
            waitUntilOrExplain(15_000, "active phone presence to reach push daemon") {
                val probe = daemonHttp(
                    "PUT",
                    "$daemonUrl/v1/presence/00000000-0000-4000-8000-000000000099",
                    daemonToken,
                    """{"app":"mac","active":false,"open":null}""",
                )
                probe?.optBoolean("others_active", false) == true
            }

            // Toggle alpha's bot_chat off in the sheet and verify GET /v1/settings reflects it.
            rule.onNodeWithTag("notif_chat_alpha").performClick()
            waitUntilOrExplain(15_000, "alpha bot_chat=false to reach GET /v1/settings") {
                val settings = daemonHttp("GET", "$daemonUrl/v1/settings", daemonToken)
                val alpha = settings?.optJSONObject("bots")?.optJSONObject("alpha")
                alpha != null && !alpha.optBoolean("bot_chat", true)
            }

            Espresso.pressBack()
            rule.waitForIdle()
        }

        // 3. Restart signs in again with stored password credentials without showing Connect
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).recreateStateForRestart()
        }
        rule.activityRule.scenario.recreate()
        // The stored sign-in is read off the main thread, so home comes a moment later.
        waitUntilOrExplain(5_000, "home after the restart") {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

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
        if (pushArgs != null) {
            val (daemonUrl, _, daemonToken) = pushArgs
            waitUntilOrExplain(15_000, "disconnect to delete the device at the push daemon") {
                val status = daemonHttp("GET", "$daemonUrl/v1/status", daemonToken)
                status?.optInt("devices", -1) == 0
            }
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

        val appState = (rule.activity.application as OrtziApp).ortziState
        // The status line lives for a fraction of a second, and a read through the rule waits until
        // Compose is idle, which can be after the turn. So look for it in every frame that is drawn.
        var sawStatusLine = false
        val root = rule.onNodeWithTag("composer_action").fetchSemanticsNode().root as ViewRootForTest
        val look = ViewTreeObserver.OnPreDrawListener {
            sawStatusLine = sawStatusLine || root.semanticsOwner
                .getAllSemanticsNodes(mergingEnabled = false)
                .any { it.config.getOrNull(SemanticsProperties.TestTag) == "status_line" }
            true
        }
        rule.runOnUiThread { root.view.viewTreeObserver.addOnPreDrawListener(look) }
        rule.onNodeWithTag("composer_action").performClick()

        waitUntilOrExplain(45_000, "reply 'Hello from the rig.' and status line cleared") {
            val conv = appState.conversation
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
        rule.runOnUiThread { root.view.viewTreeObserver.removeOnPreDrawListener(look) }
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
        // The stored sign-in is read off the main thread, so home comes a moment later.
        waitUntilOrExplain(5_000, "home after the restart") {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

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
    fun draft_openedAtOnceAfterConnectLearnsModelAndKeepsTypedText() {
        val (url, token) = rigArgs()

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

        // Wait without leaving the draft: the composer's name learns the model and typed text stays
        waitUntilOrExplain(30_000, "the draft's name to show fake-model and High") {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("composer_name") and hasText("fake-model") and hasText("High"))
                    .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("draft_screen").assertIsDisplayed()
        rule.onNode(hasTestTag("composer_name") and hasText("fake-model") and hasText("High")).assertIsDisplayed()
        rule.onNodeWithText(typedText).assertIsDisplayed()
    }

    @Test
    fun queue_twoMessagesEditFirstRemoveSecondRunsEditedOnly() {
        val (url, token) = rigArgs()
        connectToRig(url, token)

        val appState = appState()
        val session = createAtlasSession(appState, "[[say Ready.]]", expectedReply = "Ready.")

        sendInOpenChat("[[tool 25 | Checking.]] [[say First done.]]")
        waitUntilOrExplain(45_000, "the command in the status line before queuing") {
            appState.conversation?.status?.text == "sleep 25 && echo rig-tool-finished" &&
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
                is ItemBody.Ran -> b.markdown
                is ItemBody.Subagents -> b.subagents.joinToString { it.goal }
                is ItemBody.Worked -> b.line
                is ItemBody.Failed -> b.reason
                is ItemBody.Page -> b.page.label
            }
        }
        assertTrue("Expected Edited queued. in transcript:\n$allText", allText.contains("Edited queued."))
        assertFalse("Removed message must never appear:\n$allText", allText.contains("Second dropped"))
        assertFalse("Original unedited text must never appear:\n$allText", allText.contains("First queued"))

        aRefusedMessageGoesOnSendAgain(url, token, session)
        aFailedTurnSaysWhy()
    }

    /** A message that Hermes has no room for keeps its bubble, and "Send again" sends it. */
    private fun aRefusedMessageGoesOnSendAgain(url: String, token: String, session: String) {
        val appState = appState()
        sendInOpenChat("[[tool 25 | Checking.]]")
        waitUntilOrExplain(45_000, "the command in the status line") {
            appState.conversation?.status?.text == "sleep 25 && echo rig-tool-finished"
        }
        // As many as Hermes holds for one session.
        fillQueue(url, token, session, "alpha", held = 32)

        val refused = "[[say One too many.]]"
        queueInOpenChat(refused)
        waitUntilOrExplain(30_000, "the refused message") {
            appState.conversation?.items.orEmpty().any {
                (it.body as? ItemBody.User)?.notSent?.reason == "Too many messages are waiting"
            }
        }

        // The first line of the held messages answers for them all. Until they run, their tray has
        // the screen, and then their one long bubble takes the refused message out of view.
        waitTurnEnded(appState, expectedReplySubstring = "Held 0.", timeoutMs = 60_000)
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasText("Send again"))
        rule.onNode(hasText("Not sent · Too many messages are waiting"), useUnmergedTree = true)
            .assertIsDisplayed()
        rule.onNodeWithText("Send again").performClick()
        waitTurnEnded(appState, expectedReplySubstring = "One too many.")
        rule.onAllNodes(hasText("Not sent", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasText(refused)).assertCountEquals(1)
    }

    /** A turn whose model call fails leaves one line, and a press shows what the provider said. */
    private fun aFailedTurnSaysWhy() {
        val appState = appState()
        sendInOpenChat("[[fail 429 | Your usage limit has been reached. | 7200]]")
        waitUntilOrExplain(45_000, "the line of the failed turn") {
            appState.conversation?.items?.lastOrNull()?.body is ItemBody.Failed &&
                appState.conversation?.status == null
        }

        rule.onNode(hasText("Failed · custom is rate limiting · resets", substring = true), useUnmergedTree = true)
            .assertIsDisplayed()
        // No sentence of the error stands as a reply.
        rule.onAllNodes(hasText("HTTP 429", substring = true)).assertCountEquals(0)

        val line = checkNotNull(appState.conversation?.items?.lastOrNull()?.id)
        rule.onNodeWithTag("failed_toggle_$line").performClick()
        rule.onNode(hasText("HTTP 429: Your usage limit has been reached."), useUnmergedTree = true)
            .assertIsDisplayed()
    }

    private fun appState(): OrtziState =
        (rule.activity.application as OrtziApp).ortziState

    private fun waitForHome() {
        waitUntilOrExplain(10_000, "home_list to be displayed") {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun waitForTag(tag: String) {
        waitUntilOrExplain(30_000, tag) {
            rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()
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
                is ItemBody.Ran -> "Ran(${b.command}, md=${b.markdown.take(80)})"
                is ItemBody.Subagents -> "Subagents(${b.subagents.joinToString { "${it.goal} ${it.state}" }})"
                is ItemBody.Worked -> "Worked(${b.line})"
                is ItemBody.Failed -> "Failed(${b.reason}, ${b.said.take(80)})"
                is ItemBody.Page -> "Page(${b.page.label})"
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
        // By the menu: alpha has no "See all" row when its drop-down has every session.
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_alpha"))
        rule.onNodeWithTag("bot_hit_alpha").performTouchInput { longClick() }
        waitForTag("menu_see_all")
        rule.onNodeWithTag("menu_see_all").performClick()
        waitForTag("all_list")
    }

    @Test
    fun aStartShowsTheKeptRosterWhileTheGatewayIsAway_andDisconnectDeletesIt() {
        val (url, token) = rigArgs()
        val app = rule.activity.application as OrtziApp
        val kept = File(
            InstrumentationRegistry.getInstrumentation().targetContext.noBackupFilesDir,
            "roster.json",
        )
        fun shows(tag: String) =
            rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()
        fun awayAndBack() {
            rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
            rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
            rule.waitForIdle()
        }

        val gateway = URI(url)
        Way(gateway.host, gateway.port).use { way ->
            connectToRig(way.url, token)
            val alpha = appState().roster!!.bots.first { it.id == "alpha" }.chat.conversationId
            waitUntilOrExplain(10_000, "the roster to be kept") {
                kept.exists() && alpha in kept.readText()
            }

            // A start while the gateway cannot be reached: the bots are there from the file.
            way.cut()
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                app.recreateStateForRestart()
            }
            rule.activityRule.scenario.recreate()
            waitUntilOrExplain(2_000, "the kept bots") { shows("bot_row_alpha") }
            waitUntilOrExplain(10_000, "the strip to say offline") { shows("connection_bar") }

            rule.onNodeWithTag("bot_hit_alpha").performClick()
            waitUntilOrExplain(5_000, "the chat to say that it waits") {
                rule.onAllNodes(hasText("This chat opens when the gateway answers."))
                    .fetchSemanticsNodes().isNotEmpty()
            }
            // Each return has its seconds of "connecting" before it is offline again.
            awayAndBack()
            waitUntilOrExplain(10_000, "the chat to say again that it waits") {
                rule.onAllNodes(hasText("This chat opens when the gateway answers."))
                    .fetchSemanticsNodes().isNotEmpty()
            }

            way.restore()
            awayAndBack()
            waitUntilOrExplain(40_000, "the chat to open once the gateway answers") {
                shows("chat_screen")
            }

            // A return neither loses the open chat nor what he has typed.
            rule.onNodeWithTag("composer_input").performTextInput("A draft that stays")
            Espresso.closeSoftKeyboard()
            awayAndBack()
            waitForTag("chat_screen")
            rule.onNodeWithText("A draft that stays").assertIsDisplayed()

            rule.onNodeWithTag("chat_up").performClick()
            waitForHome()
            rule.onNodeWithTag("home_title").performTouchInput { longClick() }
            waitForTag("gateway_sheet")
            rule.onNodeWithTag("gateway_disconnect").performClick()
            waitForTag("connect_screen")
            waitUntilOrExplain(5_000, "the kept roster to be deleted") { !kept.exists() }
        }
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

    private fun rigPushArgs(): Triple<String, String, String>? {
        val args = InstrumentationRegistry.getArguments()
        val daemonUrl = args.getString(ARG_DAEMON_URL)
        val relayUrl = args.getString(ARG_RELAY_URL)
        val daemonToken = args.getString(ARG_DAEMON_TOKEN)
        if (daemonUrl.isNullOrBlank() || relayUrl.isNullOrBlank() || daemonToken.isNullOrBlank()) {
            return null
        }
        return Triple(daemonUrl, relayUrl, daemonToken)
    }

    private fun daemonHttp(
        method: String,
        url: String,
        token: String,
        body: String? = null,
    ): JSONObject? {
        return try {
            val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 5_000
                readTimeout = 5_000
                setRequestProperty("Authorization", "Bearer $token")
                if (body != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
            }
            if (body != null) {
                conn.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            }
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader()?.use { it.readText() }.orEmpty()
            conn.disconnect()
            if (code in 200..299 && text.isNotBlank()) JSONObject(text) else null
        } catch (_: Throwable) {
            null
        }
    }

    companion object {
        const val ARG_URL = "ortzi_rig_url"
        const val ARG_TOKEN = "ortzi_rig_token"
        const val ARG_USERNAME = "ortzi_rig_username"
        const val ARG_PASSWORD = "ortzi_rig_password"
        const val ARG_DAEMON_URL = "ortzi_rig_daemon_url"
        const val ARG_RELAY_URL = "ortzi_rig_relay_url"
        const val ARG_DAEMON_TOKEN = "ortzi_rig_daemon_token"
    }
}
