package com.uesteibar.ortzi

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part

/**
 * "Copy message" as TalkBack offers it. The selection menu and its entry are the system's,
 * so the emulator proves those.
 */
@RunWith(AndroidJUnit4::class)
class OrtziCopyMessageTest : TranscriptScreen() {

    private fun say(id: String, body: ItemBody) {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val state = appState()
            val conversation = checkNotNull(state.conversation)
            state.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conversation.id,
                        revision = conversation.revision + 1UL,
                        change = Change.ItemAdded(Item(id = id, timeMs = 1_700_000_000_000L, body = body)),
                    ),
                ),
            )
        }
        rule.waitForIdle()
    }

    private fun his(text: String, voiceSeconds: UInt? = null) =
        ItemBody.User(text = text, steer = false, voiceSeconds = voiceSeconds, files = emptyList())

    private fun within(id: String, words: String): SemanticsMatcher =
        hasText(words, substring = true) and hasAnyAncestor(hasTestTag("msg_$id"))

    /** Does what TalkBack does with the action, and answers what the clipboard then holds. */
    private fun copiedFrom(id: String, words: String, unmerged: Boolean = true): String {
        val clipboard = rule.activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText(null, ""))
        val node = rule.onNode(within(id, words), useUnmergedTree = unmerged).fetchSemanticsNode()
        val action = node.config.getOrNull(SemanticsActions.CustomActions).orEmpty()
            .single { it.label == "Copy message" }
        rule.runOnUiThread { assertTrue(action.action()) }
        return clipboard.primaryClip?.getItemAt(0)?.text?.toString().orEmpty()
    }

    private val offersCopy = SemanticsMatcher("offers Copy message") { node ->
        node.config.getOrNull(SemanticsActions.CustomActions).orEmpty().any { it.label == "Copy message" }
    }

    private fun offersIn(tag: String): Int = rule
        .onAllNodes(offersCopy and hasAnyAncestor(hasTestTag(tag)), useUnmergedTree = true)
        .fetchSemanticsNodes().size

    @Test
    fun aReplyOffersItsWholeMarkdown() {
        openBotChat("civic")
        val markdown = "## Plan\n\nBuy the **cheap** one:\n\n- \$x^2\$ of them"
        say("said", ItemBody.Reply(markdown, streaming = false, to = null))

        assertEquals(markdown, copiedFrom("said", "Plan"))
        assertEquals(markdown, copiedFrom("said", "cheap"))
    }

    @Test
    fun aReplyOfATableOrOnlyFilesOffersItToo() {
        openBotChat("civic")
        val table = "| City | Nights |\n| --- | --- |\n| Lyon | 2 |"
        say("table", ItemBody.Reply(table, streaming = false, to = null))
        val file = FileRef("f", "notes.txt", "", FileKind.FILE, 12u, null, false, null)
        say("sent", ItemBody.Reply("notes.txt", parts = listOf(Part.File(file)), streaming = false, to = null))

        assertEquals(table, copiedFrom("table", "Lyon"))
        // A chip is one thing to TalkBack, so the action is on the chip and not on its name.
        assertEquals("notes.txt", copiedFrom("sent", "notes.txt", unmerged = false))
    }

    @Test
    fun hisMessageOffersHisWords() {
        openBotChat("civic")
        say("mine", his("Book the *early* train"))

        assertEquals("Book the *early* train", copiedFrom("mine", "early"))
    }

    @Test
    fun aVoiceNoteOffersItsTranscript() {
        openBotChat("civic")
        say("note", his("Call the plumber on Monday", voiceSeconds = 4u))

        assertEquals("Call the plumber on Monday", copiedFrom("note", "plumber"))
    }

    @Test
    fun whatHasNoWordsOfAMessageDoesNotOfferIt() {
        openBotChat("orbit")
        val peer = checkNotNull(appState().conversation).items.first { it.body is ItemBody.Peer }
        rule.onNodeWithTag("peer_toggle_${peer.id}").performClick()
        rule.waitForIdle()
        say(
            "files",
            ItemBody.User(
                text = "",
                steer = false,
                voiceSeconds = null,
                files = listOf(
                    FileRef("f", "notes.txt", "", FileKind.FILE, 12u, null, false, null),
                ),
            ),
        )

        rule.onNodeWithTag("peer_body_${peer.id}").assertExists()
        assertEquals(0, offersIn("peer_body_${peer.id}"))
        rule.onNodeWithTag("msg_files").assertExists()
        assertEquals(0, offersIn("msg_files"))
    }

    @Test
    fun aWidgetReplyCopiesTheBotsWordsAndAPageCardDoesNotOfferCopy() {
        val state = appState()
        state.widgets.seal = {}
        InstrumentationRegistry.getInstrumentation().runOnMainSync { state.openConversation("s_ortzi_shape") }
        rule.waitUntil(10_000L) { state.conversation?.id == "s_ortzi_shape" }
        val items = checkNotNull(state.conversation).items
        val widgetReply = items.first { item ->
            (item.body as? ItemBody.Reply)?.parts?.any { it is Part.Widget } == true
        }
        val pageItem = items.first { it.body is ItemBody.Page }
        val expected = "Quieter than it looks: one day does most of the work.\n\nruns.html\n\nI made the dashboard mockup as a page:"
        val list = rule.onNodeWithTag("transcript_list")

        list.performScrollToNode(hasTestTag("msg_${widgetReply.id}"))
        assertEquals(expected, copiedFrom(widgetReply.id, "Quieter than it looks"))

        val clipboard = rule.activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText(null, ""))
        val widgetNode = rule.onNodeWithTag("widget_runs.html", useUnmergedTree = true).fetchSemanticsNode()
        val action = widgetNode.config.getOrNull(SemanticsActions.CustomActions).orEmpty()
            .single { it.label == "Copy message" }
        rule.runOnUiThread { assertTrue(action.action()) }
        val fromWidget = clipboard.primaryClip?.getItemAt(0)?.text?.toString().orEmpty()
        assertEquals(expected, fromWidget)
        assertFalse(fromWidget.contains("<"))
        assertFalse(fromWidget.contains("/srv/"))

        list.performScrollToNode(hasTestTag("msg_${pageItem.id}"))
        rule.onNodeWithTag("msg_${pageItem.id}").assertExists()
        assertEquals(0, offersIn("msg_${pageItem.id}"))
    }
}
