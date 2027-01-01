package com.uesteibar.ortzi

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziAndroid15Test : Android15Screen() {
    @Test
    fun chatText_longPressSelectsAndCopies_withoutBreakingPeerToggleOrLinks() {
        val clipboard = rule.activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            clipboard.setPrimaryClip(ClipData.newPlainText("clear", ""))
        }

        rule.onNodeWithTag("bot_hit_orbit").performClick()
        rule.waitUntil(5_000) {
            appState().conversation?.id == "c_orbit"
        }
        rule.waitForIdle()

        val conv = checkNotNull(appState().conversation)
        val peerItem = checkNotNull(conv.items.firstOrNull { it.body is ItemBody.Peer })

        // 1. Long press on a bot reply starts system text selection and Copy puts selected text on clipboard
        rule.onNodeWithText("Yes. I moved it to 15:00.", useUnmergedTree = true).performTouchInput {
            longClick(center)
        }
        rule.waitUntil(5_000) {
            clickSystemAction("Copy")
        }
        var copiedFromReply = ""
        rule.waitUntil(5_000) {
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                copiedFromReply = clipboard.primaryClip?.getItemAt(0)?.text?.toString().orEmpty()
            }
            copiedFromReply.isNotEmpty()
        }
        assertTrue(
            "Expected clipboard to hold selected reply word, got '$copiedFromReply'",
            "Yes. I moved it to 15:00.".contains(copiedFromReply),
        )

        // 2. Long press on a user bubble also starts selection and copies text
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            clipboard.setPrimaryClip(ClipData.newPlainText("clear", ""))
        }
        rule.onNodeWithText("How is the Ortzi research going?", useUnmergedTree = true).performTouchInput {
            longClick(center)
        }
        rule.waitUntil(5_000) {
            clickSystemAction("Copy")
        }
        var copiedFromUser = ""
        rule.waitUntil(5_000) {
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                copiedFromUser = clipboard.primaryClip?.getItemAt(0)?.text?.toString().orEmpty()
            }
            copiedFromUser.isNotEmpty()
        }
        assertTrue(
            "Expected clipboard to hold selected user word, got '$copiedFromUser'",
            "How is the Ortzi research going?".contains(copiedFromUser),
        )

        // 3. Peer toggle still opens/closes on tap, and text inside opened peer block can be selected
        rule.onNodeWithTag("peer_toggle_${peerItem.id}").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("peer_body_${peerItem.id}")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.waitForIdle()
        captureShot("ortzi-i3-15-chat-type.png")
        val peerMarkdown = (peerItem.body as ItemBody.Peer).markdown
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            clipboard.setPrimaryClip(ClipData.newPlainText("clear", ""))
        }
        rule.onNodeWithText(peerMarkdown, substring = true, useUnmergedTree = true).performTouchInput {
            longClick(center)
        }
        rule.waitUntil(5_000) {
            clickSystemAction("Copy")
        }
        var copiedFromPeer = ""
        rule.waitUntil(5_000) {
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                copiedFromPeer = clipboard.primaryClip?.getItemAt(0)?.text?.toString().orEmpty()
            }
            copiedFromPeer.isNotEmpty()
        }
        assertTrue(
            "Expected clipboard to hold selected peer text, got '$copiedFromPeer'",
            peerMarkdown.contains(copiedFromPeer),
        )

        // Peer toggle closes cleanly on second tap
        rule.onNodeWithTag("peer_toggle_${peerItem.id}").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("peer_body_${peerItem.id}")).fetchSemanticsNodes().isEmpty()
        }

        // 4. Plain http/https links in a user bubble still carry LinkAnnotation.Url inside SelectionContainer
        val url = "https://example.org/selection/check"
        rule.onNodeWithTag("composer_input").performTextInput("Open $url")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(url, substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        val linkNode = rule.onNodeWithText(url, substring = true).fetchSemanticsNode()
        val annotated = linkNode.config[SemanticsProperties.Text].first { it.text.contains(url) }
        val links = annotated.getLinkAnnotations(0, annotated.length)
        assertEquals(1, links.size)
        assertEquals(url, (links[0].item as androidx.compose.ui.text.LinkAnnotation.Url).url)
    }
}
