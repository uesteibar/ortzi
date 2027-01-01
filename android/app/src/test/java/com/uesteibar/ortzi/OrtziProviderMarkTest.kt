package com.uesteibar.ortzi

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.uesteibar.ortzi.ui.setApart
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** The mark of the provider that serves the composer's model, against the fixture backend. */
@RunWith(AndroidJUnit4::class)
class OrtziProviderMarkTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun openSession() {
        rule.awaitShown("home_list")
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).ortziState.openConversation("s_mer378")
        }
        rule.awaitShown("chat_screen")
        rule.awaitShown("composer_box")
    }

    /** Whether [drawing] stands in the control that is tagged [control]. */
    private fun stands(drawing: String, control: String) = rule
        .onAllNodes(hasTestTag(drawing) and hasAnyAncestor(hasTestTag(control)), useUnmergedTree = true)
        .fetchSemanticsNodes().size == 1

    private fun take(modelId: String) {
        rule.openAllModels()
        rule.onNodeWithTag("model_search_input").performTextInput(modelId.substringAfter('/').replace('-', ' '))
        rule.awaitShown("model_match_$modelId")
        rule.onNodeWithTag("model_match_$modelId").performClick()
        rule.awaitNotShown("model_sheet")
        rule.closeControls()
    }

    @Test
    fun atRestTheMarkStandsBeforeTheMicrophoneAlsoBesideStopAndOpensTheSheet() {
        openSession()
        rule.awaitShown("composer_mark")

        assertTrue(stands("provider_mark_claude", "composer_mark"))
        rule.onNodeWithTag("composer_mark")
            .assertContentDescriptionEquals("Model Opus 5.6, provider Anthropic, effort High, approvals Ask")
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
        val mark = rule.onNodeWithTag("composer_mark").getUnclippedBoundsInRoot()
        val mic = rule.onNodeWithTag("composer_mic").getUnclippedBoundsInRoot()
        assertTrue("the mark is not before the microphone", mark.right <= mic.left)
        val stop = rule.onNodeWithTag("composer_action").getUnclippedBoundsInRoot()
        assertTrue("the microphone is not before Stop", mic.right <= stop.left)

        rule.onNodeWithTag("composer_mark").performClick()
        rule.awaitShown("controls_sheet")
    }

    @Test
    fun openTheMarkStandsBeforeTheNameAndFollowsTheProviderOfTheModelTaken() {
        openSession()
        rule.openComposer()
        rule.awaitNotShown("composer_mark")
        assertTrue(stands("provider_mark_claude", "composer_name"))

        take("openai/gpt-6.2-sol")
        rule.openComposer()
        rule.waitUntil(5_000) { stands("provider_mark_openai", "composer_name") }
        rule.onNodeWithTag("composer_name").assertContentDescriptionEquals(
            "Model GPT-6.2 Sol, provider OpenAI, effort High, approvals Ask",
        )

        take("openrouter/gemma-4-27b")
        rule.openComposer()
        rule.waitUntil(5_000) { stands("provider_mark_openrouter", "composer_name") }

        take("homelab/homelab-70b")
        rule.openComposer()
        rule.waitUntil(5_000) { stands("provider_letter_H", "composer_name") }
    }

    @Test
    fun aNewSessionHasTheMarkAndTheOneOfTheModelPickedForIt() {
        rule.awaitShown("home_list")
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.awaitShown("project_plus_orbit:p_meridian")
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.awaitShown("draft_screen")
        Espresso.closeSoftKeyboard()
        rule.openComposer()
        assertTrue(stands("provider_mark_claude", "composer_name"))

        take("homelab/homelab-70b")
        rule.openComposer()
        rule.waitUntil(5_000) { stands("provider_letter_H", "composer_name") }
    }

    @Test
    fun everyMarkOfTheFolderIsDrawnInsideItsSquare() {
        val assets = InstrumentationRegistry.getInstrumentation().targetContext.assets
        val marks = assets.list("provider-marks").orEmpty().filter { it.endsWith(".svg") }
        assertTrue("the marks are not in the app", marks.size > 20)
        val square = Rect(-0.5f, -0.5f, 24.5f, 24.5f)
        for (file in marks) {
            val svg = assets.open("provider-marks/$file").bufferedReader().use { it.readText() }
            val paths = Regex("""\sd="([^"]+)"""").findAll(svg).map { it.groupValues[1] }.toList()
            assertTrue("$file has no path", paths.isNotEmpty())
            for (data in paths) {
                val bounds = PathParser().parsePathString(setApart(data)).toPath().getBounds()
                assertEquals("$file is drawn outside of its square: $bounds", true, square.contains(bounds.topLeft) && square.contains(bounds.bottomRight))
            }
        }
    }
}
