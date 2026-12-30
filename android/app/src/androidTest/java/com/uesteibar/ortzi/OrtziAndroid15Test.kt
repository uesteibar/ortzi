package com.uesteibar.ortzi

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.ParcelFileDescriptor
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziAndroid15Test {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun captureShot(fileName: String) {
        val pfd = InstrumentationRegistry.getInstrumentation()
            .uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$fileName")
        pfd.use {
            ParcelFileDescriptor.AutoCloseInputStream(it).readBytes()
        }
    }

    private fun clickSystemAction(label: String): Boolean {
        val uiAuto = InstrumentationRegistry.getInstrumentation().uiAutomation
        uiAuto.serviceInfo = uiAuto.serviceInfo?.apply {
            flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
        }
        val roots = buildList {
            uiAuto.windows.mapNotNullTo(this) { it.root }
            uiAuto.rootInActiveWindow?.let { add(it) }
        }
        for (root in roots) {
            val matches = root.findAccessibilityNodeInfosByText(label)
            for (node in matches) {
                val textMatches = node.text?.toString()?.equals(label, ignoreCase = true) == true
                val descMatches = node.contentDescription?.toString()?.equals(label, ignoreCase = true) == true
                if (textMatches || descMatches) {
                    var target: AccessibilityNodeInfo? = node
                    while (target != null && !target.isClickable) {
                        target = target.parent
                    }
                    if (target != null && target.performAction(AccessibilityNodeInfo.ACTION_CLICK)) {
                        return true
                    }
                }
            }
        }
        return false
    }

    @Test
    fun emptyProject_showsInSeeAllAndPlaceSheet_andStartsDraftForThatPlace() {
        val density = rule.activity.resources.displayMetrics.density

        // An open Orbit leaves the empty project "Atlas" (p_atlas) out. "See all" shows it last, with
        // its 48 dp "+" button
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("see_all_orbit"))
        rule.onAllNodes(hasTestTag("project_row_orbit:p_atlas")).assertCountEquals(0)
        rule.onNodeWithTag("see_all_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("all_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("all_list").performScrollToNode(hasTestTag("project_row_orbit:p_atlas"))
        rule.onNodeWithTag("project_row_orbit:p_atlas").assertIsDisplayed()
        rule.onNodeWithText("Atlas").assertIsDisplayed()
        val plusNode = rule.onNodeWithTag("project_plus_orbit:p_atlas")
            .assertIsDisplayed()
            .fetchSemanticsNode()
        assertTrue("Expected empty project '+' width >= 48dp", plusNode.layoutInfo.width / density >= 47.9f)
        assertTrue("Expected empty project '+' height >= 48dp", plusNode.layoutInfo.height / density >= 47.9f)
        captureShot("ortzi-i3-15-empty-project.png")

        // Tap "+" on Atlas -> starts a new-session draft for Orbit › Atlas
        rule.onNodeWithTag("project_plus_orbit:p_atlas").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithContentDescription("Bot: Orbit. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: Atlas. Change").assertIsDisplayed()

        // Back to "See all" and home, tap top-bar "+", open Projects sheet -> Atlas is also pickable there
        rule.onNodeWithTag("draft_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("all_up")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("all_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_plus").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_project_selector")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("draft_project_selector").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_project_option_p_atlas")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("draft_project_option_p_atlas").performClick()
        rule.onNodeWithContentDescription("Bot: Orbit. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: Atlas. Change").assertIsDisplayed()
    }

    @Test
    fun pinAndUnpinBot_changesOrderShowsPinGlyphAndSurvivesRestart() {
        val initialOrder = checkNotNull(appState().roster).bots.map { it.id }
        assertNotEquals("Expected civic not to start first", "civic", initialOrder.first())

        // Long press Civic -> Pin to top
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_civic"))
        rule.onNodeWithTag("bot_hit_civic").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("menu_pin")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Pin to top").assertIsDisplayed()
        rule.onNodeWithTag("menu_pin").performClick()

        // Civic moves to the top of the roster and shows the grey pin glyph next to its name
        rule.waitUntil(5_000) {
            val bots = appState().roster?.bots.orEmpty()
            bots.firstOrNull()?.id == "civic" && bots.firstOrNull()?.pinned == true
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_row_civic"))
        rule.onNodeWithTag("bot_pin_civic", useUnmergedTree = true).assertIsDisplayed()
        val civicTop = rule.onNodeWithTag("bot_row_civic").fetchSemanticsNode().boundsInRoot.top
        val orbitTop = rule.onNodeWithTag("bot_row_orbit").fetchSemanticsNode().boundsInRoot.top
        assertTrue("Expected pinned Civic ($civicTop) above Orbit ($orbitTop)", civicTop < orbitTop)
        captureShot("ortzi-i3-15-pinned-bot.png")

        // Survives an app restart: recreate OrtziState and enter demo mode -> Civic stays pinned first
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val app = rule.activity.application as OrtziApp
            app.recreateStateForRestart()
            app.ortziState.enterDemoMode()
        }
        rule.waitUntil(5_000) {
            val bots = appState().roster?.bots.orEmpty()
            bots.firstOrNull()?.id == "civic" && bots.firstOrNull()?.pinned == true
        }

        // Long press pinned Civic -> Unpin restores order and hides pin glyph
        rule.activityRule.scenario.recreate()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("bot_pin_civic"), useUnmergedTree = true)
                .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("bot_hit_civic").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("menu_pin")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Unpin").assertIsDisplayed()
        rule.onNodeWithTag("menu_pin").performClick()

        rule.waitUntil(5_000) {
            val bots = appState().roster?.bots.orEmpty()
            bots.firstOrNull()?.id != "civic" && bots.none { it.id == "civic" && it.pinned }
        }
        rule.onAllNodes(hasTestTag("bot_pin_civic"), useUnmergedTree = true).assertCountEquals(0)
    }

    @Test
    fun runningTasks_showsCountOpensUpdatesWhenOneEndsAndDisappearsWhenEmpty() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_toggle")).fetchSemanticsNodes().isNotEmpty()
        }

        // Closed by default with "2 tasks running"
        rule.onNodeWithText("2 tasks running").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("tasks_list")).assertCountEquals(0)

        // First press opens the task list in place above the composer without covering the transcript
        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("task_row_task_tests").assertIsDisplayed()
        rule.onNodeWithTag("task_row_task_review").assertIsDisplayed()
        rule.onNodeWithText("cargo test --workspace").assertIsDisplayed()
        rule.onNodeWithText("Check the migration against the old filters").assertIsDisplayed()

        // The transcript stays strictly above the tray
        val listBottom = rule.onNodeWithTag("transcript_list").fetchSemanticsNode().boundsInRoot.bottom
        val trayTop = rule.onNodeWithTag("tasks_tray").fetchSemanticsNode().boundsInRoot.top
        assertTrue(
            "Expected transcript bottom ($listBottom) <= tasks tray top ($trayTop)",
            listBottom <= trayTop + 1f,
        )
        captureShot("ortzi-i3-15-running-tasks.png")

        // Fixture ends task_tests after ~4 seconds -> updates live to "1 task running"
        rule.waitUntil(8_000) {
            rule.onAllNodes(hasText("1 task running")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("task_row_task_tests")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("1 task running").assertIsDisplayed()
        rule.onNodeWithTag("task_row_task_review").assertIsDisplayed()

        // Second press closes the list
        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_list")).fetchSemanticsNodes().isEmpty()
        }

        // Clearing tasks removes the tray completely
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            val conv = checkNotNull(st.conversation)
            st.deliverPatchAsCoreForTest(
                ConversationPatch(
                    conversationId = conv.id,
                    revision = conv.revision + 1UL,
                    change = Change.TasksChanged(emptyList()),
                ),
            )
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_tray")).fetchSemanticsNodes().isEmpty()
        }
    }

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
