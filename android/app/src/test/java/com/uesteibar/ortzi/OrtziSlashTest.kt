package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

/** The list of skills at a "/", and the quiet line of a command, over the fixture. */
@RunWith(AndroidJUnit4::class)
class OrtziSlashTest : SlashScreen() {
    private fun rows() = rule.onAllNodes(
        androidx.compose.ui.test.SemanticsMatcher("a row of the list") {
            it.config.getOrNull(SemanticsProperties.TestTag)?.startsWith("slash_row_") == true
        },
    ).fetchSemanticsNodes()

    private fun assertOverTheField() {
        assertTrue("the list covers the field", bounds(LIST).bottom <= bounds("composer_box").top)
        rule.onNodeWithTag(INPUT).assertIsDisplayed()
        rule.onNodeWithTag(LIST).assertIsDisplayed()
    }

    @Test
    fun aSlashListsTheSkillsOverTheFieldAndTheKeyboard() {
        openById(IDLE)
        tapField()
        slash()

        // The keyboard stays under the list: OrtziSlashTest.inASmallWindowTheFieldStaysInSight, on the emulator.
        assertOverTheField()
        val first = rule.onNodeWithTag("slash_row_weekly-review").assertIsDisplayed()
        rule.onNodeWithText("Sum up the week and plan the next one", useUnmergedTree = true)
            .assertIsDisplayed()
        assertTrue("a row is under 48 dp", bounds("slash_row_weekly-review").height >= 48.dp)
        assertTrue("more than about four and a half rows are in sight", bounds(LIST).height <= 260.dp)

        // One node says the name and what it does, and can be pressed.
        val spoken = first.fetchSemanticsNode().config
        val said = spoken[SemanticsProperties.Text].map { it.text }
        assertEquals(listOf("/weekly-review", "Sum up the week and plan the next one"), said)
        assertNotNull(spoken.getOrNull(SemanticsActions.OnClick))

        // It scrolls to its last row. What came with Hermes and was never used is not in it.
        rule.onNodeWithTag("slash_rows").performScrollToNode(hasTestTag("slash_row_sketch-idea"))
        rule.onNodeWithTag("slash_row_sketch-idea").assertIsDisplayed()
        assertFalse(rule.shows("slash_row_unit-convert"))

        write("/convert")
        rule.awaitShown("slash_row_unit-convert")
    }

    @Test
    fun aTapCompletesAndTheKeyboardStays() {
        openById(IDLE)
        tapField()
        write("/meet")
        rule.awaitShown("slash_row_meeting-notes")
        rule.awaitStill()

        rule.onNodeWithTag("slash_row_meeting-notes").performClick()
        rule.waitForIdle()

        assertEquals("/meeting-notes ", written())
        assertFalse(rule.shows(LIST))
        rule.onNodeWithTag(INPUT).assertIsFocused()
        // That the keyboard is up with the list: OrtziSlashTest.inASmallWindowTheFieldStaysInSight, on the
        // emulator. No test proves that it is still up after the tap.
        // He goes on writing, after the space.
        rule.onNodeWithTag(INPUT).performTextInput("of today")
        assertEquals("/meeting-notes of today", written())
        assertEquals("nothing is sent", "/meeting-notes of today", state.draftFor(IDLE))
    }

    @Test
    fun aPathTheMiddleOfAMessageAndAnUnknownNameHaveNoList() {
        openById(IDLE)
        tapField()
        slash()

        for (text in listOf("/usr/bin", "see /meet", "/nope-nothing", "/meeting-notes ", "")) {
            write(text)
            assertFalse("a list at \"$text\"", rule.shows(LIST))
        }
    }

    @Test
    fun aDraftListsTheSkillsOfItsBot() {
        rule.awaitShown("home_list")
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.awaitShown("project_plus_orbit:p_meridian")
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.awaitShown("draft_screen")

        tapField()
        slash()
        assertOverTheField()
        rule.onNodeWithTag("slash_row_weekly-review").performClick()
        rule.waitForIdle()
        assertEquals("/weekly-review ", written())
    }

