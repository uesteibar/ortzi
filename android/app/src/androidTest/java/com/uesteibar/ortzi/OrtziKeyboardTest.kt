package com.uesteibar.ortzi

import android.text.InputType
import android.view.inputmethod.EditorInfo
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
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** What the fields that take his words ask of a soft keyboard, and what a real keyboard does in them. */
@RunWith(AndroidJUnit4::class)
class OrtziKeyboardTest {

    @get:Rule
    val rule = createDemoComposeRule()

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

    /** The flags that the field with [tag] gives the keyboard when he taps it. */
    private fun askedOfTheKeyboard(tag: String): Int {
        rule.onNodeWithTag(tag).performClick()
        rule.waitForIdle()
        // The window of the field: a dialog has one of its own.
        val window = (rule.onNodeWithTag(tag).fetchSemanticsNode().root as ViewRootForTest).view
        val info = EditorInfo()
        rule.runOnUiThread { checkNotNull(window.findFocus().onCreateInputConnection(info)) }
        return info.inputType
    }

    private fun assertSentenceCapitals(expected: Boolean, tag: String) = assertEquals(
        "sentence capitals in $tag",
        expected,
        askedOfTheKeyboard(tag) and InputType.TYPE_TEXT_FLAG_CAP_SENTENCES != 0,
    )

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
