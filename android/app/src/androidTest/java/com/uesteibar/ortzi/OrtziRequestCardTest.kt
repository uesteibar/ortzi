package com.uesteibar.ortzi

import android.os.Bundle
import android.text.InputType
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import androidx.compose.ui.autofill.ContentDataType
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.height
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Made up. It stands for a key, a password and a code. */
private const val VALUE = "made-up-7f3a"
private const val CARD = "request_card"
private const val WITH_TASKS = "s_mer378"

/** A card of every kind that the gateway can put to him. The demo brings each on a message. */
@RunWith(AndroidJUnit4::class)
class OrtziRequestCardTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    private fun ask(what: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { shown("composer_input") }
        rule.onNodeWithTag("composer_input").performTextInput("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { shown(CARD) }
        Espresso.closeSoftKeyboard()
    }

    private fun receipt(text: String) {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("$text ·", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    /** All that another app with access to the screen can read off it. */
    private fun everythingSaid(): String {
        fun words(node: AccessibilityNodeInfo?): String {
            if (node == null) return ""
            val own = listOf(node.text, node.contentDescription, node.hintText, node.stateDescription)
            return own.joinToString(" ") + (0 until node.childCount).joinToString(" ") { words(node.getChild(it)) }
        }
        val screen = InstrumentationRegistry.getInstrumentation().uiAutomation
        var said = ""
        // The tree follows the screen a moment later. The composer names the bot on every screen here.
        rule.waitUntil(10_000) {
            said = words(screen.rootInActiveWindow)
            said.contains("Civic")
        }
        return said
    }

    private fun aMaskedFieldTakes(kind: String, title: String, label: String, receipt: String) {
        ask(kind)
        rule.onNodeWithText(title).assertIsDisplayed()
        val field = rule.onNodeWithTag("secret_input")
        assertTrue(
            "$label is masked",
            field.fetchSemanticsNode().config.getOrNull(SemanticsProperties.Password) != null,
        )
        assertEquals(
            listOf(label),
            field.fetchSemanticsNode().config[SemanticsProperties.ContentDescription],
        )
        field.performTextInput(VALUE)
        assertFalse("the value can be read off the screen", everythingSaid().contains(VALUE))
        assertEquals(
            "no password manager is offered the value",
            ContentDataType.None,
            field.fetchSemanticsNode().config.getOrNull(SemanticsProperties.ContentDataType),
        )
        field.performImeAction()
        receipt(receipt)
        assertFalse("the value can be read after it went", everythingSaid().contains(VALUE))
        assertFalse("the card has gone", shown(CARD))
    }

    @Test
    fun key_goesFromItsMaskedField() =
        aMaskedFieldTakes("key", "Civic needs an API key", "Value", "Key sent")

    @Test
    fun sudoPassword_goesFromItsMaskedField() =
        aMaskedFieldTakes("sudo", "Civic needs the sudo password", "Password", "Password sent")

    @Test
    fun masterPassword_goesFromItsMaskedField() =
        aMaskedFieldTakes("unlock", "Unlock Bitwarden", "Master password", "Password sent")

    @Test
    fun oneTimeCode_goesFromItsMaskedField() =
        aMaskedFieldTakes("code", "Civic needs a one-time code", "Code", "Code sent")

    @Test
    fun key_canBeSkipped() {
        ask("key")
        rule.onNodeWithText("EXAMPLE_API_KEY").assertIsDisplayed()
        rule.onNodeWithText("Saved on the gateway. The bot does not see it.").assertIsDisplayed()
        rule.onNodeWithText("Skip").performClick()
        receipt("Skipped")
    }

    /** What the system saves of the screen must not hold the value, so it does not come back. */
    @Test
    fun maskedField_isNotSavedWithTheScreen() {
        ask("sudo")
        rule.onNodeWithTag("secret_input").performTextInput(VALUE)
        val saved = Bundle()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            InstrumentationRegistry.getInstrumentation().callActivityOnSaveInstanceState(rule.activity, saved)
        }
        val parcel = android.os.Parcel.obtain()
        parcel.writeBundle(saved)
        val bytes = parcel.marshall()
        parcel.recycle()
        assertFalse(String(bytes, Charsets.UTF_16LE).contains(VALUE))
        assertFalse(String(bytes, 1, bytes.size - 1, Charsets.UTF_16LE).contains(VALUE))
        assertFalse(String(bytes, Charsets.UTF_8).contains(VALUE))

        rule.activityRule.scenario.recreate()
        rule.waitUntil(5_000) { shown("secret_input") }
        assertFalse(everythingSaid().contains(VALUE))
        rule.onNodeWithText("Password").assertIsDisplayed()
    }

    @Test
    fun maskedField_asksTheKeyboardForNoSuggestions() {
        ask("key")
        rule.onNodeWithTag("secret_input").performClick()
        rule.waitForIdle()
        val info = EditorInfo()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            rule.activity.currentFocus!!.onCreateInputConnection(info)
        }
        assertEquals(
            InputType.TYPE_TEXT_VARIATION_PASSWORD,
            info.inputType and InputType.TYPE_MASK_VARIATION,
        )
        assertEquals(0, info.inputType and InputType.TYPE_TEXT_FLAG_AUTO_CORRECT)
    }

    @Test
    fun composerUnderAMaskedField_queues() {
        ask("sudo")
        rule.onNodeWithTag("composer_input").performTextInput("Restart the other one too")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { shown("queue_tray") }
        rule.onNodeWithTag(CARD).assertIsDisplayed()
    }

    @Test
    fun login_needsANameAndAPassword() {
        ask("login")
        rule.onNodeWithText("https://example.com").assertIsDisplayed()
        rule.onNodeWithText("Save login").performScrollTo().assertIsNotEnabled()
        rule.onNodeWithTag("login_name").performTextInput("someone@example.com")
        rule.onNodeWithText("Save login").assertIsNotEnabled()
        rule.onNodeWithTag("login_password").performTextInput(VALUE)
        val said = everythingSaid()
        assertTrue("the name is no secret", said.contains("someone@example.com"))
        assertFalse(said.contains(VALUE))
        Espresso.closeSoftKeyboard()
        rule.onNodeWithText("Save login").performScrollTo().assertIsEnabled().performClick()
        receipt("Login sent")
    }

    @Test
    fun longChoices_showAllTheirText() {
        ask("long")
        val choices = rule.onAllNodes(
            hasClickAction() and hasAnyAncestor(hasTestTag(CARD)) and hasText(" the ", substring = true),
        ).fetchSemanticsNodes()
        assertEquals(2, choices.size)
        for (node in choices) {
            val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            val text = rule.onNodeWithText(node.config[SemanticsProperties.Text].first().text, useUnmergedTree = true)
            text.fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult]
                .action!!.invoke(layouts)
            assertTrue("it wraps", layouts.single().lineCount > 1)
            assertFalse("nothing is cut", layouts.single().hasVisualOverflow)
        }
        rule.onNodeWithText("A redacted excerpt", substring = true).performClick()
        receipt("Answered: A redacted excerpt and the reason. This is faster to triage, but some private text can leave the store.")
    }

    @Test
    fun tallCard_scrollsInsideItselfAndLeavesTheComposer() {
        ask("tall")
        rule.onNodeWithTag("composer_input").assertIsDisplayed()
        rule.onNodeWithText("Which of these steps goes first?").assertIsDisplayed()
        rule.onNodeWithText("Step 9.", substring = true).performScrollTo().assertIsDisplayed()
        rule.onNodeWithTag("composer_input").assertIsDisplayed()
        rule.onNodeWithText("Step 9.", substring = true).performClick()
        receipt("Answered: Step 9. Move this part first, run its checks, and leave the other parts as they are until it is done.")
    }

    @Test
    fun closedTaskList_takesOnlyItsLineFromATallCard() {
        val state = (rule.activity.application as OrtziApp).ortziState
        rule.runOnUiThread { state.openConversation(WITH_TASKS) }
        rule.waitUntil(5_000) { state.conversation?.id == WITH_TASKS }
        rule.onNodeWithContentDescription("Stop the turn").performClick()
        rule.waitUntil(5_000) { state.conversation?.composer?.turnRunning == false }
        rule.runOnUiThread {
            state.updateDraft(WITH_TASKS, "ask tall")
            state.submitComposer(WITH_TASKS)
        }
        rule.waitUntil(5_000) { shown(CARD) }

        rule.onNodeWithTag("tasks_toggle").assertIsDisplayed()
        rule.onNodeWithTag("composer_input").assertIsDisplayed()
        val card = rule.onNodeWithTag(CARD).getBoundsInRoot()
        val screen = rule.onNodeWithTag("chat_screen").getBoundsInRoot()
        assertTrue("the card has ${card.height} of ${screen.height}", card.height > screen.height / 2)
    }

    @Test
    fun severalChoices_goTogetherWithSend() {
        ask("many")
        val send = rule.onNodeWithText("Send")
        send.assertIsNotEnabled()
        rule.onNodeWithText("Linux").performClick().assertIsOn()
        rule.onNodeWithText("Android").performClick().assertIsOn()
        rule.onNodeWithText("Android").performClick().assertIsOff()
        rule.onNodeWithText("macOS").performClick()
        send.assertIsEnabled().performClick()
        receipt("Answered: macOS, Linux")
    }

    @Test
    fun severalQuestions_comeOneAfterAnother() {
        ask("three")
        rule.onNodeWithText("1 of 3", substring = true).assertIsDisplayed()
        // A day line of the chat can read "Tuesday" too: only the choice takes a click.
        rule.onNode(hasText("Tuesday") and hasClickAction()).performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("2 of 3", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("question_input").performTextInput("That we meet at ten")
        rule.onNodeWithTag("question_input").performImeAction()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("3 of 3", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.onNodeWithText("Juno").performClick()
        rule.onNodeWithText("Send").performClick()
        receipt("Answered: Juno")
    }

    @Test
    fun approvalOfAnEdit_offersOnlyWhatTheGatewayTakes() {
        ask("edit")
        rule.onNodeWithText("Civic wants to edit a file").assertIsDisplayed()
        rule.onNodeWithText("+ Ask before a release and before a tag.", substring = true).assertIsDisplayed()
        val actions = rule.onAllNodes(hasClickAction() and hasAnyAncestor(hasTestTag(CARD)))
            .fetchSemanticsNodes().map { it.config[SemanticsProperties.Text].first().text }
        assertEquals(listOf("Deny", "Allow once"), actions)
        rule.onNodeWithText("Deny").performClick()
        receipt("Denied")
    }

    @Test
    fun unknownRequest_saysWhereToAnswerAndOffersNothing() {
        ask("other")
        rule.onNodeWithText("Civic is waiting for you").assertIsDisplayed()
        rule.onNodeWithText("Ortzi cannot show this request. Answer it in the official app.").assertIsDisplayed()
        val actions = rule.onAllNodes(hasClickAction() and hasAnyAncestor(hasTestTag(CARD)))
        assertEquals(0, actions.fetchSemanticsNodes().size)
    }
}
