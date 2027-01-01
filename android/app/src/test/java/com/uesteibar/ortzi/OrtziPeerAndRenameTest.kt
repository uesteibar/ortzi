package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziPeerAndRenameTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun captureShot(fileName: String) {
        val pfd = InstrumentationRegistry.getInstrumentation()
            .uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$fileName")
        pfd.use {
            android.os.ParcelFileDescriptor.AutoCloseInputStream(it).readBytes()
        }
    }

    @Test
    fun peerMessage_closedByDefault_opensAndClosesInPlace_andReplyShowsRepliedToLine() {
        rule.onNodeWithTag("bot_hit_orbit").performClick()
        rule.waitUntil(5_000) {
            appState().conversation?.id == "c_orbit"
        }
        rule.waitForIdle()

        val conv = checkNotNull(appState().conversation)
        val peerItem = conv.items.firstOrNull { it.body is ItemBody.Peer }
        val replyToItem = conv.items.firstOrNull { (it.body as? ItemBody.Reply)?.to != null }
        assertNotNull("Expected c_orbit fixture to include a Peer item", peerItem)
        assertNotNull("Expected c_orbit fixture to include a Reply with to", replyToItem)

        val peerId = peerItem!!.id
        val peerBody = peerItem.body as ItemBody.Peer
        val replyId = replyToItem!!.id
        val replyBody = replyToItem.body as ItemBody.Reply

        // Peer item starts closed by default and is never rendered as a user bubble
        rule.onNodeWithTag("peer_toggle_$peerId").assertIsDisplayed()
        rule.onNodeWithText("Message from ${peerBody.from}").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("peer_body_$peerId")).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("user_bubble_$peerId")).assertCountEquals(0)
        rule.onAllNodes(hasText(peerBody.markdown, substring = true)).assertCountEquals(0)

        // Reply with `to` shows the quiet grey "Replied to <to>" line directly above the whole reply
        val replyToNode = rule.onNodeWithTag("reply_to_$replyId", useUnmergedTree = true)
            .assertIsDisplayed()
            .fetchSemanticsNode()
        rule.onNodeWithText("Replied to ${replyBody.to}").assertIsDisplayed()
        val replyTextNode = rule.onNodeWithText(replyBody.markdown, substring = true)
            .assertIsDisplayed()
            .fetchSemanticsNode()
        assertTrue(
            "Expected 'Replied to' line above reply text (${replyToNode.boundsInRoot.bottom} <= ${replyTextNode.boundsInRoot.top})",
            replyToNode.boundsInRoot.bottom <= replyTextNode.boundsInRoot.top + 1f,
        )

        // First press opens the peer message in place as markdown in a sunk block under the line
        rule.onNodeWithTag("peer_toggle_$peerId").performClick()
        rule.waitForIdle()
        rule.onNodeWithTag("peer_body_$peerId").assertIsDisplayed()
        rule.onNodeWithText(peerBody.markdown, substring = true).assertIsDisplayed()
        captureShot("ortzi-i3-13-peer-open.png")

        // Second press closes it in place
        rule.onNodeWithTag("peer_toggle_$peerId").performClick()
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("peer_body_$peerId")).assertCountEquals(0)
        rule.onAllNodes(hasText(peerBody.markdown, substring = true)).assertCountEquals(0)
    }

    @Test
    fun renameSession_worksAndRefusedShowsError_andBotChatDoesNotOfferRename() {
        // 1. Bot chat cannot be renamed: long-press sheet on a bot row must not offer Rename
        rule.onNodeWithTag("bot_hit_orbit").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("row_menu_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("menu_open").assertIsDisplayed()
        rule.onNodeWithTag("menu_new_session").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("menu_rename")).assertCountEquals(0)
        Espresso.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("row_menu_sheet")).fetchSemanticsNodes().isEmpty()
        }

        // 2. Long press on a session row offers Rename and Archive
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer366")).fetchSemanticsNodes().isNotEmpty()
        }
        val originalTitle = checkNotNull(
            appState().roster?.bots?.first { it.id == "orbit" }
                ?.projects?.flatMap { it.sessions }
                ?.firstOrNull { it.conversationId == "s_mer366" }
                ?.title,
        )

        rule.onNodeWithTag("session_s_mer366").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("menu_rename")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("menu_rename").assertIsDisplayed()
        rule.onNodeWithTag("menu_archive").assertIsDisplayed()

        // 3. Open rename dialog: text field holds current title selected; blank title is refused by core
        rule.onNodeWithTag("menu_rename").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("rename_dialog")).fetchSemanticsNodes().isNotEmpty()
        }
        val inputNode = rule.onNodeWithTag("rename_input").assertIsDisplayed().fetchSemanticsNode()
        val initialSelection = inputNode.config[SemanticsProperties.TextSelectionRange]
        assertEquals(0, initialSelection.start)
        assertEquals(originalTitle.length, initialSelection.end)
        rule.onNodeWithTag("rename_cancel").assertIsDisplayed()
        rule.onNodeWithTag("rename_confirm").assertIsDisplayed()
        captureShot("ortzi-i3-13-rename-dialog.png")

        // Clear to whitespace and submit -> refused by core, shows snackbar reason, keeps old title
        rule.onNodeWithTag("rename_input").performTextReplacement("   ")
        rule.onNodeWithTag("rename_confirm").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("A session needs a name").assertIsDisplayed()
        val titleAfterRefused = appState().roster?.bots?.first { it.id == "orbit" }
            ?.projects?.flatMap { it.sessions }
            ?.firstOrNull { it.conversationId == "s_mer366" }
            ?.title
        assertEquals(originalTitle, titleAfterRefused)

        // 4. Rename that works: updates session row title and open conversation title
        rule.onNodeWithTag("session_s_mer366").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("menu_rename")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("menu_rename").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("rename_dialog")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("rename_input").performTextClearance()
        rule.onNodeWithTag("rename_input").performTextInput("Saved views cleanup")
        rule.onNodeWithTag("rename_confirm").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Saved views cleanup")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Saved views cleanup").assertIsDisplayed()

        // Open the renamed session and verify TitleChanged patch updates the open conversation top bar
        rule.onNodeWithTag("session_s_mer366").performClick()
        rule.waitUntil(5_000) {
            appState().conversation?.id == "s_mer366"
        }
        rule.onNodeWithText("Saved views cleanup").assertIsDisplayed()

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val open = checkNotNull(st.conversation)
            st.deliverPatchAsCoreForTest(
                ConversationPatch(
                    conversationId = open.id,
                    revision = open.revision + 1UL,
                    change = Change.TitleChanged("Saved views v2"),
                ),
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Saved views v2")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Saved views v2").assertIsDisplayed()
    }
}
