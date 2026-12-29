package com.uesteibar.ortzi

import android.Manifest
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.atomic.AtomicInteger

@RunWith(AndroidJUnit4::class)
class OrtziVoiceTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private class FakeTestRecorderFactory(
        private val dir: File,
    ) : VoiceRecorderFactory {
        val starts = AtomicInteger(0)
        val stops = AtomicInteger(0)
        val cancels = AtomicInteger(0)
        @Volatile
        var lastFile: File? = null

        override fun start(): VoiceRecorderSession {
            starts.incrementAndGet()
            dir.mkdirs()
            val file = File(dir, "fake_${System.nanoTime()}.m4a")
            file.writeBytes("fake-mp4-audio-payload".toByteArray())
            lastFile = file
            val samples = floatArrayOf(0.18f, 0.45f, 0.72f, 0.90f, 0.55f, 0.30f)
            var idx = 0
            return object : VoiceRecorderSession {
                override fun pollAmplitude(): Float = samples[(idx++) % samples.size]

                override fun stop(): RecordedVoiceFile {
                    stops.incrementAndGet()
                    return RecordedVoiceFile(mimeType = VoiceNoteDefaults.MIME_TYPE, file = file)
                }

                override fun cancel() {
                    cancels.incrementAndGet()
                    file.delete()
                }
            }
        }
    }

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun voiceDir(): File =
        AndroidVoiceRecorderFactory.voiceNotesDir(InstrumentationRegistry.getInstrumentation().targetContext)

    private fun openBotChat(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_$botId"))
        rule.onNodeWithTag("bot_hit_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun fakeRecorder_recordTimerRunsAndDiscardKeepsTypedText() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
        }

        openBotChat("civic")

        rule.onNodeWithTag("composer_mic").assertIsDisplayed().performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isNotEmpty()
        }
        // Keep a draft stored in state to verify discard preserves it without wiping drafts
        val typedText = "Keep this typed draft"
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().updateDraft("c_civic", typedText)
        }

        rule.onNodeWithTag("voice_waveform").assertIsDisplayed()
        rule.onNodeWithTag("voice_discard").assertIsDisplayed()
        rule.onNodeWithTag("voice_send").assertIsDisplayed()
        rule.onNodeWithText("Recording").assertIsDisplayed()

        // Verify all clickable targets in recording state are >= 48dp
        val density = rule.activity.resources.displayMetrics.density
        val nodes = rule.onAllNodes(hasClickAction(), useUnmergedTree = false).fetchSemanticsNodes()
        val violations = nodes.mapNotNull { node ->
            val w = node.layoutInfo.width / density
            val h = node.layoutInfo.height / density
            if (w < 47.9f || h < 47.9f) {
                "${node.config.getOrElseNullable(SemanticsProperties.TestTag) { null }}: ${w}x${h}dp"
            } else {
                null
            }
        }
        assertTrue("Clickable targets smaller than 48dp: $violations", violations.isEmpty())

        // Wait for the timer to advance past 0:00
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        }

        // Discard returns to composer with typed text intact and deletes the temp file
        rule.onNodeWithTag("voice_discard").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithTag("composer_input").assertIsDisplayed()
        rule.onNodeWithText(typedText).assertIsDisplayed()
        assertTrue("Expected cancel() to be called on discard", fakeFactory.cancels.get() >= 1)
        assertFalse("Expected temp audio file to be deleted", fakeFactory.lastFile?.exists() == true)
    }

    @Test
    fun fakeRecorder_sendShowsVoiceBubbleWithLengthAndTranscript() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
        }

        openBotChat("civic")

        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("voice_send").performClick()

        // Composer returns and voice bubble shows duration + fixture transcript
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_box").assertIsDisplayed()
        rule.onNodeWithText(FIXTURE_TRANSCRIPT).assertIsDisplayed()
        val hasDuration = rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
            rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        assertTrue("Expected voice bubble duration 0:01 or 0:02", hasDuration)
        assertFalse("Expected temp audio file deleted after send", fakeFactory.lastFile?.exists() == true)
    }

    @Test
    fun fakeRecorder_refusalKeepsRecordingShowsReasonAndAllowsRetryOrDiscard() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
            // Archive an idle session and open it: the fixture core refuses sends with "Restore it first"
            st.archiveConversation("s_mer366", "MER-366")
            st.dismissSnackbar()
            st.openConversation("s_mer366")
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        }

        // First send is refused: reason shows in snackbar and recording stays
        rule.onNodeWithTag("voice_send").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_snackbar").assertIsDisplayed()
        rule.onNodeWithTag("voice_recording_bar").assertIsDisplayed()
        rule.onNodeWithText("Recorded").assertIsDisplayed()
        val file = fakeFactory.lastFile
        assertNotNull(file)
        assertTrue("Expected temp file kept after refusal for retry", file!!.exists())

        // Retry send is still possible with the kept recording (no new recording started)
        rule.onNodeWithTag("voice_send").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Recorded")).fetchSemanticsNodes().isNotEmpty()
        }
        assertTrue("Expected single recording reused on retry", fakeFactory.starts.get() == 1)

        // Discard deletes the file and returns to composer
        rule.onNodeWithTag("voice_discard").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithTag("composer_box").assertIsDisplayed()
        assertFalse("Expected temp file deleted after discard", file.exists())
    }

    @Test
    fun fakeRecorder_draftCreatesSessionWithVoiceNote() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
        }

        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("project_plus_orbit:p_meridian")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()

        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("voice_send").performClick()

        // Creates the session and opens the chat with the voice bubble
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("draft_screen")).assertCountEquals(0)
        rule.onNodeWithText(FIXTURE_TRANSCRIPT).assertIsDisplayed()
        assertFalse("Expected temp file deleted after draft voice send", fakeFactory.lastFile?.exists() == true)
    }

    @Test
    fun fakeRecorder_autoStopsAtFiveMinutesAndWaitsForSendOrDiscard() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        var virtualClockMs = 1_000L
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setVoiceRecorderForTest(
                factory = fakeFactory,
                permissionGranted = true,
                clockMs = { virtualClockMs },
            )
        }

        openBotChat("civic")

        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isNotEmpty()
        }

        // Advance clock past 5 minutes -> stops by itself and waits for send or discard
        virtualClockMs += VoiceNoteDefaults.MAX_DURATION_MS + 1_000L
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("5:00")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Recorded")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("voice_discard").assertIsDisplayed()
        rule.onNodeWithTag("voice_send").assertIsDisplayed()
        assertTrue("Expected recorder stopped automatically", fakeFactory.stops.get() == 1)

        // Sending sends the 5:00 voice note cleanly
        rule.onNodeWithTag("voice_send").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("5:00").assertIsDisplayed()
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

    companion object {
        private const val FIXTURE_TRANSCRIPT =
            "This is a sample voice note from the fixture backend."
    }
}
