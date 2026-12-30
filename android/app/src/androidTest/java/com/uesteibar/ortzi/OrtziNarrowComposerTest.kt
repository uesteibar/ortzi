package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.junit.runners.model.Statement
import kotlin.math.roundToInt

/** The composer's chips on the widths of common phones, against the fixture backend. */
@RunWith(AndroidJUnit4::class)
class OrtziNarrowComposerTest {

    private annotation class ScreenWidth(val dp: Int)

    /** The screen takes the test's width before the activity starts, and is given back after. */
    @get:Rule(order = 0)
    val screen = TestRule { base, description ->
        object : Statement() {
            override fun evaluate() {
                val density = InstrumentationRegistry.getInstrumentation()
                    .targetContext.resources.displayMetrics.density
                val width = description.getAnnotation(ScreenWidth::class.java).dp
                shell("wm size ${(width * density).roundToInt()}x${(800 * density).roundToInt()}")
                try {
                    base.evaluate()
                } finally {
                    shell("wm size reset")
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

    private fun await(tag: String) = rule.waitUntil(5_000) {
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()
    }

    private fun openById(conversationId: String) {
        await("home_list")
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            (rule.activity.application as OrtziApp).ortziState.openConversation(conversationId)
        }
        await("chat_screen")
        await("approval_chip")
    }

    private fun isCut(label: String): Boolean {
        val layouts = mutableListOf<TextLayoutResult>()
        rule.onNodeWithText(label, useUnmergedTree = true)
            .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
        return layouts.single().isLineEllipsized(0)
    }

    private fun bounds(tag: String) = rule.onNodeWithTag(tag).getUnclippedBoundsInRoot()

    private fun assertChipsBesideThePaperclip() {
        assertTrue(bounds("approval_chip").top < bounds("composer_attach").bottom)
        assertTrue(bounds("composer_attach").top < bounds("approval_chip").bottom)
    }

    private fun typeIntoARunningTurn() {
        openById("s_mer378")
        rule.onNodeWithTag("composer_input").performTextInput("and the docs")
        await("queue_button")
    }

    private fun assertChipsReadable() {
        assertFalse("the model is cut", isCut("Opus 5.6"))
        assertFalse("the effort is cut", isCut("High"))
    }

    @Test
    @ScreenWidth(360)
    fun aMessageTypedIntoARunningTurnLeavesTheChipsReadable() {
        typeIntoARunningTurn()

        assertChipsReadable()
        assertTrue(bounds("approval_chip").bottom <= bounds("composer_action").top)
    }

    @Test
    @ScreenWidth(411)
    fun aWiderPhoneKeepsThemReadableToo() {
        typeIntoARunningTurn()

        assertChipsReadable()
    }

    /** The composer keeps its height when a turn starts and ends, so the transcript does not move. */
    @Test
    @ScreenWidth(411)
    fun aWatchedTurnKeepsOneLineOnAWiderPhone() {
        openById("s_mer378")

        assertChipsBesideThePaperclip()
        assertChipsReadable()
    }

    @Test
    @ScreenWidth(360)
    fun anIdleChatKeepsTheChipsBesideThePaperclip() {
        openById("c_orbit")

        assertChipsBesideThePaperclip()
    }
}
