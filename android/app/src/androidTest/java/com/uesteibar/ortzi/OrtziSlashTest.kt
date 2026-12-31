package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.junit.runners.model.Statement
import uniffi.ortzi_core.ItemBody

/** An idle bot chat, and a session with a turn that runs and a message in its queue. */
private const val IDLE = "c_civic"
private const val RUNNING = "s_mer378"
private const val INPUT = "composer_input"
private const val LIST = "slash_list"

/** The list of skills at a "/", and the quiet line of a command, over the fixture. */
@RunWith(AndroidJUnit4::class)
class OrtziSlashTest {

    private annotation class Phone(val height: Int, val fontScale: Float = 1f)

    /** The screen takes the test's size before the activity starts, and is given back after. */
    @get:Rule(order = 0)
    val screen = TestRule { base, description ->
        val phone = description.getAnnotation(Phone::class.java) ?: return@TestRule base
        object : Statement() {
            override fun evaluate() {
                val density = InstrumentationRegistry.getInstrumentation()
                    .targetContext.resources.displayMetrics.density
                shell("wm size ${(360 * density).roundToInt()}x${(phone.height * density).roundToInt()}")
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

    private val state get() = (rule.activity.application as OrtziApp).ortziState

    private fun shell(command: String) {
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun keyboardIsOpen(): Boolean = rule.runOnUiThread {
        ViewCompat.getRootWindowInsets(rule.activity.window.decorView)!!
            .isVisible(WindowInsetsCompat.Type.ime())
    }

    /** The system's Back, which the keyboard sees before the app does. */
    private fun back() {
        shell("input keyevent KEYCODE_BACK")
        rule.waitForIdle()
    }

    private fun openById(conversationId: String) {
        rule.awaitShown("home_list")
        rule.runOnUiThread { state.openConversation(conversationId) }
        rule.awaitShown("chat_screen")
        rule.awaitShown(INPUT)
    }

    private fun tapField() {
        rule.onNodeWithTag(INPUT).performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
        rule.awaitStill()
    }

    private fun write(text: String) {
        rule.onNodeWithTag(INPUT).performTextReplacement(text)
        rule.waitForIdle()
    }

    private fun written(): String = rule.onNodeWithTag(INPUT).fetchSemanticsNode()
        .config.getOrNull(SemanticsProperties.EditableText)?.text.orEmpty()

    /** Opens the list, which also proves that the catalog of this chat is here. */
    private fun slash() {
        write("/")
        rule.awaitShown(LIST)
        rule.awaitStill()
    }

    private fun bounds(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot()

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

        assertTrue("the keyboard stays", keyboardIsOpen())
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
        assertTrue("the keyboard stays", keyboardIsOpen())
        // He goes on writing, after the space.
        rule.onNodeWithTag(INPUT).performTextInput("of today")
        assertEquals("/meeting-notes of today", written())
        assertEquals("nothing is sent", "/meeting-notes of today", state.draftFor(IDLE))
    }

    @Test
    fun backClosesTheListFirstAndThenTheKeyboard() {
        openById(IDLE)
        tapField()
        slash()

        back()
        rule.waitUntil(5_000) { !rule.shows(LIST) }
        Thread.sleep(500) // A keyboard that closes needs a moment.
        assertTrue("the keyboard is still open", keyboardIsOpen())
        assertEquals("/", written())

        // It stays closed until he starts a new "/".
        write("/meet")
        assertFalse(rule.shows(LIST))

        back()
        rule.waitUntil(5_000) { !keyboardIsOpen() }
        assertTrue(rule.shows("chat_screen"))

        write("")
        tapField()
        slash()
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

    @Test
    @Phone(height = 560, fontScale = 2f)
    fun inASmallWindowTheFieldStaysInSight() {
        openById(IDLE)
        tapField()
        write("/")
        rule.waitUntil(5_000) { rule.shows(LIST) }
        rule.awaitStill()
        assertTrue(keyboardIsOpen())

        val field = bounds(INPUT)
        assertTrue("the field has no height", field.height > 0.dp)
        rule.onNodeWithTag(INPUT).assertIsDisplayed()
        assertTrue("the list covers the field", bounds(LIST).bottom <= bounds("composer_box").top)
        assertTrue("the list leaves the window", bounds(LIST).top >= 0.dp)
    }
}
