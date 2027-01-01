package com.uesteibar.ortzi

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziTranscriptTest : TranscriptScreen() {
    @Test
    fun point2_afterSendWholeBubbleAboveComposer_streamingFollowsAtBottomAndDoesNotPullWhenScrolledUp() {
        openBotChat("civic")

        // Build real multi-screen history in the fixture backend so sending happens on a full transcript
        for (i in 1..6) {
            val msg = "Prior turn #$i\nLine two\nLine three"
            rule.onNodeWithTag("composer_input").performTextInput(msg)
            Espresso.closeSoftKeyboard()
            rule.onNodeWithTag("composer_action").performClick()
            rule.waitUntil(5_000) {
                rule.onAllNodes(hasText("Prior turn #$i", substring = true)).fetchSemanticsNodes().isNotEmpty()
            }
        }
        rule.waitUntil(8_000) {
            rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty()
        }

        // Send a tall multi-line message: whole bubble must be completely above the composer
        val tallPrompt = "Line 1 of sent bubble\nLine 2 of sent bubble\nLine 3 of sent bubble\nLine 4 of sent bubble\nLine 5 of sent bubble"
        rule.onNodeWithTag("composer_input").performTextInput(tallPrompt)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(tallPrompt)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.awaitStill()
        val sentBounds = rule.onNodeWithText(tallPrompt).fetchSemanticsNode().boundsInRoot
        val composerBounds = rule.onNodeWithTag("composer_box").fetchSemanticsNode().boundsInRoot
        val listBounds = rule.onNodeWithTag("transcript_list").fetchSemanticsNode().boundsInRoot
        assertTrue(
            "Expected whole sent bubble (${sentBounds.top}..${sentBounds.bottom}) inside transcript above composer (${listBounds.top}..${composerBounds.top})",
            sentBounds.top >= listBounds.top - 1f && sentBounds.bottom <= composerBounds.top + 1f,
        )

        // Wait for the fixture turn to settle before applying deterministic streaming patches
        rule.waitUntil(8_000) {
            rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isEmpty()
        }

        // While pinned at bottom, streaming growth keeps the newest reply in view above the composer
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            val rev1 = conv.revision + 1UL
            val rev2 = conv.revision + 2UL
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = rev1,
                        change = Change.ItemAdded(
                            Item(
                                id = "stream_pinned",
                                timeMs = 1_700_000_100_000L,
                                body = ItemBody.Reply("Start of streaming reply.", streaming = true, to = null),
                            ),
                        ),
                    ),
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = rev2,
                        change = Change.TextAppended(
                            itemId = "stream_pinned",
                            text = "\n\nMore streamed paragraphs.\n\nFinal streamed tail line.",
                        ),
                    ),
                ),
            )
        }
        rule.waitForIdle()
        val streamedBounds = rule.onNodeWithText("Final streamed tail line.", substring = true)
            .fetchSemanticsNode().boundsInRoot
        assertTrue(
            "Expected streamed tail bottom (${streamedBounds.bottom}) <= composer top (${composerBounds.top})",
            streamedBounds.bottom <= composerBounds.top + 1f,
        )

        // Scroll up well away from the bottom
        repeat(4) {
            rule.onNodeWithTag("transcript_list").performTouchInput {
                swipeDown(startY = height * 0.25f, endY = height * 0.85f, durationMillis = 200L)
            }
            rule.waitForIdle()
        }
        // Confirm the newest streamed item is now off-screen below
        rule.onAllNodes(hasText("Final streamed tail line.", substring = true)).assertCountEquals(0)
        val anchorBefore = visibleTranscriptItems().first()

        // New streaming chunks and a new reply arrive while scrolled up -> must NOT pull down
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            val rev1 = conv.revision + 1UL
            val rev2 = conv.revision + 2UL
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = rev1,
                        change = Change.TextAppended(
                            itemId = "stream_pinned",
                            text = "\n\nExtra words streamed while reading above.",
                        ),
                    ),
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = rev2,
                        change = Change.ItemAdded(
                            Item(
                                id = "below_while_reading",
                                timeMs = 1_700_000_200_000L,
                                body = ItemBody.Reply("Brand new reply below while scrolled up.", streaming = false, to = null),
                            ),
                        ),
                    ),
                ),
            )
        }
        rule.waitForIdle()

        // Must still be scrolled up showing the same anchor message, NOT pulled down to new reply
        rule.onAllNodes(hasText("Brand new reply below while scrolled up.")).assertCountEquals(0)
        rule.onNodeWithTag(anchorBefore.tag).assertIsDisplayed()
    }
}
