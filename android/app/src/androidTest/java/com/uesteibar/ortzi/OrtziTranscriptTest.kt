package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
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
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.lifecycle.Lifecycle
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziTranscriptTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun openBotChat(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_$botId"))
        rule.onNodeWithTag("bot_hit_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun appendTallHistory(count: Int, prefix: String = "History") {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            var rev = conv.revision
            val patches = mutableListOf<ConversationPatch>()
            for (i in 1..count) {
                rev += 1UL
                val body = if (i % 2 == 1) {
                    ItemBody.User(
                        text = "$prefix user message #$i\nLine two of message #$i\nLine three for height.",
                        steer = false,
                        voiceSeconds = null,
                        files = emptyList(),
                    )
                } else {
                    ItemBody.Reply(
                        markdown = "$prefix reply #$i first paragraph with enough text to wrap across multiple lines on a phone screen.\n\n" +
                            "- Detail item A for reply #$i\n" +
                            "- Detail item B for reply #$i\n\n" +
                            "Closing sentence for reply #$i.",
                        streaming = false,
                        to = null,
                    )
                }
                patches.add(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = rev,
                        change = Change.ItemAdded(
                            Item(
                                id = "${prefix.lowercase()}_$i",
                                timeMs = 1_700_000_000_000L + i * 1_000L,
                                body = body,
                            ),
                        ),
                    ),
                )
            }
            st.applyTestPatches(patches)
        }
        rule.waitForIdle()
    }

    @Test
    fun point1_longConversationOpensAtNewestMessageAboveComposer() {
        openBotChat("civic")

        // Build a multi-screen transcript in the real fixture backend by sending 10 messages
        for (i in 1..10) {
            val msg = "Turn $i: first line of prompt\nSecond line of prompt\nThird line of prompt"
            rule.onNodeWithTag("composer_input").performTextInput(msg)
            Espresso.closeSoftKeyboard()
            rule.onNodeWithTag("composer_action").performClick()
            rule.waitUntil(5_000) {
                rule.onAllNodes(hasText("Turn $i:", substring = true)).fetchSemanticsNodes().isNotEmpty()
            }
        }

        // Return home and re-open Civic fresh
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        openBotChat("civic")

        // Immediately at the newest message (Turn 10), completely above composer, no go-to-bottom button
        val newestNode = rule.onNodeWithText("Turn 10:", substring = true).fetchSemanticsNode()
        val composerNode = rule.onNodeWithTag("composer_box").fetchSemanticsNode()
        assertTrue(
            "Expected newest message bottom (${newestNode.boundsInRoot.bottom}) <= composer top (${composerNode.boundsInRoot.top})",
            newestNode.boundsInRoot.bottom <= composerNode.boundsInRoot.top + 1f,
        )
        rule.onAllNodes(hasTestTag("go_to_bottom")).assertCountEquals(0)
        // Oldest Turn 1 is scrolled off-screen above
        rule.onAllNodes(hasText("Turn 1:", substring = true)).assertCountEquals(0)
    }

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

    @Test
    fun point3_goToBottomShowsAfterOneScreenCarriesDotOnNewArrivalAndScrollsToBottom() {
        openBotChat("civic")
        appendTallHistory(20, prefix = "Scroll")

        // At bottom: button is hidden
        rule.onAllNodes(hasTestTag("go_to_bottom")).assertCountEquals(0)

        // Scroll up more than one screen
        repeat(5) {
            rule.onNodeWithTag("transcript_list").performTouchInput {
                swipeDown(startY = height * 0.20f, endY = height * 0.90f, durationMillis = 200L)
            }
            rule.waitForIdle()
        }

        // Go-to-bottom button appears without unread dot initially, >= 48dp target, above composer at right
        rule.onNodeWithTag("go_to_bottom").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("go_to_bottom_dot"), useUnmergedTree = true).assertCountEquals(0)
        val density = rule.activity.resources.displayMetrics.density
        val btnNode = rule.onNodeWithTag("go_to_bottom").fetchSemanticsNode()
        assertTrue("Expected go_to_bottom width >= 48dp", btnNode.layoutInfo.width / density >= 47.9f)
        assertTrue("Expected go_to_bottom height >= 48dp", btnNode.layoutInfo.height / density >= 47.9f)
        val composerBounds = rule.onNodeWithTag("composer_box").fetchSemanticsNode().boundsInRoot
        assertTrue(
            "Expected go_to_bottom above composer (${btnNode.boundsInRoot.bottom} <= ${composerBounds.top})",
            btnNode.boundsInRoot.bottom <= composerBounds.top + 1f,
        )

        // New message arrives below -> ink dot appears on the button
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = conv.revision + 1UL,
                        change = Change.ItemAdded(
                            Item(
                                id = "arrived_below",
                                timeMs = 1_700_000_300_000L,
                                body = ItemBody.Reply("Arrived while you were reading above.", streaming = false, to = null),
                            ),
                        ),
                    ),
                ),
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("go_to_bottom_dot"), useUnmergedTree = true)
                .fetchSemanticsNodes().isNotEmpty()
        }

        // One tap scrolls back to bottom and hides the button
        rule.onNodeWithTag("go_to_bottom").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("go_to_bottom")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Arrived while you were reading above.")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Arrived while you were reading above.").assertIsDisplayed()
    }

    @Test
    fun point4_statusLineIsPlainAndOpensNothing() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty()
        }

        // Status line stays visible with working mark, label, and elapsed time, but is NOT a button
        val statusNode = rule.onNodeWithTag("status_line").assertIsDisplayed().fetchSemanticsNode()
        assertFalse(
            "Status line must not have a click action",
            hasClickAction().matches(statusNode),
        )
        rule.onAllNodes(hasTestTag("steps_sheet")).assertCountEquals(0)
        rule.onAllNodes(hasText("Recent steps")).assertCountEquals(0)
    }

    @Test
    fun point5_hideViewApplyTallRowPatchesShowAgain_noRowsOverlap() {
        openBotChat("civic")

        val tallParagraphs = (1..6).joinToString("\n\n") { p ->
            "Tall paragraph $p with multiple words so it wraps across lines on a phone viewport."
        }
        val codeBlock = "```\n" + (1..6).joinToString("\n") { l -> "val line$l = compute($l)" } + "\n```"

        // Hide the Activity (moves to STOPPED / view hidden) and send tall messages while hidden
        rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            for (i in 1..4) {
                st.updateDraft("c_civic", "Hidden turn #$i\n$tallParagraphs")
                st.submitComposer("c_civic")
            }
        }

        // Show the Activity again (triggers onForeground -> reopen snapshot with tall rows)
        rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Hidden turn #4", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }

        // Also apply patches that mutate an existing row taller and append tall streaming content
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            val existingId = conv.items.first().id
            var rev = conv.revision
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = ++rev,
                        change = Change.ItemReplaced(
                            Item(
                                id = existingId,
                                timeMs = conv.items.first().timeMs,
                                body = ItemBody.Reply("$tallParagraphs\n\n$codeBlock", streaming = false, to = null),
                            ),
                        ),
                    ),
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = ++rev,
                        change = Change.ItemAdded(
                            Item(
                                id = "aftershow_reply",
                                timeMs = 1_700_000_401_000L,
                                body = ItemBody.Reply("Initial short line.", streaming = true, to = null),
                            ),
                        ),
                    ),
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = ++rev,
                        change = Change.TextAppended(
                            itemId = "aftershow_reply",
                            text = "\n\n$tallParagraphs\n\n- Bullet one\n- Bullet two\n\n$codeBlock",
                        ),
                    ),
                ),
            )
        }
        rule.waitForIdle()

        // Check visible rows at bottom and across multiple upward scrolls: no two rows may overlap
        assertNoOverlappingTranscriptRows("at_bottom")
        repeat(4) { step ->
            rule.onNodeWithTag("transcript_list").performTouchInput {
                swipeDown(startY = height * 0.25f, endY = height * 0.85f, durationMillis = 200L)
            }
            rule.waitForIdle()
            assertNoOverlappingTranscriptRows("scroll_$step")
        }
    }

    @Test
    fun composerSlot_allFiveStatesAndLongModelNameKeepsFullButtonSize() {
        val density = rule.activity.resources.displayMetrics.density
        val veryLongModel = "provider/very-long-model-name-with-large-context-window-2026[1m]"

        // State 1: no turn runs, composer empty -> mic shown, no send button
        openBotChat("civic")
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_action")).assertCountEquals(0)

        // State 2: no turn runs, text typed -> send replaces mic, no mic
        rule.onNodeWithTag("composer_input").performTextInput("Hello")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Send").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)

        // Very long model name while idle + typed: round Send keeps full 48x48dp, chip ellipsizes in 1 line
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = conv.revision + 1UL,
                        change = Change.ComposerChanged(
                            Composer(
                                modelId = veryLongModel,
                                modelName = veryLongModel,
                                effort = Effort.HIGH,
                                turnRunning = false,
                            ),
                        ),
                    ),
                ),
            )
        }
        rule.waitForIdle()
        val sendNode = rule.onNodeWithTag("composer_action").fetchSemanticsNode()
        assertTrue("Expected Send width >= 48dp, got ${sendNode.layoutInfo.width / density}", sendNode.layoutInfo.width / density >= 47.9f)
        assertTrue("Expected Send height >= 48dp, got ${sendNode.layoutInfo.height / density}", sendNode.layoutInfo.height / density >= 47.9f)
        val chipNode = rule.onNodeWithTag("model_chip").assertIsDisplayed().fetchSemanticsNode()
        assertTrue("Expected model chip tappable width >= 48dp", chipNode.layoutInfo.width / density >= 47.9f)
        assertTrue("Expected model chip single-line height <= 52dp", chipNode.layoutInfo.height / density <= 52.1f)
        val effortNode = rule.onNodeWithTag("effort_chip").assertIsDisplayed().fetchSemanticsNode()
        assertTrue("Expected effort chip tappable width >= 48dp", effortNode.layoutInfo.width / density >= 47.9f)
        rule.onNodeWithContentDescription("Attach a file").assertIsDisplayed()

        // State 3 & 4: running turn on s_mer378
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        // State 3: turn runs, empty -> mic and Stop; also check with very long model name
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            st.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conv.id,
                        revision = conv.revision + 1UL,
                        change = Change.ComposerChanged(
                            Composer(
                                modelId = veryLongModel,
                                modelName = veryLongModel,
                                effort = Effort.HIGH,
                                turnRunning = true,
                            ),
                        ),
                    ),
                ),
            )
        }
        rule.waitForIdle()
        val micRunningNode = rule.onNodeWithTag("composer_mic").assertIsDisplayed().fetchSemanticsNode()
        val stopNode = rule.onNodeWithContentDescription("Stop the turn").assertIsDisplayed().fetchSemanticsNode()
        assertTrue("Expected Stop width >= 48dp, got ${stopNode.layoutInfo.width / density}", stopNode.layoutInfo.width / density >= 47.9f)
        assertTrue("Expected Stop height >= 48dp, got ${stopNode.layoutInfo.height / density}", stopNode.layoutInfo.height / density >= 47.9f)
        assertTrue("Expected Mic width >= 48dp, got ${micRunningNode.layoutInfo.width / density}", micRunningNode.layoutInfo.width / density >= 47.9f)

        // State 4: turn runs, text typed -> Queue and Steer, no mic
        rule.onNodeWithTag("composer_input").performTextInput("Steer text")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("queue_button").assertIsDisplayed()
        rule.onNodeWithContentDescription("Send as a steer").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)

        // State 5: waiting approval (s_mer377) and waiting question (c_juno) follow 1 and 2
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("need_s_mer377")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("need_s_mer377").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_action")).assertCountEquals(0)
        rule.onNodeWithTag("composer_input").performTextInput("Follow-up")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Send").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)
        rule.onNodeWithTag("composer_input").performTextClearance()

        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("need_c_juno")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("need_c_juno").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_action")).assertCountEquals(0)
        rule.onNodeWithTag("composer_input").performTextInput("Answer")
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Send").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("composer_mic")).assertCountEquals(0)
    }

    @Test
    fun typingMultiLineInComposer_keepsTranscriptAboveAndSteady() {
        openBotChat("civic")
        appendTallHistory(16, prefix = "Type")

        fun composerBounds() = rule.onNodeWithTag("composer_box").fetchSemanticsNode().boundsInRoot
        fun listBounds() = rule.onNodeWithTag("transcript_list").fetchSemanticsNode().boundsInRoot
        fun tailBounds() = rule.onNodeWithTag("msg_type_16").fetchSemanticsNode().boundsInRoot

        // Initial baseline at the end of a long conversation
        rule.onNodeWithTag("composer_input").performTextInput("a")
        rule.waitForIdle()
        val c1 = composerBounds()
        val l1 = listBounds()
        val t1 = tailBounds()
        assertTrue("Transcript draws under composer: list=${l1.bottom}, composer=${c1.top}", l1.bottom <= c1.top + 1f)
        assertTrue("Tail row draws under composer: tail=${t1.bottom}, composer=${c1.top}", t1.bottom <= c1.top + 1f)
        val initialGap = c1.top - t1.bottom

        // Typing characters that do not change composer height must move nothing
        rule.onNodeWithTag("composer_input").performTextInput("bc")
        rule.waitForIdle()
        val c2 = composerBounds()
        val l2 = listBounds()
        val t2 = tailBounds()
        assertTrue("Expected composer height unchanged on single-line key", kotlin.math.abs(c2.height - c1.height) <= 1f)
        assertTrue("Expected transcript bottom unchanged: ${l2.bottom} vs ${l1.bottom}", kotlin.math.abs(l2.bottom - l1.bottom) <= 1f)
        assertTrue("Expected tail row top unmoved: ${t2.top} vs ${t1.top}", kotlin.math.abs(t2.top - t1.top) <= 1f)
        assertTrue("Expected tail row bottom unmoved: ${t2.bottom} vs ${t1.bottom}", kotlin.math.abs(t2.bottom - t1.bottom) <= 1f)

        // Grow composer to several lines: transcript stays strictly above it and tail stays just above
        rule.onNodeWithTag("composer_input").performTextInput("\nLine 2\nLine 3\nLine 4")
        rule.waitForIdle()
        val c3 = composerBounds()
        val l3 = listBounds()
        val t3 = tailBounds()
        assertTrue("Expected composer height to grow (${c3.height} > ${c2.height})", c3.height > c2.height + 10f)
        assertTrue("Transcript must not draw under grown composer (${l3.bottom} <= ${c3.top})", l3.bottom <= c3.top + 1f)
        assertTrue("Tail row must stay above grown composer (${t3.bottom} <= ${c3.top})", t3.bottom <= c3.top + 1f)
        assertTrue(
            "Expected tail gap above composer to stay steady (${c3.top - t3.bottom} vs $initialGap)",
            kotlin.math.abs((c3.top - t3.bottom) - initialGap) <= 4f,
        )

        // Shrink composer back to one line: tail moves back down just above it
        rule.onNodeWithTag("composer_input").performTextReplacement("a")
        rule.waitForIdle()
        val c4 = composerBounds()
        val l4 = listBounds()
        val t4 = tailBounds()
        assertTrue("Expected composer height to shrink (${c4.height} < ${c3.height})", c4.height < c3.height - 10f)
        assertTrue("Transcript must not draw under shrunk composer (${l4.bottom} <= ${c4.top})", l4.bottom <= c4.top + 1f)
        assertTrue("Tail row must stay above shrunk composer (${t4.bottom} <= ${c4.top})", t4.bottom <= c4.top + 1f)
        assertTrue(
            "Expected tail gap above shrunk composer to stay steady (${c4.top - t4.bottom} vs $initialGap)",
            kotlin.math.abs((c4.top - t4.bottom) - initialGap) <= 4f,
        )
    }

    @Test
    fun longHttpAddressInUserBubbleIsClickableLinkAndWrapsInsideBubble() {
        openBotChat("civic")

        val longUrl =
            "https://example.org/very/long/address/segment/without/spaces/0123456789abcdefghijklmnopqrstuvwxyz/item/42"
        val message = "Please check $longUrl when ready."
        rule.onNodeWithTag("composer_input").performTextInput(message)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(longUrl, substring = true)).fetchSemanticsNodes().isNotEmpty()
        }

        // Verify the address is annotated as a clickable http/https LinkAnnotation.Url
        val msgNode = rule.onNodeWithText(longUrl, substring = true).fetchSemanticsNode()
        val textValues = msgNode.config[SemanticsProperties.Text]
        val annotated = textValues.first { it.text.contains(longUrl) }
        val links = annotated.getLinkAnnotations(0, annotated.length)
        assertTrue("Expected one LinkAnnotation.Url for $longUrl, found $links", links.size == 1)
        val linkItem = links[0].item as androidx.compose.ui.text.LinkAnnotation.Url
        assertTrue("Expected link URL to match $longUrl, got ${linkItem.url}", linkItem.url == longUrl)

        // Verify the bubble stays within 86% max width and wraps the long URL onto multiple lines
        val listBounds = rule.onNodeWithTag("transcript_list").fetchSemanticsNode().boundsInRoot
        val conv = checkNotNull(appState().conversation)
        val sentItemId = conv.items.last { (it.body as? ItemBody.User)?.text == message }.id
        val bubbleBounds = rule.onNodeWithTag("user_bubble_$sentItemId", useUnmergedTree = true)
            .fetchSemanticsNode().boundsInRoot
        val maxAllowedWidth = (listBounds.width - 32f * rule.activity.resources.displayMetrics.density) * 0.86f + 4f
        assertTrue(
            "Expected bubble width (${bubbleBounds.width}) <= 86% max ($maxAllowedWidth)",
            bubbleBounds.width <= maxAllowedWidth,
        )
        assertTrue(
            "Expected bubble right (${bubbleBounds.right}) inside transcript (${listBounds.right})",
            bubbleBounds.right <= listBounds.right + 1f,
        )
        val density = rule.activity.resources.displayMetrics.density
        assertTrue(
            "Expected long address to wrap onto multiple lines (bubble height=${bubbleBounds.height / density}dp)",
            bubbleBounds.height / density >= 68f,
        )
    }

    private data class VisibleRow(val tag: String, val top: Float, val bottom: Float)

    private fun visibleTranscriptItems(): List<VisibleRow> {
        val matcher = SemanticsMatcher("transcript_row") { node ->
            val tag = node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
            tag != null && (tag.startsWith("msg_") || tag.startsWith("receipt_") || tag == "status_line")
        }
        return rule.onAllNodes(matcher)
            .fetchSemanticsNodes()
            .filter { it.layoutInfo.isPlaced }
            .map { node ->
                val tag = node.config[SemanticsProperties.TestTag]
                val top = node.positionInRoot.y
                val bottom = top + node.size.height.toFloat()
                VisibleRow(tag = tag, top = top, bottom = bottom)
            }
            .sortedBy { it.top }
    }

    private fun assertNoOverlappingTranscriptRows(phase: String) {
        val rows = visibleTranscriptItems()
        assertTrue("Expected visible transcript rows ($phase)", rows.isNotEmpty())
        for (i in 0 until rows.lastIndex) {
            val upper = rows[i]
            val lower = rows[i + 1]
            assertTrue(
                "Overlap ($phase): ${upper.tag} [${upper.top}..${upper.bottom}] overlaps ${lower.tag} [${lower.top}..${lower.bottom}]",
                upper.bottom <= lower.top + 1f,
            )
        }
    }
}
