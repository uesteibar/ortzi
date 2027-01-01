package com.uesteibar.ortzi

import android.os.Looper
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import java.util.Collections
import java.util.concurrent.atomic.AtomicInteger

/** The first moments after a loss, and how the core hears that he is back. */
@RunWith(AndroidJUnit4::class)
class OrtziReturningTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun onMain(block: () -> Unit) =
        InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

    private fun say(state: ConnectionState, message: String? = null) {
        rule.runOnIdle {
            val roster = checkNotNull(appState().roster)
            appState().deliverRosterAsCoreForTest(
                roster.copy(connection = Connection(state = state, message = message)),
            )
        }
    }

    private fun shows(tag: String) =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    private fun waitFor(tag: String, shown: Boolean = true) =
        rule.waitUntil(5_000) { shows(tag) == shown }

    private fun placeOfText(text: String): Rect =
        rule.onNode(hasText(text), useUnmergedTree = true).fetchSemanticsNode().boundsInRoot

    private fun placeOf(tag: String): Rect =
        rule.onNodeWithTag(tag, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot

    private fun openChat(id: String) {
        rule.runOnIdle { appState().openConversation(id) }
        waitFor("chat_screen")
    }

    @Test
    fun homeShowsASmallSignAndTheStripOnlyWhenOffline_andEveryOtherFullScreenShowsTheSign() {
        waitFor("home_list")
        val before = listOf(placeOfText("Ortzi"), placeOf("home_search"), placeOf("home_list"))

        say(ConnectionState.RETURNING)
        waitFor("return_sign")
        val sign = placeOf("return_sign")
        assertTrue("$sign stands right of ${before[0]}", sign.left > before[0].right)
        assertEquals(before, listOf(placeOfText("Ortzi"), placeOf("home_search"), placeOf("home_list")))
        assertTrue(!shows("connection_bar"))

        say(ConnectionState.OFFLINE, "The gateway cannot be reached")
        waitFor("connection_bar")
        waitFor("return_sign", shown = false)

        say(ConnectionState.ONLINE)
        waitFor("connection_bar", shown = false)

        // Each screen is checked once the one before it has left, so that the sign is its own.
        say(ConnectionState.RETURNING)
        rule.runOnIdle { appState().openAllSessions(BOT) }
        waitFor("all_sessions")
        waitFor("home_list", shown = false)
        waitFor("return_sign")
        rule.runOnIdle { appState().closeAllSessions() }
        waitFor("home_list")
        waitFor("all_sessions", shown = false)
        rule.onNodeWithTag("home_search").performClick()
        waitFor("search_screen")
        waitFor("home_list", shown = false)
        waitFor("return_sign")
        rule.runOnIdle {
            appState().closeSearch()
            appState().openDefaultDraft()
        }
        waitFor("draft_screen")
        waitFor("search_screen", shown = false)
        waitFor("return_sign")
    }

    @Test
    fun aChatSaysItsWordAndNothingInTheHeaderMoves() {
        val long = "Filters of the Meridian list that stay when he comes back to it from a detail"
        openChat(SESSION)
        rule.runOnIdle {
            val shown = checkNotNull(appState().conversation)
            appState().deliverOpenedAsCoreForTest(shown.copy(title = long))
        }
        rule.waitForIdle()
        val before = listOf(placeOfText(long), placeOf("chat_up"), placeOf("chat_plus"), placeOf("transcript_list"))

        say(ConnectionState.RETURNING)
        waitFor("return_sign")
        rule.onNode(hasText("Connecting…"), useUnmergedTree = true).assertIsDisplayed()
        val sign = placeOf("return_sign")
        assertTrue("$sign is clear of the title ${before[0]}", !sign.overlaps(before[0]))
        assertTrue("$sign is clear of the buttons", !sign.overlaps(before[2]))
        assertEquals(
            before,
            listOf(placeOfText(long), placeOf("chat_up"), placeOf("chat_plus"), placeOf("transcript_list")),
        )
        assertTrue(!shows("connection_bar"))
    }

    /** The threads that woke the core, in order. */
    private fun recordWakes(): List<Looper?> {
        val wakes = Collections.synchronizedList(mutableListOf<Looper?>())
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun wake() {
                        wakes.add(Looper.myLooper())
                        delegate.wake()
                    }
                }
            }
        }
        return wakes
    }

    @Test
    fun leavingTheAppPausesTheCoreAndComingBackResumesItWithAndWithoutAnOpenChat() {
        waitFor("home_list")
        val calls = Collections.synchronizedList(mutableListOf<Pair<String, Looper?>>())
        fun said(call: String) {
            calls.add(call to Looper.myLooper())
        }
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun pause() {
                        said("pause")
                        delegate.pause()
                    }

                    override fun resume() {
                        said("resume")
                        delegate.resume()
                    }

                    override fun openConversation(conversationId: String) {
                        said("open")
                        delegate.openConversation(conversationId)
                    }

                    override fun closeConversation(conversationId: String) {
                        said("close")
                        delegate.closeConversation(conversationId)
                    }
                }
            }
        }
        val expected = mapOf(
            null to listOf("pause", "resume"),
            // The chat is closed before the pause, and opened after the resume.
            SESSION to listOf("close", "pause", "resume", "open"),
        )
        for ((open, order) in expected) {
            if (open != null) {
                openChat(open)
                rule.waitUntil(5_000) { calls.any { it.first == "open" } }
            }
            calls.clear()
            rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
            rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
            rule.waitUntil(5_000) { calls.size >= order.size }
            assertEquals(order, calls.map { it.first })
            assertTrue(
                "the core must not be called on the main thread",
                calls.none { it.second == Looper.getMainLooper() },
            )
        }
    }

    @Test
    fun aNewNetworkWakesTheCoreOnlyWhileTheAppIsInFront() {
        waitFor("home_list")
        rule.waitForIdle()
        val wakes = recordWakes()
        changeNetwork(on = false)
        try {
            val offline = wakes.size
            changeNetwork(on = true)
            rule.waitUntil(20_000) { wakes.size > offline }

            rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
            changeNetwork(on = false)
            val away = wakes.size
            changeNetwork(on = true)
            assertEquals(away, wakes.size)
        } finally {
            changeNetwork(on = true)
        }
    }

    /** Takes the network from the device or gives it back, and waits until the system says so. */
    private fun changeNetwork(on: Boolean) {
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        for (radio in listOf("wifi", "data")) {
            val order = "svc $radio ${if (on) "enable" else "disable"}"
            automation.executeShellCommand(order).close()
        }
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val system = context.getSystemService(android.net.ConnectivityManager::class.java)
        val until = System.nanoTime() + 20_000_000_000L
        while ((system.activeNetwork != null) != on) {
            assertTrue("the network did not turn ${if (on) "on" else "off"}", System.nanoTime() < until)
            Thread.sleep(100)
        }
        // The callbacks of the change have been delivered.
        Thread.sleep(500)
    }

    @Test
    fun olderRowsThatALossTookWithItAreAskedForAgain() {
        val asked = AtomicInteger()
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    // Lost with the connection: no answer comes.
                    override fun loadOlder(conversationId: String) {
                        asked.incrementAndGet()
                    }
                }
            }
        }
        openChat(LONG_SESSION)
        rule.waitUntil(5_000) { appState().conversation?.id == LONG_SESSION }
        rule.waitForIdle()
        var swipes = 0
        while (asked.get() == 0 && swipes < 30) {
            rule.onNodeWithTag("transcript_list").performTouchInput {
                swipeDown(startY = height * 0.20f, endY = height * 0.85f, durationMillis = 150L)
            }
            rule.waitForIdle()
            swipes++
        }
        rule.waitUntil(5_000) { asked.get() == 1 }

        say(ConnectionState.RETURNING)
        rule.waitUntil(5_000) { asked.get() == 2 }

        // Offline nothing is asked for. It is when the gateway is back.
        say(ConnectionState.OFFLINE, "The gateway cannot be reached")
        rule.waitForIdle()
        assertEquals(2, asked.get())
        say(ConnectionState.ONLINE)
        rule.waitUntil(5_000) { asked.get() == 3 }
    }

    private companion object {
        const val BOT = "orbit"

        /** Sessions of the fixture. */
        const val SESSION = "s_mer378"
        const val LONG_SESSION = "s_long"
    }
}
