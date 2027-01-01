package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextInputSelection
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.unit.DpRect
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.junit.runners.model.Statement
import kotlin.math.roundToInt

/** The composer on the widths of common phones, against the fixture backend. */
@RunWith(AndroidJUnit4::class)
class OrtziNarrowComposerTest {

    private annotation class Phone(val width: Int, val fontScale: Float = 1f)

    /** The screen takes the test's size before the activity starts, and is given back after. */
    @get:Rule(order = 0)
    val screen = TestRule { base, description ->
        object : Statement() {
            override fun evaluate() {
                val density = InstrumentationRegistry.getInstrumentation()
                    .targetContext.resources.displayMetrics.density
                val phone = description.getAnnotation(Phone::class.java)
                shell("wm size ${(phone.width * density).roundToInt()}x${(800 * density).roundToInt()}")
                shell("settings put system font_scale ${phone.fontScale}")
                try {
                    base.evaluate()
                } finally {
                    shell("wm size reset")
                    shell("settings put system font_scale 1.0")
                }
            }
        }
    }

    @get:Rule(order = 1)
    val rule = createDemoComposeRule()

    private fun shell(command: String) {
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun openById(conversationId: String) {
        rule.awaitShown("home_list")
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).ortziState.openConversation(conversationId)
        }
        rule.awaitShown("chat_screen")
        rule.awaitShown("composer_box")
    }

    private fun isCut(label: String): Boolean {
        val layouts = mutableListOf<TextLayoutResult>()
        rule.onNodeWithText(label, useUnmergedTree = true)
            .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
        return layouts.single().isLineEllipsized(0)
    }

    private fun bounds(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot()

    /** Left to right in one row: every one shares a height with the others and none overlaps. */
    private fun assertOneRow(vararg tags: String) {
        val all = tags.map { bounds(it) }
        val row = all.first()
        all.forEachIndexed { index, one ->
            assertTrue("${tags[index]} is not in the row", one.top < row.bottom && row.top < one.bottom)
        }
        all.zipWithNext().forEachIndexed { index, (left, right) ->
            assertTrue("${tags[index]} overlaps ${tags[index + 1]}", left.right.value <= right.left.value + 0.5f)
        }
        assertInside(all)
    }

    private fun assertInside(all: List<DpRect>) {
        val box = bounds("composer_box")
        all.forEach { assertTrue("a part leaves the composer", it.left >= box.left && it.right <= box.right) }
    }

    private fun assertRestIsOneRow() {
        openById("s_mer378")

        assertFalse("the name stands at rest", rule.shows("composer_name"))
        assertOneRow("composer_attach", "composer_input", "composer_mic", "composer_action")
    }

    private fun assertTypingKeepsOneRowOfButtons(modelFits: Boolean) {
        openById("s_mer378")
        rule.onNodeWithTag("composer_input").performTextInput("and the docs")
        rule.awaitShown("queue_button")
        rule.awaitStill()

        assertOneRow("composer_attach", "composer_name", "queue_button", "composer_action")
        assertTrue("the text is not above the buttons", bounds("composer_input").bottom <= bounds("composer_name").top)
        assertFalse("the effort is cut", isCut("High"))
        if (modelFits) assertFalse("the model is cut", isCut("Opus 5.6"))
    }

    @Test
    @Phone(320)
    fun aComposerAtRestIsOneRowAt320() = assertRestIsOneRow()

    @Test
    @Phone(360)
    fun aComposerAtRestIsOneRowAt360() = assertRestIsOneRow()

    @Test
    @Phone(411)
    fun aComposerAtRestIsOneRowAt411() = assertRestIsOneRow()

    @Test
    @Phone(320)
    fun aMessageTypedIntoARunningTurnHasOneRowOfButtonsAt320() =
        assertTypingKeepsOneRowOfButtons(modelFits = false)

    @Test
    @Phone(360)
    fun aMessageTypedIntoARunningTurnHasOneRowOfButtonsAt360() =
        assertTypingKeepsOneRowOfButtons(modelFits = true)

    @Test
    @Phone(411)
    fun aMessageTypedIntoARunningTurnHasOneRowOfButtonsAt411() =
        assertTypingKeepsOneRowOfButtons(modelFits = true)

    @Test
    @Phone(360)
    fun theFieldKeepsTheFocusTheTextAndTheCaretWhileTheComposerChangesShape() {
        openById("s_mer378")
        val atRest = bounds("composer_input")

        rule.onNodeWithTag("composer_input").performClick()
        rule.awaitShown("composer_name")
        rule.onNodeWithTag("composer_input").assertIsFocused()
        assertTrue("the field did not take the whole row", bounds("composer_input").left < atRest.left)

        rule.onNodeWithTag("composer_input").performTextInput("and docs")
        rule.onNodeWithTag("composer_input").performTextInputSelection(TextRange(4))
        rule.onNodeWithTag("composer_input").performTextInput("the ")
        // A keyboard still on its way up would take the Back that is meant for the sheet.
        rule.awaitStill()
        Espresso.closeSoftKeyboard()
        rule.awaitStill()

        rule.openControls()
        rule.closeControls()

        val field = rule.onNodeWithTag("composer_input").fetchSemanticsNode().config
        assertEquals("and the docs", field[SemanticsProperties.EditableText].text)
        assertEquals(TextRange(8), field[SemanticsProperties.TextSelectionRange])
    }

    @Test
    @Phone(320)
    fun offStandsAsItsShieldAtRestAndBeforeTheNameWhenOpen() {
        openById("s_q4")

        assertOneRow("composer_attach", "composer_input", "composer_off", "composer_mic")

        rule.openComposer()
        rule.awaitNotShown("composer_off")
        assertTrue(rule.shows("composer_name_off"))
    }

    @Test
    @Phone(320, fontScale = 1.3f)
    fun theSheetHoldsOnANarrowPhoneWithLargerText() {
        openById("s_mer378")
        rule.openControls()

        rule.onNodeWithTag("controls_approval_off").performScrollTo().assertIsDisplayed()
        rule.onNodeWithTag("controls_approval_detail").performScrollTo().assertIsDisplayed()
        val sheet = bounds("controls_sheet")
        val off = bounds("controls_approval_off")
        assertTrue("a part leaves the sheet", off.right <= sheet.right)
    }
}
