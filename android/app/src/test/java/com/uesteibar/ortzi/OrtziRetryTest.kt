package com.uesteibar.ortzi

import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Retry
import java.util.concurrent.atomic.AtomicInteger

private const val REASON = "The gateway cannot be reached"

/** "Retry" on the offline strip. What a press does is the core's, and is tested there. */
@RunWith(AndroidJUnit4::class)
class OrtziRetryTest : ReturningScreen() {
    private val offered = Connection(ConnectionState.OFFLINE, REASON, Retry.OFFERED)
    private val trying = Connection(ConnectionState.RETURNING, null, Retry.TRYING)

    private fun say(connection: Connection) {
        rule.runOnIdle {
            val roster = checkNotNull(appState().roster)
            appState().deliverRosterAsCoreForTest(roster.copy(connection = connection))
        }
    }

    private fun says(text: String) =
        rule.onAllNodes(hasText(text, substring = true), useUnmergedTree = true)
            .fetchSemanticsNodes().isNotEmpty()

    private fun countPresses(): AtomicInteger {
        val presses = AtomicInteger()
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun retryConnection() {
                        presses.incrementAndGet()
                    }
                }
            }
        }
        return presses
    }

    private fun stripIsOneRowAndItsLine() {
        rule.onNodeWithTag("connection_bar").assertHeightIsEqualTo(49.dp)
    }

    @Test
    fun theStripHasAFullTouchTargetAtItsEndThatTries() {
        waitFor("home_list")
        val presses = countPresses()
        say(offered)
        waitFor("connection_retry")
        stripIsOneRowAndItsLine()
        val button = rule.onNodeWithTag("connection_retry")
        button.assertHasClickAction().assertHeightIsEqualTo(48.dp).assertWidthIsAtLeast(48.dp)
        button.assertTextEquals("Retry")
        val strip = rule.onNodeWithTag("connection_bar").getBoundsInRoot()
        val end = strip.right - button.getBoundsInRoot().right
        assertTrue("$end from the end", end <= 8.5.dp)

        button.performClick()
        rule.waitUntil(5_000) { presses.get() == 1 }
    }

    @Test
    fun whileItTriesTheStripSaysConnectingInTheSameHeight_withoutReasonButtonOrSign() {
        waitFor("home_list")
        say(offered)
        waitFor("connection_retry")

        say(trying)
        waitFor("connection_retry", shown = false)
        assertTrue(says("Connecting…"))
        assertTrue(!says(REASON))
        assertTrue(!says("Offline"))
        assertTrue(!shows("return_sign"))
        stripIsOneRowAndItsLine()

        say(offered)
        waitFor("connection_retry")
        assertTrue(says(REASON))
    }

    @Test
    fun whereAPressCannotHelpThereIsNoButton_andTheStripKeepsItsHeight() {
        waitFor("home_list")
        say(Connection(ConnectionState.OFFLINE, "The gateway did not accept them", null))
        waitFor("connection_bar")
        assertTrue(!shows("connection_retry"))
        stripIsOneRowAndItsLine()
        say(Connection(ConnectionState.CONNECTING, null, null))
        rule.waitUntil(5_000) { says("Connecting…") }
        stripIsOneRowAndItsLine()
    }

    @Test
    fun aChatAndSeeAllHaveTheButtonToo() {
        openChat(SESSION)
        val presses = countPresses()
        say(offered)
        waitFor("connection_retry")
        rule.onNodeWithTag("connection_retry").performClick()
        rule.waitUntil(5_000) { presses.get() == 1 }

        rule.runOnIdle {
            appState().closeConversation()
            appState().openAllSessions(BOT)
        }
        waitFor("all_sessions")
        waitFor("chat_screen", shown = false)
        rule.onNodeWithTag("connection_retry").performClick()
        rule.waitUntil(5_000) { presses.get() == 2 }
        assertEquals(2, presses.get())
    }

    @Test
    fun aFirstStartWithNoBotsYetShowsThePress() {
        waitFor("home_list")
        rule.runOnIdle {
            val roster = checkNotNull(appState().roster)
            appState().deliverRosterAsCoreForTest(
                roster.copy(bots = emptyList(), needsYou = emptyList(), pinned = emptyList(), connection = offered),
            )
        }
        waitFor("connection_retry")
        say(trying)
        waitFor("home_empty_bots")
        rule.waitUntil(5_000) { says("Loading bots…") }
        assertTrue(says("Connecting…"))
    }
}
