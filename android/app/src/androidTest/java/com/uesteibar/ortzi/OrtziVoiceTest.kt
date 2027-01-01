package com.uesteibar.ortzi

import android.Manifest
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziVoiceTest : VoiceScreen() {
    @Test
    fun aMicrophoneThatCannotStart_theNoteIsRecordedByTheOldPath() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        instrumentation.uiAutomation.grantRuntimePermission(
            instrumentation.targetContext.packageName,
            Manifest.permission.RECORD_AUDIO,
        )
        // An AudioRecord that was released already: startRecording throws.
        val factory = AndroidVoiceRecorderFactory(instrumentation.targetContext) {
            openMicrophone().apply { release() }
        }

        val session = factory.start()
        Thread.sleep(1_500)
        session.pollAmplitude()
        val note = session.stop()

        assertEquals(RecorderKind.FALLBACK, session.stats()?.recorder)
        assertFalse(note.isEmpty())
        note.delete()
        assertEquals(0, voiceDir().listFiles().orEmpty().size)
    }

    @Test
    fun realRecorder_recordsOneSecondAndSendsToFixtureCore() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val packageName = instrumentation.targetContext.packageName
        instrumentation.uiAutomation.grantRuntimePermission(
            packageName,
            Manifest.permission.RECORD_AUDIO,
        )

        openBotChat("civic")

        rule.onNodeWithTag("composer_mic").assertIsDisplayed().performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isNotEmpty()
        }

        // Record at least one full second with the real platform MediaRecorder
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("voice_send").performClick()

        rule.waitUntil(8_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText(FIXTURE_TRANSCRIPT).assertIsDisplayed()
        val hasDuration = rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
            rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        assertTrue("Expected voice bubble duration 0:01 or 0:02", hasDuration)

        // Verify the recorded file was deleted after sending
        val remaining = voiceDir().listFiles().orEmpty()
        assertTrue("Expected voice_notes dir empty after send, found: ${remaining.map { it.name }}", remaining.isEmpty())
    }
}
