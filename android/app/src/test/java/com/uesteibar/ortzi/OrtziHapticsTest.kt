package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import android.view.HapticFeedbackConstants
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.test.TouchInjectionScope
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.atomic.AtomicInteger

/**
 * The two ticks, as the system's vibrator service records them: what the phone was really asked
 * to do, against the fixture backend.
 */
@RunWith(AndroidJUnit4::class)
class OrtziHapticsTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val state get() = (rule.activity.application as OrtziApp).ortziState

    private fun tickRecords(): Set<String> {
        val pfd = instrumentation.uiAutomation.executeShellCommand("dumpsys vibrator_manager")
        val dump = ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes().decodeToString() }
        val ours = "${instrumentation.targetContext.packageName} "
        val tick = "performHapticFeedback(constant=${HapticFeedbackConstants.CLOCK_TICK})"
        return dump.lineSequence().filter { ours in it && tick in it }.toSet()
    }

    /** The ticks that [act] makes. The service writes a tick down a moment after it is asked for. */
    private fun ticksOf(act: () -> Unit): Int {
        val before = tickRecords()
        act()
        rule.waitForIdle()
        Thread.sleep(SETTLE_MS)
        return (tickRecords() - before).size
    }

    private fun openSessions() {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_orbit"))
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.awaitShown("session_s_mer366")
        rule.waitForIdle()
    }

    /**
     * A finger on the screen itself: what is in a row moves with a swipe, and would take the
     * finger with it.
     */
    private fun finger(gesture: TouchInjectionScope.() -> Unit) {
        rule.onRoot().performTouchInput(gesture)
    }

    private fun rowOf(tag: String): Rect = rule.onNodeWithTag(tag).fetchSemanticsNode().boundsInRoot

    /** Where a finger is that has gone [fraction] of the row's width to the left. */
    private fun Rect.gone(fraction: Float, more: Float = 0f) =
        Offset(left + width * (START - fraction) - more, center.y)

    @Test
    fun aSwipeTicksOnceAsItPassesThePointWhereAReleaseArchives() {
        openSessions()
        val row = rowOf("session_s_mer366")

        val first = ticksOf {
            finger {
                down(row.gone(0f))
                moveTo(row.gone(0.2f))
                moveTo(row.gone(SwipeMath.ARM_FRACTION + 0.05f))
                // A finger that trembles on the point.
                val near = 4.dp.toPx()
                repeat(4) {
                    moveTo(row.gone(SwipeMath.ARM_FRACTION, more = -near))
                    moveTo(row.gone(SwipeMath.ARM_FRACTION, more = near))
                }
            }
        }
        assertEquals("the pass of the point", 1, first)

        val back = ticksOf { finger { moveTo(row.gone(0.1f)) } }
        assertEquals("the way back", 0, back)

        val again = ticksOf { finger { moveTo(row.gone(SwipeMath.ARM_FRACTION + 0.05f)) } }
        assertEquals("a new pass", 1, again)

        // Home again, so that the release does nothing.
        finger {
            moveTo(row.gone(0f))
            up()
        }
    }

    @Test
    fun aRowThatAReleaseWouldNotArchiveDoesNotTick() {
        openSessions()

        // A working session is refused.
        val refused = rowOf("session_s_mer378")
        val working = ticksOf {
            finger {
                down(refused.gone(0f))
                moveTo(refused.gone(0.2f))
                moveTo(refused.gone(0.7f))
                up()
            }
        }
        assertEquals("a working session", 0, working)

        // A swipe to the right marks as unread.
        val row = rowOf("session_s_mer366")
        val right = ticksOf {
            finger {
                down(row.gone(0.8f))
                moveTo(row.gone(0.6f))
                moveTo(row.gone(0.1f))
                moveTo(row.gone(0.8f))
                up()
            }
        }
        assertEquals("a swipe to the right", 0, right)
    }

    @Test
    fun aRecordingThatStartsTicksOnce() {
        openChatWithRecorder { SilentSession }

        val ticks = ticksOf {
            rule.onNodeWithTag("composer_mic").performClick()
            rule.waitUntil(5_000) { state.voiceRecording != null }
        }

        assertEquals(1, ticks)
        rule.runOnUiThread { state.discardVoiceRecording() }
    }

    @Test
    fun aPressThatStartsNoRecordingDoesNotTick() {
        val tried = AtomicInteger()
        openChatWithRecorder {
            tried.incrementAndGet()
            error("The microphone is in use")
        }

        val ticks = ticksOf {
            rule.onNodeWithTag("composer_mic").performClick()
            rule.waitUntil(5_000) { tried.get() == 1 }
        }

        assertEquals(0, ticks)
    }

    private fun openChatWithRecorder(start: () -> VoiceRecorderSession) {
        rule.awaitShown("home_list")
        rule.runOnUiThread {
            state.setVoiceRecorderForTest(factory = start, permissionGranted = true)
            state.openConversation("s_mer366")
        }
        rule.awaitShown("composer_mic")
        rule.awaitStill()
    }

    private object SilentSession : VoiceRecorderSession {
        override fun pollAmplitude(): Float = 0f

        override fun stop() = RecordedVoiceFile(VoiceNoteDefaults.MIME_TYPE, File("unused"))

        override fun cancel() = Unit
    }

    private companion object {
        const val START = 0.9f
        const val SETTLE_MS = 700L
    }
}
