package com.uesteibar.ortzi

import android.os.Looper
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.Collections

/** The first moments after a loss, and how the core hears that he is back. */
@RunWith(AndroidJUnit4::class)
class OrtziReturningTest : ReturningScreen() {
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
}
