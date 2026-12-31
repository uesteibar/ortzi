package com.uesteibar.ortzi

import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.uesteibar.ortzi.theme.OrtziColors
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Roster
import uniffi.ortzi_core.SessionCounts

private fun AndroidComposeTestRule<*, MainActivity>.state(): OrtziState =
    (activity.application as OrtziApp).ortziState

private fun AndroidComposeTestRule<*, MainActivity>.deliver(change: (Roster) -> Roster) {
    val now = checkNotNull(state().roster)
    val next = change(now).copy(revision = now.revision + 1uL)
    state().deliverRosterAsCoreForTest(next)
    InstrumentationRegistry.getInstrumentation().waitForIdleSync()
    assertEquals(next.revision, state().roster?.revision)
}

private fun Roster.withMark(botId: String, mark: Mark) = copy(
    bots = bots.map { bot ->
        if (bot.id != botId) bot else bot.copy(chat = bot.chat.copy(mark = mark, unread = mark == Mark.UNREAD))
    },
)

/** The colour of the capsule on the avatar of a bot, [fromRight] dp from its right edge and [down] dp over its middle. */
private fun AndroidComposeTestRule<*, MainActivity>.signColour(botId: String, fromRight: Float): Color {
    val density = activity.resources.displayMetrics.density
    val row = onNodeWithTag("bot_hit_$botId").captureToImage().asAndroidBitmap()
    // The avatar is 44 dp, 20 dp from the start and in the middle of a row of 70 dp. The sign is 3 dp
    // outside its right edge, 2.5 dp under its lower edge and 16 dp high. 5 dp over the middle of the
    // sign there is neither a dot nor the "!".
    val x = (20f + 44f + 3f - fromRight) * density
    val y = (35f + 22f + 2.5f - 8f - 5f) * density
    return Color(row.getPixel(x.toInt(), y.toInt()))
}

private const val IN_THE_CIRCLE = 5f
private const val LEFT_OF_THE_CIRCLE = 20f

@RunWith(AndroidJUnit4::class)
class OrtziSignsTest {

    @get:Rule
    val rule = createDemoComposeRule()

