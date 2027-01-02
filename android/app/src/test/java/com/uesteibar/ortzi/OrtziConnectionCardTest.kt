package com.uesteibar.ortzi

import androidx.compose.runtime.Recomposer
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.autofill.ContentDataType
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

private const val CONN_VALUE = "made-up-phone-9e2b"
private const val CARD = "request_card"
private const val TITLE = "request_title"

@RunWith(AndroidJUnit4::class)
class OrtziConnectionCardTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val state get() = (rule.activity.application as OrtziApp).ortziState
    private fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()
    private fun asksForFrames(): Boolean =
        rule.runOnUiThread { Recomposer.runningRecomposers.value.any { it.hasPendingWork } }

    private fun openCivicAndAsk(what: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { shown("composer_input") }
        askHere(what)
    }

    private fun askHere(what: String) {
        rule.waitUntil(10_000) { state.conversation?.composer?.turnRunning == false }
        rule.onNodeWithTag("composer_input").performTextInput("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { shown(CARD) }
        Espresso.closeSoftKeyboard()
    }

    private fun receipt(text: String) {
        rule.waitUntil(5_000) {
            state.conversation?.items.orEmpty().any { (it.body as? ItemBody.Receipt)?.text == text }
        }
    }

    @Test
    fun oneKey_maskedNoAutofill_sendsAndLeavesReceiptWithoutLeaking() {
        openCivicAndAsk("connect")
        rule.onNodeWithText("Civic wants to add linear").assertIsDisplayed()
        rule.onNodeWithText("npx -y @example/linear-mcp").assertIsDisplayed()
        rule.onNodeWithText("A tool server on the gateway. It gets this key.").assertIsDisplayed()
        rule.onNodeWithText("Saved on the gateway. The bot does not see it.").assertIsDisplayed()

        val field = rule.onNodeWithTag("connection_input_LINEAR_API_KEY")
        val config = field.fetchSemanticsNode().config
        assertTrue("Masked field has Password semantics", config.getOrNull(SemanticsProperties.Password) != null)
        assertEquals(
            "Masked field opts out of autofill",
            ContentDataType.None,
            config.getOrNull(SemanticsProperties.ContentDataType),
        )
        rule.onNodeWithContentDescription("Send the answer").assertIsNotEnabled()

        field.performTextInput(CONN_VALUE)
        rule.onNodeWithContentDescription("Send the answer").assertIsEnabled()
        field.performImeAction()

        receipt("Key sent · linear added, 12 tools")
        rule.waitUntil(5_000) { !shown(CARD) }
        val dumped = state.conversation.toString() + state.roster.toString()
        assertFalse("Secret value must not appear in state", dumped.contains(CONN_VALUE))
    }

    @Test
    fun keyAndSetting_defaultValue_addButton_andComposerStaysSeparate() {
        openCivicAndAsk("connect two")
        rule.onNodeWithText("Civic wants to add weather").assertIsDisplayed()
        rule.onNodeWithText("A tool server on the gateway. It gets these values.").assertIsDisplayed()
        rule.onNodeWithText("WEATHER_API_KEY").assertIsDisplayed()
        rule.onNodeWithText("WEATHER_UNITS").assertIsDisplayed()
        rule.onNodeWithText("Add").assertIsNotEnabled()

        val units = rule.onNodeWithTag("connection_input_WEATHER_UNITS")
        assertTrue(
            "Non-secret field is not masked",
            units.fetchSemanticsNode().config.getOrNull(SemanticsProperties.Password) == null,
        )

        // Typing into the composer queues instead of answering the connection card.
        rule.onNodeWithTag("composer_input").performClick()
        rule.onNodeWithTag("composer_input").performTextInput("Check tomorrow too")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { state.conversation?.queue?.messages?.any { it.text == "Check tomorrow too" } == true }
        assertTrue("Card stays open when composer sends", shown(CARD))

        rule.onNodeWithTag("connection_input_WEATHER_API_KEY").performTextInput(CONN_VALUE)
        rule.onNodeWithText("Add").assertIsEnabled()
        rule.onNodeWithText("Add").performClick()

        receipt("Key sent · weather added, 4 tools")
    }

    @Test
    fun failedConnect_showsErrorClearsFieldAndRetries() {
        openCivicAndAsk("connect fail")
        val field = rule.onNodeWithTag("connection_input_LINEAR_API_KEY")
        field.performTextInput("wrong-made-up-1")
        field.performImeAction()

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("It did not connect: 401 Unauthorized. Check the key."))
                .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("It did not connect: 401 Unauthorized. Check the key.").assertIsDisplayed()
        // Field is cleared for retry.
        rule.onNodeWithContentDescription("Send the answer").assertIsNotEnabled()

        rule.onNodeWithTag("connection_input_LINEAR_API_KEY").performTextInput(CONN_VALUE)
        rule.onNodeWithContentDescription("Send the answer").assertIsEnabled()
        rule.onNodeWithContentDescription("Send the answer").performClick()

        receipt("Key sent · linear added, 12 tools")
    }

    @Test
    fun swapRemoveMultiRowAndLongNamesFitTheCard() {
        openCivicAndAsk("connect swap")
        rule.onNodeWithText("Civic wants to replace the key of linear").assertIsDisplayed()
        rule.onNodeWithText("Its settings stay. The old key goes.").assertIsDisplayed()
        rule.onNodeWithTag("connection_input_LINEAR_API_KEY").performTextInput(CONN_VALUE)
        rule.onNodeWithContentDescription("Send the answer").performClick()
        receipt("Key replaced · linear, 12 tools")

        askHere("connect remove")
        rule.onNodeWithText("Civic wants to remove linear").assertIsDisplayed()
        rule.onNodeWithText("Allow").assertIsDisplayed()
        rule.onNodeWithText("Allow").performClick()
        receipt("Removed linear")

        askHere("connect pair")
        rule.onNodeWithText("1 of 2 ·", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Civic wants to add linear").assertIsDisplayed()
        rule.onNodeWithText("Skip").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("2 of 2 ·", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Civic wants to add weather").assertIsDisplayed()
        rule.onNodeWithText("Skip").performClick()
        rule.waitUntil(5_000) { !shown(CARD) }

        askHere("connect long")
        rule.onNodeWithText("Civic wants to add linear-issues-and-projects-server").assertIsDisplayed()
        val cardBounds = rule.onNodeWithTag(CARD).getBoundsInRoot()
        assertTrue("Long card stays within phone width (${cardBounds.right})", cardBounds.right <= 412.dp)
        rule.onNodeWithText("Skip").performClick()
        receipt("Skipped")
    }

    @Test
    fun connectingSpinner_turnsWhenVisibleAndAsksForNoFramesWhenFoldedOrGone() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { shown("composer_input") }
        rule.onNodeWithTag("composer_input").performTextInput("ask connect wait")
        rule.waitForIdle()
        // Hold the clock before the spinner starts: the test clock cancels an infinite animation
        // that starts while autoAdvance is on (see OrtziSessionDotsTest).
        rule.mainClock.autoAdvance = false
        rule.onNodeWithContentDescription("Send").performClick()
        repeat(40) {
            if (shown("connection_spinner")) return@repeat
            Thread.sleep(25)
            rule.mainClock.advanceTimeBy(100)
        }
        rule.onNodeWithText("Connecting…").assertIsDisplayed()
        val first = rule.onNodeWithTag("connection_spinner").captureToImage().asAndroidBitmap()
        rule.mainClock.advanceTimeBy(300)
        val turned = rule.onNodeWithTag("connection_spinner").captureToImage().asAndroidBitmap()
        assertFalse("Visible connecting spinner stands still", first.sameAs(turned))
        assertTrue("Visible connecting spinner asks for frames", asksForFrames())

        // Folding the card removes the spinner from composition: no frames requested.
        rule.onNodeWithTag(TITLE).performClick()
        repeat(40) {
            if (state.conversation?.requestFolded == true) return@repeat
            Thread.sleep(25)
            rule.mainClock.advanceTimeBy(50)
        }
        rule.mainClock.advanceTimeBy(1_000)
        assertFalse("Folded connecting spinner still asks for frames", asksForFrames())

        // Unfolding brings it back and asks for frames again.
        rule.onNodeWithTag(TITLE).performClick()
        repeat(40) {
            if (state.conversation?.requestFolded == false) return@repeat
            Thread.sleep(25)
            rule.mainClock.advanceTimeBy(50)
        }
        rule.mainClock.advanceTimeBy(1_000)
        assertTrue("Unfolded connecting spinner asks for frames", asksForFrames())

        // Skipping dismisses the card and stops requesting frames once the turn ends.
        rule.onNodeWithText("Skip").performClick()
        repeat(80) {
            if (state.conversation?.request == null && state.conversation?.composer?.turnRunning == false) {
                return@repeat
            }
            Thread.sleep(50)
            rule.mainClock.advanceTimeBy(100)
        }
        rule.mainClock.advanceTimeBy(1_000)
        assertFalse("Dismissed card still asks for frames", asksForFrames())
    }
}

