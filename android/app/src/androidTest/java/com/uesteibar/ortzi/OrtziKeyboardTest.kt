package com.uesteibar.ortzi

import android.os.SystemClock
import android.text.InputType
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

private const val CIVIC = "c_civic"

/** A session of the demo whose turn runs. */
private const val RUNNING = "s_mer378"

/** What the fields that take his words ask of a soft keyboard, and what a real keyboard does in them. */
@RunWith(AndroidJUnit4::class)
class OrtziKeyboardTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val state get() = (rule.activity.application as OrtziApp).ortziState
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()

    private fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    private fun await(tag: String) = rule.waitUntil(5_000) { shown(tag) }

    private fun openCivic() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        await("composer_input")
    }

    private fun ask(what: String) {
        openCivic()
        rule.onNodeWithTag("composer_input").performTextInput("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        await("request_card")
    }

    /** What a soft keyboard holds once he has tapped the field with [tag], and what the field told it. */
    private fun keyboardOn(tag: String): Pair<InputConnection, EditorInfo> {
        rule.onNodeWithTag(tag).performClick()
        rule.waitForIdle()
        // The window of the field: a dialog has one of its own.
        val window = (rule.onNodeWithTag(tag).fetchSemanticsNode().root as ViewRootForTest).view
        val info = EditorInfo()
        val connection = rule.runOnUiThread { checkNotNull(window.findFocus().onCreateInputConnection(info)) }
        return connection to info
    }

    private fun assertSentenceCapitals(expected: Boolean, tag: String) = assertEquals(
        "sentence capitals in $tag",
        expected,
        keyboardOn(tag).second.inputType and InputType.TYPE_TEXT_FLAG_CAP_SENTENCES != 0,
    )

    /** One event of a key, as a real keyboard gives it. */
    private fun key(code: Int, action: Int, meta: Int = 0, repeat: Int = 0, flags: Int = 0) {
        val now = SystemClock.uptimeMillis()
        instrumentation.sendKeySync(
            KeyEvent(now, now, action, code, repeat, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, flags),
        )
        rule.waitForIdle()
    }

    private fun press(code: Int, meta: Int = 0, flags: Int = 0) {
        key(code, KeyEvent.ACTION_DOWN, meta, flags = flags)
        key(code, KeyEvent.ACTION_UP, meta, flags = flags)
    }

    private fun enter() = press(KeyEvent.KEYCODE_ENTER)

    private fun shiftEnter() {
        val shift = KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON
        key(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.ACTION_DOWN, shift)
        press(KeyEvent.KEYCODE_ENTER, shift)
        key(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.ACTION_UP)
    }

    /** He taps the composer and types on a real keyboard. */
    private fun type(text: String) {
        rule.onNodeWithTag("composer_input").performClick()
        rule.waitForIdle()
        instrumentation.sendStringSync(text)
        rule.waitForIdle()
    }

    private fun said(): List<ItemBody.User> = state.conversation?.items.orEmpty().mapNotNull { it.body as? ItemBody.User }

    private fun awaitSent(text: String) {
        rule.waitUntil(5_000) { said().any { it.text == text } }
    }

    /** Orbit's session with a turn that runs. */
    private fun openRunningSession() {
        rule.runOnUiThread { state.openConversation(RUNNING) }
        await("composer_input")
        rule.waitUntil(5_000) { state.conversation?.composer?.turnRunning == true }
    }

    @Test
    fun enter_sends() {
        openCivic()
        type("One")
        enter()
        awaitSent("One")
        assertEquals("", state.draftFor(CIVIC))
    }

    @Test
    fun keypadEnter_sends() {
        openCivic()
        type("One")
        press(KeyEvent.KEYCODE_NUMPAD_ENTER)
        awaitSent("One")
        assertEquals("", state.draftFor(CIVIC))
    }

    @Test
    fun shiftEnter_addsALine() {
        openCivic()
        type("One")
        shiftEnter()
        type("Two")
        assertEquals("One\nTwo", state.draftFor(CIVIC))
        assertTrue(said().none { it.text.startsWith("One") })
    }

    @Test
    fun enterDuringATurn_steers() {
        openRunningSession()
        type("Flag first")
        enter()
        awaitSent("Flag first")
        assertTrue(said().last { it.text == "Flag first" }.steer)
        assertEquals("", state.draftFor(RUNNING))
    }

    @Test
    fun enterWithAnEmptyComposer_doesNotStartARecording() {
        var recordings = 0
        rule.runOnUiThread {
            state.setVoiceRecorderForTest(
                factory = { recordings++; error("no microphone in this test") },
                permissionGranted = true,
            )
        }
        openCivic()
        val before = said()
        rule.onNodeWithTag("composer_input").performClick()
        enter()
        press(KeyEvent.KEYCODE_NUMPAD_ENTER)
        assertEquals("", state.draftFor(CIVIC))
        assertEquals(0, recordings)
        assertEquals(before, said())
    }

    @Test
    fun enterWithOnlySpaces_addsNoLineAndSendsNothing() {
        openCivic()
        type("  ")
        enter()
        assertEquals("  ", state.draftFor(CIVIC))
    }

    @Test
    fun enterWithAnEmptyComposer_neverStopsATurn() {
        openRunningSession()
        rule.onNodeWithTag("composer_input").performClick()
        enter()
        Thread.sleep(1_000) // A stop takes a moment to show.
        assertTrue(state.conversation!!.composer.turnRunning)
        rule.onNodeWithContentDescription("Stop the turn").assertExists()
    }

    @Test
    fun twoPressesBeforeTheScreenFollows_sendOnceAndStopNothing() {
        openRunningSession()
        type("Flag first")
        val window = (rule.onNodeWithTag("composer_input").fetchSemanticsNode().root as ViewRootForTest).view
        // Both in one go, as after a slow frame: the field still shows the words for the second one.
        rule.runOnUiThread {
            repeat(2) {
                window.dispatchKeyEventPreIme(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER))
                window.dispatchKeyEventPreIme(KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_ENTER))
            }
        }
        awaitSent("Flag first")
        Thread.sleep(1_000) // A stop takes a moment to show.
        assertTrue(state.conversation!!.composer.turnRunning)
        assertEquals(1, said().count { it.text == "Flag first" })
    }

    @Test
    fun aHeldEnter_sendsOnce() {
        openCivic()
        type("One")
        key(KeyEvent.KEYCODE_ENTER, KeyEvent.ACTION_DOWN)
        awaitSent("One")
        // The next words are there while the key is still down.
        rule.runOnUiThread { state.updateDraft(CIVIC, "Two") }
        rule.waitForIdle()
        key(KeyEvent.KEYCODE_ENTER, KeyEvent.ACTION_DOWN, repeat = 1)
        key(KeyEvent.KEYCODE_ENTER, KeyEvent.ACTION_DOWN, repeat = 2)
        key(KeyEvent.KEYCODE_ENTER, KeyEvent.ACTION_UP)
        Thread.sleep(500)
        assertEquals("Two", state.draftFor(CIVIC))
        assertTrue(said().none { it.text == "Two" })
    }

    @Test
    fun enterOfASoftKeyboard_addsALine() {
        openCivic()
        type("One")
        press(KeyEvent.KEYCODE_ENTER, flags = KeyEvent.FLAG_SOFT_KEYBOARD or KeyEvent.FLAG_KEEP_TOUCH_MODE)
        type("Two")
        val (keyboard) = keyboardOn("composer_input")
        rule.runOnUiThread { keyboard.commitText("\n", 1) }
        rule.waitForIdle()
        assertEquals("One\nTwo\n", state.draftFor(CIVIC))
        assertTrue(said().none { it.text.startsWith("One") })
    }

    @Test
    fun enterWhileTheKeyboardComposes_doesNotSend() {
        openCivic()
        val (keyboard) = keyboardOn("composer_input")
        val window = (rule.onNodeWithTag("composer_input").fetchSemanticsNode().root as ViewRootForTest).view
        var taken = true
        // In one go: the real keyboard ends a composition that it did not start itself.
        rule.runOnUiThread {
            keyboard.setComposingText("にほ", 1)
            taken = window.dispatchKeyEventPreIme(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER))
        }
        assertFalse("the press is the keyboard's", taken)
        Thread.sleep(500)
        assertTrue(said().none { "にほ" in it.text })
        assertEquals("にほ", state.draftFor(CIVIC))
        // Once the words are in, the next press sends them.
        rule.runOnUiThread { keyboard.finishComposingText() }
        rule.waitForIdle()
        enter()
        awaitSent("にほ")
    }

    @Test
    fun enterWithTheSkillListOpen_completesTheFirstRow() {
        openCivic()
        val before = said()
        type("/meet")
        await("slash_row_meeting-notes")
        enter()
        assertEquals("/meeting-notes ", state.draftFor(CIVIC))
        assertEquals(before, said())
        type("today")
        assertEquals("/meeting-notes today", state.draftFor(CIVIC))
    }

    @Test
    fun enterOnASkillTypedWhole_sendsIt() {
        openCivic()
        type("/meeting-notes")
        await("slash_row_meeting-notes")
        enter()
        awaitSent("/meeting-notes")
        assertEquals("", state.draftFor(CIVIC))
    }

    @Test
    fun enterDuringATurnOnASkill_queuesIt() {
        openRunningSession()
        type("/proofread")
        await("slash_row_proofread")
        enter()
        rule.waitUntil(5_000) { state.conversation!!.queue.messages.any { it.text == "/proofread" } }
        assertTrue(state.conversation!!.composer.turnRunning)
        assertEquals("", state.draftFor(RUNNING))
    }

    @Test
    fun enterInANewSession_startsIt() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_civic"))
        rule.onNodeWithTag("bot_toggle_civic").performClick()
        await("new_session_civic")
        rule.onNodeWithTag("new_session_civic").performClick()
        await("draft_sentence")
        type("One")
        enter()
        rule.waitUntil(5_000) { state.activeDraft == null }
        awaitSent("One")
    }

    @Test
    fun composer_asksForSentenceCapitals() {
        openCivic()
        assertSentenceCapitals(true, "composer_input")
    }

    @Test
    fun composerOfANewSession_asksForSentenceCapitals() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_civic"))
        rule.onNodeWithTag("bot_toggle_civic").performClick()
        await("new_session_civic")
        rule.onNodeWithTag("new_session_civic").performClick()
        await("draft_sentence")
        assertSentenceCapitals(true, "composer_input")
    }

    @Test
    fun anotherAnswer_asksForSentenceCapitals() {
        ask("many")
        assertSentenceCapitals(true, "question_input")
    }

    @Test
    fun aKeyField_asksForNoCapitals() {
        ask("key")
        assertSentenceCapitals(false, "secret_input")
    }

    @Test
    fun theFieldsOfALogin_askForNoCapitals() {
        ask("login")
        assertSentenceCapitals(false, "login_name")
        assertSentenceCapitals(false, "login_password")
    }

    @Test
    fun rename_asksForSentenceCapitals() {
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        await("session_s_mer366")
        rule.onNodeWithTag("session_s_mer366").performTouchInput { longClick() }
        await("menu_rename")
        rule.onNodeWithTag("menu_rename").performClick()
        await("rename_input")
        assertSentenceCapitals(true, "rename_input")
    }
}
