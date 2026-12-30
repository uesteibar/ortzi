package com.uesteibar.ortzi

import android.os.Looper
import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.ModelGroup
import uniffi.ortzi_core.ModelList
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.OrtziException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

@RunWith(AndroidJUnit4::class)
class OrtziAndroid18Test {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    @Test
    fun stopTask_refusalShowsReasonOnRow_stopRunsOffMainShowsStoppingAndRemovesTask() {
        val refuseFirst = AtomicBoolean(true)
        val ranOnMain = AtomicBoolean(false)
        val stopGate = CountDownLatch(1)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun stopTask(conversationId: String, taskId: String) {
                        if (Looper.myLooper() == Looper.getMainLooper()) {
                            ranOnMain.set(true)
                        }
                        if (refuseFirst.getAndSet(false)) {
                            throw OrtziException.Refused("The task could not be stopped")
                        }
                        delegate.stopTask(conversationId, taskId)
                    }
                }
            }
        }

        // Open Orbit › Meridian › MER-378 (task_test has canStop=false, task_review has canStop=true)
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_toggle")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_row_task_review")).fetchSemanticsNodes().isNotEmpty()
        }

        // canStop=false row has NO Stop control; canStop=true row has 48 dp Stop control with TalkBack label
        rule.onAllNodes(hasTestTag("task_stop_task_test")).assertCountEquals(0)
        rule.onNodeWithTag("task_stop_task_review")
            .assertIsDisplayed()
            .assertHeightIsAtLeast(48.dp)
        rule.onNodeWithContentDescription("Stop Check the migration against the old filters")
            .assertIsDisplayed()

        captureScreenshot("i3-android-18-tasks-stop.png")

        // First attempt is refused -> reason shows on the row and Stop control comes back
        rule.onNodeWithTag("task_stop_task_review").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_error_task_review")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("The task could not be stopped").assertIsDisplayed()
        rule.onNodeWithTag("task_stop_task_review").assertIsDisplayed()

        // Second attempt holds behind a gate -> shows "Stopping…" with Stop off, then leaves list on tasksChanged
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().stopTaskGateForTest = { stopGate.await(10, TimeUnit.SECONDS) }
        }
        rule.onNodeWithTag("task_stop_task_review").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_stopping_task_review")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Stopping…").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("task_stop_task_review")).assertCountEquals(0)

        stopGate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_row_task_review")).fetchSemanticsNodes().isEmpty()
        }
        assertFalse("stopTask must not run on the main thread", ranOnMain.get())
        assertTrue(appState().conversation?.tasks?.none { it.id == "task_review" } == true)
    }

    @Test
    fun silentReply_showsQuietReceiptWithNoBubbleFaceOrUnreadMark() {
        // Expand Orbit and verify s_cron ("Quick question about cron") has no unread mark on Home
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("session_s_cron"))
        rule.onNodeWithTag("session_s_cron").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("session_mark_s_cron"), useUnmergedTree = true).assertCountEquals(0)

        // Open s_cron: shows user bubble and one quiet receipt "Stayed silent · HH:mm" with no reply bubble
        rule.onNodeWithTag("session_s_cron").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                appState().conversation?.id == "s_cron"
        }

        val items = appState().conversation!!.items
        val receiptItem = items.first { (it.body as? ItemBody.Receipt)?.text == "Stayed silent" }
        assertTrue(items.none { it.body is ItemBody.Reply })
        rule.onNodeWithTag("receipt_${receiptItem.id}").assertIsDisplayed()
        rule.onNodeWithText(
            "Stayed silent · ${Formatting.formatClock(receiptItem.timeMs)}",
        ).assertIsDisplayed()
        rule.onAllNodes(hasTestTag("user_bubble_${receiptItem.id}")).assertCountEquals(0)
    }

    @Test
    fun search_chainOfWordStartsFindsSessionAndFollowsCoreOrder() {
        rule.onNodeWithTag("home_search").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("search_input")).fetchSemanticsNodes().isNotEmpty()
        }

        // Chain of word starts ("q q c" -> "Quick question about cron")
        rule.onNodeWithTag("search_input").performTextInput("q q c")
        Espresso.closeSoftKeyboard()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("search_conv_s_cron")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("search_conv_s_cron").assertIsDisplayed()

        // Ranked multi-session query ("sa vi") follows exact order returned by the core
        rule.onNodeWithTag("search_clear").performClick()
        rule.onNodeWithTag("search_input").performTextInput("sa vi")
        Espresso.closeSoftKeyboard()
        val expectedIds = appState().search("sa vi").sessions.map { it.conversationId }
        assertTrue("Expected at least 2 matching sessions for 'sa vi', got $expectedIds", expectedIds.size >= 2)
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("search_conv_${expectedIds[0]}")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("search_conv_${expectedIds[1]}")).fetchSemanticsNodes().isNotEmpty()
        }
        val firstTop = rule.onNodeWithTag("search_conv_${expectedIds[0]}").fetchSemanticsNode().boundsInRoot.top
        val secondTop = rule.onNodeWithTag("search_conv_${expectedIds[1]}").fetchSemanticsNode().boundsInRoot.top
        assertTrue("Sessions must appear in core order ($firstTop < $secondTop)", firstTop < secondTop)
    }

    @Test
    fun modelPicker_scopesToConversationOrDraftBotAndHidesOtherBotsModels() {
        val civicOnly = ModelOption(
            id = "civic/civic-only",
            name = "Civic Exclusive",
            provider = "CivicCloud",
            recent = false,
            efforts = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH),
            price = null,
        )
        val orbitOnly = ModelOption(
            id = "orbit/orbit-only",
            name = "Orbit Exclusive",
            provider = "OrbitCloud",
            recent = false,
            efforts = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH),
            price = null,
        )
        val seenScopes = java.util.Collections.synchronizedList(mutableListOf<Pair<String?, String?>>())

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun models(
                        query: String,
                        botId: String?,
                        conversationId: String?,
                    ): ModelList {
                        seenScopes.add(botId to conversationId)
                        val chosen = when {
                            conversationId == "c_civic" || botId == "civic" -> civicOnly
                            conversationId == "c_orbit" || botId == "orbit" -> orbitOnly
                            else -> return delegate.models(query, botId, conversationId)
                        }
                        return ModelList(
                            recent = emptyList(),
                            groups = listOf(ModelGroup(id = chosen.provider, provider = chosen.provider, models = listOf(chosen))),
                            matches = if (query.isBlank()) emptyList() else listOf(chosen),
                            efforts = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH),
                        )
                    }
                }
            }
        }

        // Open Civic's bot chat -> model picker receives conversationId="c_civic" and shows Civic's model only
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_chip")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("model_chip").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Civic Exclusive").assertIsDisplayed()
        rule.onAllNodes(hasText("Orbit Exclusive")).assertCountEquals(0)
        assertTrue("Expected conversationId=c_civic scope, got $seenScopes", (null to "c_civic") in seenScopes)

        // Close sheet, return home, open draft for Orbit -> model picker receives botId="orbit" and shows Orbit's model only
        Espresso.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_plus")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_plus").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("model_chip").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Orbit Exclusive").assertIsDisplayed()
        rule.onAllNodes(hasText("Civic Exclusive")).assertCountEquals(0)
        assertTrue("Expected botId=orbit scope, got $seenScopes", ("orbit" to null) in seenScopes)
    }
}
