package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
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
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziDraftSentenceAndTimeDragTest {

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
    fun draftSentence_entryPointsSheetsEmptyProjectBotChangeNoProjectTextAndFilesSurvive() {
        val docUri = "content://ortzi.test/plan.md"
        val fakeReader = object : AttachmentReader {
            override fun inspect(uriString: String) = AttachmentMetadata(
                name = "plan.md",
                mimeType = "text/markdown",
                sizeBytes = 2_048L,
            )

            override fun readBytes(uriString: String, maxBytes: Long) =
                AttachmentReadResult.Ready("# Plan".toByteArray())
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setAttachmentReaderForTest(fakeReader)
            st.filePickerOverrideForTest = { listOf(docUri) }
        }

        // 1. Opened from a project's "+" -> Orbit in Meridian, TalkBack labels & 48 dp touch heights
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("project_plus_orbit:p_meridian")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_sentence")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("draft_bot_selector")
            .assertIsDisplayed()
            .assertHeightIsAtLeast(48.dp)
        rule.onNodeWithTag("draft_project_selector")
            .assertIsDisplayed()
            .assertHeightIsAtLeast(48.dp)
        rule.onNodeWithContentDescription("Bot: Orbit. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: Meridian. Change").assertIsDisplayed()
        rule.onNodeWithText("The session starts with your first message.").assertIsDisplayed()

        // Back -> opened from a bot's "New session" -> Civic in no project
        rule.onNodeWithTag("draft_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_civic"))
        rule.onNodeWithTag("bot_toggle_civic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("new_session_civic")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("new_session_civic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_sentence")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Bot: Civic. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: No project. Change").assertIsDisplayed()
        rule.onNodeWithText("no project").assertIsDisplayed()

        // Back -> opened from Home top bar "+" -> opens draft directly with recent place (Orbit › Meridian)
        rule.onNodeWithTag("draft_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_plus").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_sentence")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Bot: Orbit. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: Meridian. Change").assertIsDisplayed()

        // 2. Bots sheet: shows Bots in roster order with project counts and chosen row marked
        rule.onNodeWithTag("draft_bot_selector").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_bots_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Bots").assertIsDisplayed()
        rule.onNodeWithTag("draft_bot_option_orbit").assertIsSelected()
        rule.onNode(hasTestTag("draft_bot_option_orbit") and hasText("4 projects")).assertIsDisplayed()
        captureScreenshot("i3-android-17-draft-sheet.png")

        // Bot-change rule: picking Juno (no Meridian project) falls back to "no project"
        rule.onNodeWithTag("draft_bot_option_juno").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_bots_sheet")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithContentDescription("Bot: Juno. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: No project. Change").assertIsDisplayed()

        // Projects sheet of Juno: shows projects + "No project" as last row
        rule.onNodeWithTag("draft_project_selector").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_projects_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Projects of Juno").assertIsDisplayed()
        rule.onNodeWithTag("draft_project_option_none").assertIsSelected()
        val homeTop = rule.onNodeWithTag("draft_project_option_p_home").fetchSemanticsNode().boundsInRoot.top
        val noneTop = rule.onNodeWithTag("draft_project_option_none").fetchSemanticsNode().boundsInRoot.top
        assertTrue("No project must be after Juno's projects", noneTop > homeTop)
        rule.onNodeWithTag("draft_project_option_p_home").performClick()
        rule.onNodeWithContentDescription("Project: Home. Change").assertIsDisplayed()

        // Switch back to Orbit, open Projects sheet, pick empty project "Atlas"
        rule.onNodeWithTag("draft_bot_selector").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_bots_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("draft_bot_option_orbit").performClick()
        rule.onNodeWithContentDescription("Bot: Orbit. Change").assertIsDisplayed()
        rule.onNodeWithContentDescription("Project: No project. Change").assertIsDisplayed()

        // Type text + attach a file, then pick empty project "Atlas" -> both survive!
        val prompt = "Start Atlas kickoff with the plan"
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_attachments")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("plan.md").assertIsDisplayed()

        rule.onNodeWithTag("draft_project_selector").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_projects_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Projects of Orbit").assertIsDisplayed()
        rule.onNodeWithTag("draft_project_option_p_atlas").performClick()
        rule.onNodeWithContentDescription("Project: Atlas. Change").assertIsDisplayed()
        rule.onNodeWithText(prompt).assertIsDisplayed()
        rule.onNodeWithText("plan.md").assertIsDisplayed()

        // Send starts the session in Orbit › Atlas with text and attached file
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        assertEquals("orbit", appState().conversation?.botId)
        assertEquals("p_atlas", appState().conversation?.projectId)
        assertTrue(
            appState().conversation?.items?.any { item ->
                val u = item.body as? ItemBody.User
                u != null && u.text == prompt && u.files.any { it.name == "plan.md" }
            } == true,
        )
    }
}