    @Test
    fun eachStateIsReadAloudOnItsRow() {
        rule.waitUntil(5_000) { rule.state().roster != null }
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        for ((mark, words) in listOf(
            Mark.WORKING to listOf("Working"),
            Mark.UNREAD to listOf("Unread"),
            Mark.NEEDS_YOU to listOf("Needs you"),
            Mark.NONE to emptyList(),
        )) {
            rule.deliver { roster ->
                roster.withMark("orbit", mark).let { marked ->
                    marked.copy(
                        bots = marked.bots.map { bot ->
                            bot.copy(
                                shortList = bot.shortList.map { group ->
                                    group.copy(sessions = group.sessions.map { it.copy(mark = mark) })
                                },
                            )
                        },
                    )
                }
            }
            rule.waitForIdle()
            rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_orbit"))
            assertEquals(words, rule.spokenOn("bot_hit_orbit"))
            rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("session_s_mer378"))
            assertEquals(words, rule.spokenOn("session_s_mer378"))
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("need_c_juno"))
        assertEquals(listOf("Needs you"), rule.spokenOn("need_c_juno"))
    }

    @Test
    fun aBotThatNeedsHim_saysWhatItAsks() {
        rule.waitUntil(5_000) { rule.state().roster != null }
        rule.deliver { roster ->
            roster.copy(
                needsYou = roster.needsYou.map { it.copy(asked = "Do I book the early slot?") },
                bots = roster.bots.map { it.copy(chat = it.chat.copy(preview = "An older line")) },
            )
        }
        rule.waitForIdle()
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_juno"))
        val texts = rule.onNodeWithTag("bot_hit_juno").fetchSemanticsNode()
            .config[androidx.compose.ui.semantics.SemanticsProperties.Text].map { it.text }
        assertTrue("$texts", "Do I book the early slot?" in texts)
        assertTrue("$texts", "An older line" !in texts)
    }

    /** In the chat the sign stands where the work is said, and not a second time on the avatar. */
    @Test
    fun inAChat_theStatusLineSaysWorkingAndTheAvatarHasNoSign() {
        rule.waitUntil(5_000) { rule.state().roster != null }
        rule.runOnUiThread { rule.state().openConversation("s_mer378") }
        rule.waitUntil(5_000) { rule.onAllNodes(hasTestTag("status_line")).fetchSemanticsNodes().isNotEmpty() }

        rule.onNode(hasContentDescription("Working") and hasAnyAncestor(hasTestTag("status_line")), useUnmergedTree = true)
            .assertIsDisplayed()
        rule.onNodeWithTag("chat_face", useUnmergedTree = true).assertIsDisplayed()
        rule.onAllNodes(hasContentDescription("Working") and hasAnyAncestor(hasTestTag("chat_face")), useUnmergedTree = true)
            .assertCountEquals(0)
    }

    @Test
    fun aSecondChangeDuringTheFirst_endsInTheRightForm() {
        rule.waitUntil(5_000) { rule.state().roster != null }
        rule.deliver { it.copy(needsYou = emptyList(), pinned = emptyList()).withMark("orbit", Mark.NONE) }
        rule.waitForIdle()

        rule.mainClock.autoAdvance = false
        rule.deliver { it.withMark("orbit", Mark.WORKING) }
        rule.mainClock.advanceTimeBy(120)
        rule.deliver { it.withMark("orbit", Mark.NEEDS_YOU) }
        rule.mainClock.advanceTimeBy(1_000)

        assertEquals(OrtziColors.Att.toArgb(), rule.signColour("orbit", IN_THE_CIRCLE).toArgb())
        assertTrue(
            "The capsule has closed to the circle",
            rule.signColour("orbit", LEFT_OF_THE_CIRCLE).toArgb() !in
                listOf(OrtziColors.Att.toArgb(), OrtziColors.Work.toArgb()),
        )
    }

    @Test
    fun atTheTopOfTheList_aBotThatMovesUpAndANewRequestAreInSight() {
        rule.waitUntil(5_000) { rule.state().roster != null }
        val asks = checkNotNull(rule.state().roster).needsYou
        rule.deliver { it.copy(needsYou = emptyList(), pinned = emptyList()) }
        rule.waitForIdle()

        rule.deliver { roster -> roster.copy(bots = listOf(roster.bots.last()) + roster.bots.dropLast(1)) }
        rule.waitForIdle()
        val first = checkNotNull(rule.state().roster).bots.first().id
        rule.onNodeWithTag("bot_row_$first").assertIsDisplayed()

        rule.deliver { it.copy(needsYou = asks) }
        rule.waitForIdle()
        for (ask in asks) rule.onNodeWithTag("need_${ask.conversationId}").assertIsDisplayed()
    }

    @Test
    fun whatHeCanTouchOnTheHome_isAtLeast48Dp() {
        rule.waitUntil(5_000) { rule.state().roster != null }
        rule.deliver { roster ->
            val counts = listOf(SessionCounts(1u, 0u, 0u, 1u), SessionCounts(0u, 0u, 12u, 12u), SessionCounts(0u, 1u, 0u, 1u))
            roster.copy(bots = roster.bots.mapIndexed { i, bot -> bot.copy(sessions = counts[i % counts.size]) })
        }
        rule.waitForIdle()
        val density = rule.activity.resources.displayMetrics.density
        val small = rule.onAllNodes(hasClickAction()).fetchSemanticsNodes()
            .filter { it.layoutInfo.width / density < 47.9f || it.layoutInfo.height / density < 47.9f }
        assertTrue("$small", small.isEmpty())
    }
}

/** The system's animations are off. */
@RunWith(AndroidJUnit4::class)
class OrtziSignsWithoutMotionTest {
    private object NoMotion : MotionDurationScale {
        override val scaleFactor = 0f
    }

    @get:Rule
    val rule = createDemoComposeRule(NoMotion)

    @Test
    fun theFinalFormIsThereAtOnce() {
        rule.waitUntil(5_000) { rule.state().roster != null }
        rule.deliver { it.copy(needsYou = emptyList(), pinned = emptyList()).withMark("orbit", Mark.WORKING) }
        rule.waitForIdle()
        assertEquals(OrtziColors.Work.toArgb(), rule.signColour("orbit", LEFT_OF_THE_CIRCLE).toArgb())

        rule.mainClock.autoAdvance = false
        rule.deliver { it.withMark("orbit", Mark.NEEDS_YOU) }
        repeat(2) { rule.mainClock.advanceTimeByFrame() }
        assertEquals(OrtziColors.Att.toArgb(), rule.signColour("orbit", IN_THE_CIRCLE).toArgb())
        assertTrue(rule.signColour("orbit", LEFT_OF_THE_CIRCLE).toArgb() != OrtziColors.Att.toArgb())
    }
}