    @Test
    fun duringATurnASkillHasOnlyTheQueue() {
        openById(RUNNING)
        tapField()
        slash()
        assertOverTheField()

        // Other text can go into the turn or wait.
        write("/usr/bin is a folder")
        assertTrue(rule.shows("composer_action"))
        assertTrue(rule.shows("queue_button"))

        write("/proofread the notes")
        rule.awaitShown("queue_button")
        assertFalse("it cannot steer", rule.shows("composer_action"))
        rule.onNodeWithTag("queue_button").performClick()
        rule.waitUntil(5_000) {
            state.conversation!!.queue.messages.any { it.text == "/proofread the notes" }
        }
        assertEquals("", state.draftFor(RUNNING))
    }

    @Test
    fun aQueuedMessageThatHeEditsHasNoList() {
        openById(RUNNING)
        tapField()
        slash()
        write("")

        val queued = state.conversation!!.queue.messages.first()
        rule.onNodeWithTag("queue_edit_${queued.id}").performClick()
        rule.waitUntil(5_000) { state.editingQueuedId == queued.id }
        write("/")

        assertFalse(rule.shows(LIST))
    }

    @Test
    fun aCommandThatTheGatewayAnswersIsOneQuietLine() {
        openById(IDLE)
        tapField()
        write("/context")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) {
            state.conversation?.items.orEmpty().any { it.body is ItemBody.Ran }
        }
        val item = state.conversation!!.items.first { it.body is ItemBody.Ran }
        val body = item.body as ItemBody.Ran

        rule.awaitShown("ran_toggle_${item.id}")
        rule.onNodeWithTag("ran_toggle_${item.id}").assertIsDisplayed()
        rule.onNodeWithText("/context ${body.line}", useUnmergedTree = true).assertIsDisplayed()
        assertFalse(rule.shows("ran_body_${item.id}"))
        assertFalse("no bubble of his", state.conversation!!.items.any { (it.body as? ItemBody.User)?.text == "/context" })

        rule.onNodeWithTag("ran_toggle_${item.id}").performClick()
        rule.awaitShown("ran_body_${item.id}")
    }

    @Test
    fun aCompressIsAQuietLineThatOpensOnlyOnceItIsAnswered() {
        openById(IDLE)
        tapField()
        write("/compress")
        rule.onNodeWithContentDescription("Send").performClick()
        fun line() = state.conversation!!.items.firstOrNull { it.body is ItemBody.Ran }
        rule.waitUntil(5_000) { line() != null }
        val id = line()!!.id

        rule.awaitShown("ran_toggle_$id")
        rule.onNodeWithText("Compressing the chat", substring = true, useUnmergedTree = true)
            .assertIsDisplayed()
        rule.onNodeWithTag("ran_toggle_$id").performClick()
        rule.waitForIdle()
        assertFalse("an empty block opened", rule.shows("ran_body_$id"))
        val unanswered = bounds("ran_toggle_$id").height

        // What he types meanwhile waits, so Queue is the one way to send it.
        write("And then?")
        rule.onNodeWithText("Queue").assertIsDisplayed()
        rule.onNodeWithContentDescription("Send as a steer").assertDoesNotExist()
        write("")

        rule.waitUntil(15_000) { (line()?.body as ItemBody.Ran).markdown.isNotEmpty() }
        rule.waitForIdle()
        assertEquals("the line is the same item", id, line()!!.id)
        assertFalse(rule.shows("ran_body_$id"))
        assertEquals(unanswered, bounds("ran_toggle_$id").height)
        rule.onNodeWithTag("ran_toggle_$id").performClick()
        rule.awaitShown("ran_body_$id")
    }

    /** The name and the line of a row, with whether either is cut at its foot. */
    private fun assertNoRowIsCutInHeight() {
        assertTrue("no row", rows().isNotEmpty())
        for (text in listOf("/weekly-review", "Sum up the week and plan the next one")) {
            val layouts = mutableListOf<TextLayoutResult>()
            val node = rule.onNodeWithText(text, useUnmergedTree = true)
            node.performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
            // It may end in "…", but its one line is whole.
            val line = layouts.single().getLineBottom(0)
            assertTrue("$text is cut", node.fetchSemanticsNode().size.height >= line.roundToInt())
        }
    }

    @Test
    @Phone(height = 800, fontScale = 2f)
    fun aLargeFontCutsNothingInHeight() {
        openById(IDLE)
        tapField()
        slash()

        assertOverTheField()
        assertNoRowIsCutInHeight()
    }
}
