package com.uesteibar.ortzi

import android.view.KeyEvent
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.lifecycle.Lifecycle
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

/** Made up. It stands for a key, a password and a code. */
private const val VALUE = "made-up-7f3a"
private const val CIVIC = "c_civic"

/**
 * Where what he types goes while a card asks for a value. In the composer a key or a password would
 * go to the bot, so these tests press keys and never say into which field.
 */
@RunWith(AndroidJUnit4::class)
class OrtziTypingTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val state get() = (rule.activity.application as OrtziApp).ortziState
    private val device get() = InstrumentationRegistry.getInstrumentation()

    private fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    private fun keyboardIsOpen(): Boolean = rule.runOnUiThread {
        ViewCompat.getRootWindowInsets(rule.activity.window.decorView)!!
            .isVisible(WindowInsetsCompat.Type.ime())
    }

    private fun type(text: String) {
        rule.waitForIdle()
        device.sendStringSync(text)
        rule.waitForIdle()
    }

    private fun enter() = device.sendKeyDownUpSync(KeyEvent.KEYCODE_ENTER)

    private fun receipt(text: String) = rule.waitUntil(5_000) {
        state.conversation?.items.orEmpty().any { (it.body as? ItemBody.Receipt)?.text == text }
    }

    private fun cardComes() = rule.waitUntil(5_000) { shown("request_card") }

    @Before
    fun openCivic() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { shown("composer_input") }
    }

    /** He taps the composer, types and sends, as he does. */
    private fun ask(what: String) {
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
        type("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        cardComes()
    }

    /** The card comes on its own, and [draft] is in the composer then. */
    private fun cardComesBeside(draft: String) {
        rule.runOnUiThread {
            state.updateDraft(CIVIC, "ask key")
            state.submitComposer(CIVIC)
            state.updateDraft(CIVIC, draft)
        }
        cardComes()
    }

    private fun theComposerHasNothing() {
        assertEquals("", state.draftFor(CIVIC))
        assertTrue(state.conversation!!.queue.messages.isEmpty())
    }

    private fun whatHeTypesIsTheAnswer(kind: String, receipt: String) {
        ask(kind)
        type(VALUE)
        theComposerHasNothing()
        assertTrue("the keyboard stays", keyboardIsOpen())
        enter()
        receipt(receipt)
        theComposerHasNothing()
        rule.onNodeWithTag("composer_input").assertIsFocused()
        rule.waitUntil(5_000) { keyboardIsOpen() }
    }

    @Test
    fun key_takesWhatHeTypesWhenItsCardComes() = whatHeTypesIsTheAnswer("key", "Key sent")

    @Test
    fun sudo_takesWhatHeTypesWhenItsCardComes() = whatHeTypesIsTheAnswer("sudo", "Password sent")

    @Test
    fun masterPassword_takesWhatHeTypesWhenItsCardComes() = whatHeTypesIsTheAnswer("unlock", "Password sent")

    @Test
    fun code_takesWhatHeTypesWhenItsCardComes() = whatHeTypesIsTheAnswer("code", "Code sent")

    @Test
    fun login_takesTheNameFirst() {
        ask("login")
        type("someone@example.com")
        theComposerHasNothing()
        rule.onNodeWithText("someone@example.com").assertIsFocused()
        rule.onNodeWithTag("login_password").performClick()
        type(VALUE)
        enter()
        receipt("Login sent")
        theComposerHasNothing()
        rule.onNodeWithTag("composer_input").assertIsFocused()
    }

    @Test
    fun closedKeyboard_staysClosedAndOpensWithATap() {
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
        Espresso.closeSoftKeyboard()
        rule.waitUntil(5_000) { !keyboardIsOpen() }
        cardComesBeside(draft = "")
        rule.onNodeWithTag("secret_input").assertIsFocused()
        Thread.sleep(800) // A keyboard that opens needs a moment.
        assertFalse("the keyboard stays closed", keyboardIsOpen())
        type(VALUE) // A keyboard with real keys.
        theComposerHasNothing()

        rule.onNodeWithTag("secret_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
    }

    @Test
    fun closedKeyboard_staysClosedWhenTheCursorComesBack() {
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
        Espresso.closeSoftKeyboard()
        rule.waitUntil(5_000) { !keyboardIsOpen() }
        cardComesBeside(draft = "")
        type(VALUE)
        enter()
        receipt("Key sent")
        rule.onNodeWithTag("composer_input").assertIsFocused()
        Thread.sleep(800)
        assertFalse("the keyboard stays closed", keyboardIsOpen())
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
    }

    @Test
    fun withoutTheCursor_nothingTakesItAndNoKeyboardOpens() {
        cardComesBeside(draft = "")
        Thread.sleep(800)
        rule.onNodeWithTag("secret_input").assertIsNotFocused()
        assertFalse(keyboardIsOpen())
    }

    @Test
    fun textInTheComposer_keepsTheCursorUntilItIsSent() {
        rule.onNodeWithTag("composer_input").performClick()
        cardComesBeside(draft = "And tell me")
        rule.onNodeWithTag("composer_input").assertIsFocused()
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { state.conversation!!.queue.messages.any { it.text == "And tell me" } }

        type(VALUE)
        assertEquals("", state.draftFor(CIVIC))
        enter()
        receipt("Key sent")
        assertEquals(listOf("And tell me"), state.conversation!!.queue.messages.map { it.text })
    }

    @Test
    fun comingBackFromAnotherApp_putsTheCursorIntoTheField() {
        ask("key")
        rule.onNodeWithTag("composer_input").performClick()
        rule.onNodeWithTag("composer_input").assertIsFocused()
        // Where he copies the key.
        rule.activityRule.scenario.moveToState(Lifecycle.State.STARTED)
        rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        type(VALUE)
        theComposerHasNothing()
        enter()
        receipt("Key sent")
    }

    @Test
    fun composer_takesAMessageWhenHeTapsItUnderACard() {
        ask("sudo")
        rule.onNodeWithTag("composer_input").performClick()
        type("wait")
        assertEquals("wait", state.draftFor(CIVIC))
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { state.conversation!!.queue.messages.any { it.text == "wait" } }
        assertTrue(shown("request_card"))
    }
}
