package com.uesteibar.ortzi

import android.os.Looper
import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.OrtziException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

@RunWith(AndroidJUnit4::class)
class OrtziAndroid18Test {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    @Test
    fun stopTask_refusalShowsReasonOnRow_stopRunsOffMainShowsStoppingAndRemovesTask() {
        val refuseFirst = AtomicBoolean(true)
        val ranOnMain = AtomicBoolean(false)
        val stopGate = CountDownLatch(1)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun stopTask(conversationId: String, taskId: String) {
                        if (Looper.myLooper() == Looper.getMainLooper()) {
                            ranOnMain.set(true)
                        }
                        if (refuseFirst.getAndSet(false)) {
                            throw OrtziException.Refused("The task could not be stopped")
                        }
                        delegate.stopTask(conversationId, taskId)
                    }
                }
            }
        }

        // Open Orbit › Meridian › MER-378 (task_test has canStop=false, task_review has canStop=true)
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_toggle")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_row_task_review")).fetchSemanticsNodes().isNotEmpty()
        }

        // canStop=false row has NO Stop control; canStop=true row has 48 dp Stop control with TalkBack label
        rule.onAllNodes(hasTestTag("task_stop_task_test")).assertCountEquals(0)
        rule.onNodeWithTag("task_stop_task_review")
            .assertIsDisplayed()
            .assertHeightIsAtLeast(48.dp)
        rule.onNodeWithContentDescription("Stop Check the migration against the old filters")
            .assertIsDisplayed()

        captureScreenshot("i3-android-18-tasks-stop.png")

        // First attempt is refused -> reason shows on the row and Stop control comes back
        rule.onNodeWithTag("task_stop_task_review").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_error_task_review")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("The task could not be stopped").assertIsDisplayed()
        rule.onNodeWithTag("task_stop_task_review").assertIsDisplayed()

        // Second attempt holds behind a gate -> shows "Stopping…" with Stop off, then leaves list on tasksChanged
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().stopTaskGateForTest = { stopGate.await(10, TimeUnit.SECONDS) }
        }
        rule.onNodeWithTag("task_stop_task_review").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_stopping_task_review")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Stopping…").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("task_stop_task_review")).assertCountEquals(0)

        stopGate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_row_task_review")).fetchSemanticsNodes().isEmpty()
        }
        assertFalse("stopTask must not run on the main thread", ranOnMain.get())
        assertTrue(appState().conversation?.tasks?.none { it.id == "task_review" } == true)
    }
}