/** With animations off, the connecting spinner stands still and asks for no frames. */
@RunWith(AndroidJUnit4::class)
class OrtziConnectionSpinnerWithoutMotionTest {
    private object NoMotion : MotionDurationScale {
        override val scaleFactor = 0f
    }

    @get:Rule
    val rule = createDemoComposeRule(NoMotion)

    private fun asksForFrames(): Boolean =
        rule.runOnUiThread { Recomposer.runningRecomposers.value.any { it.hasPendingWork } }

    @Test
    fun connectingSpinnerStandsStillWithReducedMotion() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { rule.onAllNodes(hasTestTag("composer_input")).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithTag("composer_input").performTextInput("ask connect wait")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { rule.onAllNodes(hasTestTag("connection_spinner")).fetchSemanticsNodes().isNotEmpty() }

        rule.mainClock.autoAdvance = false
        val first = rule.onNodeWithTag("connection_spinner").captureToImage().asAndroidBitmap()
        rule.mainClock.advanceTimeBy(450)
        val later = rule.onNodeWithTag("connection_spinner").captureToImage().asAndroidBitmap()
        assertTrue("Spinner moved with reduced motion", first.sameAs(later))
        assertFalse("Spinner asks for frames with reduced motion", asksForFrames())
    }
}
