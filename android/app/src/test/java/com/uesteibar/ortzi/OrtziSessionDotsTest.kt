package com.uesteibar.ortzi

import android.graphics.Bitmap
import androidx.compose.runtime.Recomposer
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.uesteibar.ortzi.theme.OrtziColors
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.SessionCounts

private fun AndroidComposeTestRule<*, MainActivity>.countOrbit(counts: SessionCounts) {
    val state = (activity.application as OrtziApp).ortziState
    val now = checkNotNull(state.roster)
    state.deliverRosterAsCoreForTest(
        now.copy(
            revision = now.revision + 1uL,
            bots = now.bots.map { if (it.id == "orbit") it.copy(sessions = counts) else it },
        ),
    )
    InstrumentationRegistry.getInstrumentation().waitForIdleSync()
}

/**
 * A session of the closed bot Orbit starts to work while others are unread. The clock is held from
 * before that: the test clock cancels an animation without end that starts while it runs by itself.
 */
private fun AndroidComposeTestRule<*, MainActivity>.orbitStartsToWork() {
    waitUntil(5_000) { (activity.application as OrtziApp).ortziState.roster != null }
    countOrbit(SessionCounts(needsYou = 0u, working = 0u, unread = 3u, total = 5u))
    waitForIdle()
    onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_orbit"))
    mainClock.autoAdvance = false
    countOrbit(SessionCounts(needsYou = 0u, working = 1u, unread = 3u, total = 5u))
    mainClock.advanceTimeBy(1_000)
}

/** The home has only Orbit, with nothing else that moves: its mark is all that can ask for a frame. */
private fun AndroidComposeTestRule<*, MainActivity>.onlyOrbit(counts: SessionCounts) {
    val state = (activity.application as OrtziApp).ortziState
    val now = checkNotNull(state.roster)
    val orbit = now.bots.first { it.id == "orbit" }
    state.deliverRosterAsCoreForTest(
        now.copy(
            revision = now.revision + 1uL,
            needsYou = emptyList(),
            pinned = emptyList(),
            bots = listOf(
                orbit.copy(
                    chat = orbit.chat.copy(mark = Mark.NONE, unread = false),
                    sessions = counts,
                    shortList = emptyList(),
                ),
            ),
        ),
    )
    InstrumentationRegistry.getInstrumentation().waitForIdleSync()
}

private fun AndroidComposeTestRule<*, MainActivity>.onlyOrbitWorks() {
    waitUntil(5_000) { (activity.application as OrtziApp).ortziState.roster != null }
    onlyOrbit(QUIET)
    waitForIdle()
    mainClock.autoAdvance = false
    onlyOrbit(WORKING)
    mainClock.advanceTimeBy(1_000)
}

/** Whether anything on the screen waits for the next frame of the display. */
private fun AndroidComposeTestRule<*, MainActivity>.asksForFrames(): Boolean =
    runOnUiThread { Recomposer.runningRecomposers.value.any { it.hasPendingWork } }

private val QUIET = SessionCounts(needsYou = 0u, working = 0u, unread = 0u, total = 5u)
private val WORKING = SessionCounts(needsYou = 0u, working = 1u, unread = 0u, total = 5u)

private fun AndroidComposeTestRule<*, MainActivity>.mark(): Bitmap =
    onNodeWithTag("bot_toggle_orbit").captureToImage().asAndroidBitmap()

private fun Bitmap.count(argb: Int): Int =
    (0 until width).sumOf { x -> (0 until height).count { y -> getPixel(x, y) == argb } }

@RunWith(AndroidJUnit4::class)
class OrtziSessionDotsTest {

    @get:Rule
    val rule = createDemoComposeRule()

    @Test
    fun theDotsOfAWorkingBotBreathe() {
        rule.orbitStartsToWork()
        val first = rule.mark()
        rule.mainClock.advanceTimeBy(540)
        assertFalse("The dots stand still", first.sameAs(rule.mark()))
    }

    @Test
    fun theHomeAsksForNoFramesOnceTheWorkHasEnded() {
        rule.onlyOrbitWorks()
        assertTrue("The working dots ask for no frame", rule.asksForFrames())

        rule.onlyOrbit(QUIET)
        rule.mainClock.advanceTimeBy(1_000)

        assertFalse("Dots that cannot be seen still ask for frames", rule.asksForFrames())
    }

    @Test
    fun theDotsBreatheOnlyWhileTheBotIsClosed() {
        rule.onlyOrbitWorks()

        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.mainClock.advanceTimeBy(1_000)
        assertFalse("Dots that cannot be seen still ask for frames", rule.asksForFrames())

        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.mainClock.advanceTimeBy(1_000)
        assertTrue("The dots are back and ask for no frame", rule.asksForFrames())
    }
}

/** The system's animations are off. */
@RunWith(AndroidJUnit4::class)
class OrtziSessionDotsWithoutMotionTest {
    private object NoMotion : MotionDurationScale {
        override val scaleFactor = 0f
    }

    @get:Rule
    val rule = createDemoComposeRule(NoMotion)

    @Test
    fun theDotsAreBareAndStandStill() {
        rule.orbitStartsToWork()
        val first = rule.mark()
        rule.mainClock.advanceTimeBy(540)
        val later = rule.mark()

        assertTrue("The dots move", first.sameAs(later))
        assertTrue("There are no light dots", later.count(OrtziColors.Ink4.toArgb()) > 0)
        assertTrue("There is a grey pill", later.count(OrtziColors.Sunk2.toArgb()) == 0)
    }
}
