package com.uesteibar.ortzi

import android.text.InputType
import android.view.KeyEvent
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
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** What the fields that take his words ask of a soft keyboard, and what a real keyboard does in them. */
@RunWith(AndroidJUnit4::class)
class OrtziKeyboardTest : KeyboardScreen() {
    private fun ask(what: String) {
        openCivic()
        rule.onNodeWithTag("composer_input").performTextInput("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        await("request_card")
    }

    private fun assertSentenceCapitals(expected: Boolean, tag: String) = assertEquals(
        "sentence capitals in $tag",
        expected,
        keyboardOn(tag).second.inputType and InputType.TYPE_TEXT_FLAG_CAP_SENTENCES != 0,
    )

    private fun shiftEnter() {
        val shift = KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON
        key(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.ACTION_DOWN, shift)
        press(KeyEvent.KEYCODE_ENTER, shift)
        key(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.ACTION_UP)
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
        rule.giveTime(1_000) // A stop takes a moment to show.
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
        rule.giveTime(1_000) // A stop takes a moment to show.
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
        rule.giveTime(500)
        assertEquals("Two", state.draftFor(CIVIC))
        assertTrue(said().none { it.text == "Two" })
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
