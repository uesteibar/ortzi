package com.uesteibar.ortzi

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.Choreographer
import android.view.ViewTreeObserver
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.StatusLine
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class OrtziPaginationAndPerfTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private data class VisibleRow(val tag: String, val top: Float, val bottom: Float)

    private fun visibleTranscriptRows(): List<VisibleRow> {
        val matcher = SemanticsMatcher("transcript_msg") { node ->
            val tag = node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }
            tag != null && tag.startsWith("msg_")
        }
        return rule.onAllNodes(matcher)
            .fetchSemanticsNodes()
            .filter { it.layoutInfo.isPlaced }
            .map { node ->
                val tag = node.config[SemanticsProperties.TestTag]
                val top = node.positionInRoot.y
                VisibleRow(tag = tag, top = top, bottom = top + node.size.height.toFloat())
            }
            .sortedBy { it.top }
    }

    private fun waitForNextDrawnFrame() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val root = rule.activity.window.decorView
            val drawn = AtomicBoolean(false)
            val listener = object : ViewTreeObserver.OnDrawListener {
                override fun onDraw() {
                    if (drawn.compareAndSet(false, true)) {
                        root.post {
                            root.viewTreeObserver.removeOnDrawListener(this)
                            latch.countDown()
                        }
                    }
                }
            }
            root.viewTreeObserver.addOnDrawListener(listener)
            root.invalidate()
        }
        latch.await(5, TimeUnit.SECONDS)
    }

    private fun longMarkdownReply(index: Int): String = buildString {
        append("Step **$index** finished on `node-$index` with `systemctl reload caddy`. ")
        append("See https://example.org/runs/migration/$index/summary and https://example.org/docs/checks#step-$index for details.\n\n")
        append("- Verified `zfs snapshot pool/data@step-$index` completed cleanly\n")
        append("- Checked TLS certs at https://example.org/certs/$index and renewed `edge-$index`\n")
        append("- Confirmed *zero* dropped packets across `wg0` and `eth0`\n\n")
        append("```bash\n")
        append("rsync -aH --delete /srv/stage-$index/ /srv/live/\n")
        append("curl -fsS https://example.org/health/$index | jq '.ok'\n")
        append("```\n\n")
        append("Ready for step ${index + 1} with rollback snapshot `pool/data@step-$index` retained.")
    }

    @Test
    fun olderMessagesOnScroll_pageArrivesAsOneChange_readingPlaceStaysPut_andStopsAtTop() {
        val st = appState()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.loadOlderCallCountForTest = 0
            st.observedItemsInsertedPatchesForTest = 0
            st.openConversation("s_long")
        }
        rule.waitUntil(5_000) {
            val conv = st.conversation
            conv != null && conv.id == "s_long" && conv.items.size == 40
        }
        rule.waitForIdle()

        val initialConv = checkNotNull(st.conversation)
        assertEquals(40, initialConv.items.size)
        assertTrue("Expected s_long to open with hasOlder = true", initialConv.hasOlder)
        assertEquals("loadOlder should not fire at the bottom of s_long", 0, st.loadOlderCallCountForTest)

        // Hold the first loadOlder in flight so we can observe the quiet top line and verify no duplicate calls
        val gateEntered = CountDownLatch(1)
        val releaseGate = CountDownLatch(1)
        st.loadOlderGateForTest = {
            gateEntered.countDown()
            releaseGate.await(10, TimeUnit.SECONDS)
        }

        try {
            // Scroll up toward the top of the newest 40 rows until loadOlder triggers (~2 screens from top)
            var swipes = 0
            while (st.loadOlderCallCountForTest == 0 && swipes < 30) {
                rule.onNodeWithTag("transcript_list").performTouchInput {
                    swipeDown(startY = height * 0.20f, endY = height * 0.85f, durationMillis = 150L)
                }
                rule.waitForIdle()
                swipes++
            }
            assertTrue("Expected scrolling near top to trigger loadOlder", gateEntered.await(5, TimeUnit.SECONDS))
            assertEquals("Expected loadOlder to be called exactly once while in flight", 1, st.loadOlderCallCountForTest)

            // Scroll up to the very top while loading: quiet grey line is shown, and no second call fires
            var topSwipes = 0
            while (rule.onAllNodes(hasTestTag("loading_older")).fetchSemanticsNodes().isEmpty() && topSwipes < 15) {
                rule.onNodeWithTag("transcript_list").performTouchInput {
                    swipeDown(startY = height * 0.20f, endY = height * 0.85f, durationMillis = 150L)
                }
                rule.waitForIdle()
                topSwipes++
            }
            rule.onNodeWithTag("loading_older").assertIsDisplayed()
            rule.onNodeWithText("Loading earlier messages…").assertIsDisplayed()
            assertEquals("Expected no duplicate loadOlder while already loading", 1, st.loadOlderCallCountForTest)

            // Pick a visible anchor row and record its Y position before older rows arrive
            val rowsBefore = visibleTranscriptRows()
            assertTrue("Expected visible rows before older page arrives", rowsBefore.isNotEmpty())
            val anchorBefore = rowsBefore.last()

            // Release the gate: 100 older rows arrive as ONE ItemsInserted change
            releaseGate.countDown()
            rule.waitUntil(5_000) {
                st.conversation?.items?.size == 140 && st.loadingOlderConversationId == null
            }
            rule.waitForIdle()

            assertEquals(
                "Expected the 100-row older page to arrive as one ItemsInserted change",
                1,
                st.observedItemsInsertedPatchesForTest,
            )
            // Anchor row must stay at the exact same reading position
            val anchorAfter = visibleTranscriptRows().firstOrNull { it.tag == anchorBefore.tag }
            assertNotNull("Expected anchor row ${anchorBefore.tag} to stay visible after older rows arrive", anchorAfter)
            assertTrue(
                "Expected reading position not to move: before=${anchorBefore.top}, after=${anchorAfter!!.top}",
                abs(anchorAfter.top - anchorBefore.top) <= 4f,
            )
            // Loading older rows above must not put a fake unread dot on go-to-bottom
            rule.onAllNodes(hasTestTag("go_to_bottom_dot"), useUnmergedTree = true).assertCountEquals(0)
        } finally {
            st.loadOlderGateForTest = null
            releaseGate.countDown()
        }

        // Advance through intermediate pages until only the final page (1,940 / 2,000) remains
        while ((st.conversation?.items?.size ?: 0) < 1940) {
            val beforeCount = st.conversation?.items?.size ?: 0
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                st.loadOlder("s_long")
            }
            rule.waitUntil(5_000) {
                (st.conversation?.items?.size ?: 0) > beforeCount && st.loadingOlderConversationId == null
            }
        }
        assertEquals(1940, st.conversation?.items?.size)
        assertTrue(checkNotNull(st.conversation).hasOlder)

        // Load the final page (1,940 -> 2,000), reaching hasOlder == false
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.loadOlder("s_long")
        }
        rule.waitUntil(5_000) {
            val c = st.conversation
            c != null && c.items.size == 2000 && !c.hasOlder && st.loadingOlderConversationId == null
        }
        rule.waitForIdle()

        val callsAtTop = st.loadOlderCallCountForTest
        // Scrolling further up when hasOlder == false must NOT trigger loadOlder or show loading line
        repeat(4) {
            rule.onNodeWithTag("transcript_list").performTouchInput {
                swipeDown(startY = height * 0.20f, endY = height * 0.85f, durationMillis = 150L)
            }
            rule.waitForIdle()
        }
        assertEquals("Expected loadOlder to stop at the top once hasOlder is false", callsAtTop, st.loadOlderCallCountForTest)
        rule.onAllNodes(hasTestTag("loading_older")).assertCountEquals(0)
    }

    @Test
    fun openConversation_withoutUnreadOpensAtNewest_andWithUnreadOpensAtTopOrNewestIfInLastScreen() {
        val st = appState()
        val density = rule.activity.resources.displayMetrics.density

        // 1. Without an unread reply (firstNewItemId == null): opens at newest message
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.openConversation("s_long")
        }
        rule.waitUntil(5_000) { st.conversation?.id == "s_long" && (st.conversation?.items?.size ?: 0) == 40 }
        rule.waitForIdle()

        val sLongConv = checkNotNull(st.conversation)
        assertNull(sLongConv.firstNewItemId)
        val newestId = sLongConv.items.last().id
        val newestNode = rule.onNodeWithTag("msg_$newestId").assertIsDisplayed().fetchSemanticsNode()
        val composerTop = rule.onNodeWithTag("composer_box").fetchSemanticsNode().boundsInRoot.top
        assertTrue(
            "Expected newest message above composer (${newestNode.boundsInRoot.bottom} <= $composerTop)",
            newestNode.boundsInRoot.bottom <= composerTop + 1f,
        )
        rule.onAllNodes(hasTestTag("go_to_bottom")).assertCountEquals(0)

        // 2. Fixture unread conversation whose first unread reply fits in the last screen (c_orbit): opens at newest
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.closeConversation()
            st.openConversation("c_orbit")
        }
        rule.waitUntil(5_000) { st.conversation?.id == "c_orbit" }
        rule.waitForIdle()
        val orbitConv = checkNotNull(st.conversation)
        assertNotNull("Expected c_orbit to open with firstNewItemId set", orbitConv.firstNewItemId)
        val orbitNewestId = orbitConv.items.last().id
        rule.onNodeWithTag("msg_$orbitNewestId").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("go_to_bottom")).assertCountEquals(0)

        // 3. Long conversation where firstNewItemId is older than 1 screen: opens with that reply at top of view
        val targetUnreadReply = sLongConv.items
            .subList(10, 20)
            .first { it.body is ItemBody.Reply }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.closeConversation()
        }
        rule.waitUntil(5_000) { st.conversation == null }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.openConversation("s_long")
        }
        rule.waitUntil(5_000) { st.conversation?.id == "s_long" }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val fresh = checkNotNull(st.conversation)
            st.deliverOpenedAsCoreForTest(fresh.copy(firstNewItemId = targetUnreadReply.id))
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("msg_${targetUnreadReply.id}")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.waitForIdle()

        val listBounds = rule.onNodeWithTag("transcript_list").fetchSemanticsNode().boundsInRoot
        val unreadNode = rule.onNodeWithTag("msg_${targetUnreadReply.id}").assertIsDisplayed().fetchSemanticsNode()
        // LazyColumn top contentPadding (4dp) + TranscriptRow top padding before testTag (20dp) = 24dp
        val topOffsetDp = (unreadNode.positionInRoot.y - listBounds.top) / density
        assertTrue(
            "Expected first unread reply at viewport top (~24dp with padding), got ${topOffsetDp}dp",
            abs(topOffsetDp - 24f) <= 4f,
        )
        // Newest message is below off-screen, and go-to-bottom button is shown
        rule.onAllNodes(hasTestTag("msg_$newestId")).assertCountEquals(0)
        rule.onNodeWithTag("go_to_bottom").assertIsDisplayed()

        // 4. Long conversation where firstNewItemId IS already in the last screen: opens at newest message
        val recentUnreadReply = sLongConv.items.last { it.body is ItemBody.Reply }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.closeConversation()
        }
        rule.waitUntil(5_000) { st.conversation == null }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.openConversation("s_long")
        }
        rule.waitUntil(5_000) { st.conversation?.id == "s_long" }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val fresh = checkNotNull(st.conversation)
            st.deliverOpenedAsCoreForTest(fresh.copy(firstNewItemId = recentUnreadReply.id))
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("msg_$newestId")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.waitForIdle()
        rule.onNodeWithTag("msg_$newestId").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("go_to_bottom")).assertCountEquals(0)
    }

    @Test
    fun perfBenchmark_longConversationAnd600MarkdownPatchesAndStreaming() {
        // Warm up ChatScreen composition once
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().openConversation("c_civic")
        }
        rule.waitUntil(5_000) { appState().conversation?.id == "c_civic" }
        waitForNextDrawnFrame()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().closeConversation()
        }
        rule.waitUntil(5_000) { appState().conversation == null }
        waitForNextDrawnFrame()

        // 1. Fixture s_long: time from openConversation("s_long") to first drawn frame with newest message
        val sLongStartNs = SystemClock.elapsedRealtimeNanos()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().openConversation("s_long")
        }
        rule.waitUntil(10_000) {
            val conv = appState().conversation
            if (conv != null && conv.id == "s_long" && conv.items.isNotEmpty()) {
                val newestId = conv.items.last().id
                rule.onAllNodes(hasTestTag("msg_$newestId")).fetchSemanticsNodes().isNotEmpty()
            } else {
                false
            }
        }
        waitForNextDrawnFrame()
        val sLongOpenMs = (SystemClock.elapsedRealtimeNanos() - sLongStartNs) / 1_000_000L

        // Return home, open Civic to feed 600 rich markdown items as patches
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().closeConversation()
            appState().openConversation("c_civic")
        }
        rule.waitUntil(5_000) { appState().conversation?.id == "c_civic" }
        waitForNextDrawnFrame()

        val st = appState()
        val baseConv = checkNotNull(st.conversation)
        var rev = baseConv.revision
        val patches = ArrayList<ConversationPatch>(600)
        for (i in 1..600) {
            rev += 1UL
            val body = if (i % 2 == 1) {
                ItemBody.User(
                    text = "Check run #$i at https://example.org/jobs/$i and verify `service-$i` logs.",
                    steer = false,
                    voiceSeconds = null,
                    files = emptyList(),
                )
            } else {
                ItemBody.Reply(
                    markdown = longMarkdownReply(i),
                    streaming = false,
                    to = null,
                )
            }
            patches.add(
                ConversationPatch(
                    conversationId = baseConv.id,
                    revision = rev,
                    change = Change.ItemAdded(
                        Item(
                            id = "perf_$i",
                            timeMs = 1_700_000_000_000L + i * 1_000L,
                            body = body,
                        ),
                    ),
                ),
            )
        }

        // 2. Feed 600 patches from a background thread (matching Rust CoreListener delivery)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            st.observedPatchBatchesForTest = 0
        }
        val feedStartNs = SystemClock.elapsedRealtimeNanos()
        val feeder = Thread {
            for (p in patches) {
                st.deliverPatchAsCoreForTest(p)
            }
        }
        feeder.start()
        feeder.join(15_000)

        rule.waitUntil(20_000) {
            rule.onAllNodes(hasTestTag("msg_perf_600")).fetchSemanticsNodes().isNotEmpty()
        }
        waitForNextDrawnFrame()
        val patches600Ms = (SystemClock.elapsedRealtimeNanos() - feedStartNs) / 1_000_000L
        val batchesFor600 = st.observedPatchBatchesForTest

        // 3. Stream a reply (120 chunks over ~1.5s, with active status line) measuring frame work + dropped vsyncs
        val mainHandler = Handler(Looper.getMainLooper())
        val measuring = AtomicBoolean(true)
        val totalFrames = AtomicInteger(0)
        val jankyFrames = AtomicInteger(0)
        val droppedFrames = AtomicInteger(0)
        val maxWorkMs = AtomicLong(0L)
        val sumWorkMs = AtomicLong(0L)
        var lastVsyncNs = 0L
        val frameBudgetNs = 16_666_667L

        val callback = object : Choreographer.FrameCallback {
            override fun doFrame(frameTimeNanos: Long) {
                val startNs = SystemClock.elapsedRealtimeNanos()
                val vsyncDeltaNs = if (lastVsyncNs != 0L) frameTimeNanos - lastVsyncNs else 0L
                lastVsyncNs = frameTimeNanos
                mainHandler.post {
                    val workNs = SystemClock.elapsedRealtimeNanos() - startNs
                    val workMs = workNs / 1_000_000L
                    totalFrames.incrementAndGet()
                    sumWorkMs.addAndGet(workMs)
                    while (true) {
                        val prev = maxWorkMs.get()
                        if (workMs <= prev || maxWorkMs.compareAndSet(prev, workMs)) break
                    }
                    val vsyncDrops = if (vsyncDeltaNs > 0L) {
                        (((vsyncDeltaNs + frameBudgetNs / 2L) / frameBudgetNs) - 1L).toInt().coerceAtLeast(0)
                    } else {
                        0
                    }
                    val workDrops = if (workNs > frameBudgetNs) {
                        (workNs / frameBudgetNs).toInt()
                    } else {
                        0
                    }
                    val drops = maxOf(vsyncDrops, workDrops)
                    if (drops > 0) {
                        jankyFrames.incrementAndGet()
                        droppedFrames.addAndGet(drops)
                    }
                }
                if (measuring.get()) {
                    Choreographer.getInstance().postFrameCallback(this)
                }
            }
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            Choreographer.getInstance().postFrameCallback(callback)
        }

        val streamStartRev = checkNotNull(st.conversation).revision
        val streamThread = Thread {
            var r = streamStartRev + 1UL
            st.deliverPatchAsCoreForTest(
                ConversationPatch(
                    conversationId = baseConv.id,
                    revision = r,
                    change = Change.StatusChanged(
                        StatusLine("Streaming migration summary", System.currentTimeMillis(), emptyList()),
                    ),
                ),
            )
            r += 1UL
            st.deliverPatchAsCoreForTest(
                ConversationPatch(
                    conversationId = baseConv.id,
                    revision = r,
                    change = Change.ItemAdded(
                        Item(
                            id = "perf_stream",
                            timeMs = 1_700_001_000_000L,
                            body = ItemBody.Reply("Starting live migration check:\n\n", streaming = true, to = null),
                        ),
                    ),
                ),
            )
            val chunks = listOf(
                "- Checking `zfs list -t snapshot` on **primary** ",
                "(see https://example.org/stream/1)\n",
                "- Verifying `nginx -t` and reload latency\n",
                "\n```bash\n",
                "systemctl status hermes-gateway --no-pager\n",
                "journalctl -u hermes-gateway -n 20\n",
                "```\n\n",
                "All **health checks** passed on `edge-1` and `edge-2`. ",
                "Report archived at https://example.org/stream/report.\n\n",
            )
            for (c in 0 until 120) {
                r += 1UL
                val chunk = chunks[c % chunks.size]
                st.deliverPatchAsCoreForTest(
                    ConversationPatch(
                        conversationId = baseConv.id,
                        revision = r,
                        change = Change.TextAppended("perf_stream", chunk),
                    ),
                )
                SystemClock.sleep(10L)
            }
            r += 1UL
            st.deliverPatchAsCoreForTest(
                ConversationPatch(
                    conversationId = baseConv.id,
                    revision = r,
                    change = Change.StatusChanged(null),
                ),
            )
        }
        streamThread.start()
        streamThread.join(15_000)
        rule.waitUntil(5_000) {
            val last = st.conversation?.items?.lastOrNull()
            last?.id == "perf_stream" && (last.body as? ItemBody.Reply)?.markdown?.length ?: 0 > 4000
        }
        waitForNextDrawnFrame()
        measuring.set(false)
        waitForNextDrawnFrame()

        val avgWorkMs = if (totalFrames.get() > 0) sumWorkMs.get() / totalFrames.get() else 0L
        val msg = "ORTZI_PERF sLongOpenMs=$sLongOpenMs patches600Ms=$patches600Ms batchesFor600=$batchesFor600 " +
            "streamFrames=${totalFrames.get()} streamJanky=${jankyFrames.get()} " +
            "streamDropped=${droppedFrames.get()} maxWorkMs=${maxWorkMs.get()} avgWorkMs=$avgWorkMs"
        Log.i("OrtziPerf", msg)
        println(msg)

        // Generous performance guard limits for emulator execution
        assertTrue("Expected s_long open < 2500ms ($msg)", sLongOpenMs < 2_500L)
        assertTrue("Expected 600 markdown patches to render < 2500ms ($msg)", patches600Ms < 2_500L)
        assertTrue("Expected 600 patches to coalesce into <= 10 frame batches ($msg)", batchesFor600 in 1..10)
        assertTrue("Expected streaming dropped frames <= 15 ($msg)", droppedFrames.get() <= 15)
    }
}
