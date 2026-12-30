package com.uesteibar.ortzi

import android.Manifest
import android.graphics.Bitmap
import android.os.Looper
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
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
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

    private fun captureIfRequested(name: String) {
        if (InstrumentationRegistry.getArguments().getString("capture_voice_shots") != "true") return
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val bitmap = instrumentation.uiAutomation.takeScreenshot() ?: return
        val outDir = File(instrumentation.targetContext.externalCacheDir ?: instrumentation.targetContext.cacheDir, "shots")
        outDir.mkdirs()
        File(outDir, "$name.png").outputStream().use { out ->
            bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)
        }
        bitmap.recycle()
    }

    private fun openBotChat(botId: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_$botId"))
        rule.onNodeWithTag("bot_hit_$botId").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
    }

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
    fun fakeRecorder_sendReturnsComposerAtOnceShowsPendingRowAllowsTextAndReplacesOnce() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        val gate = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
            st.voiceSendGateForTest = { gate.await(10, TimeUnit.SECONDS) }
        }

        openBotChat("civic")

        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        }

        rule.onNodeWithTag("voice_send").performClick()

        // Composer returns at once (empty, microphone back) and pending row shows "Transcribing…"
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Transcribing…")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_box").assertIsDisplayed()
        rule.onNodeWithTag("composer_mic").assertIsDisplayed()
        rule.onNodeWithText("Transcribing…").assertIsDisplayed()
        captureIfRequested("pending")

        // Leaving and coming back while pending still shows the pending row
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        openBotChat("civic")
        rule.onNodeWithText("Transcribing…").assertIsDisplayed()

        // Text can be typed and sent while the voice note is still pending
        val concurrentText = "Follow-up while transcribing"
        rule.onNodeWithTag("composer_input").performTextInput(concurrentText)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(concurrentText)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Transcribing…").assertIsDisplayed()

        // Release transcription -> real voice bubble replaces pending row ONCE with no double
        gate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Transcribing…")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).assertCountEquals(1)
        rule.onAllNodes(hasText("Transcribing…")).assertCountEquals(0)
        assertFalse("Expected temp audio file deleted after send", fakeFactory.lastFile?.exists() == true)
    }

    @Test
    fun fakeRecorder_refusalShowsReasonAndButtons_tryAgainSendsAgainAndDiscardRemoves() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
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

        // Refused on its way: the row shows the reason + Try again + Discard
        sendIntoArchivedSession()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Try again")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText("Discard")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("chat_archived").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("voice_recording_bar")).assertCountEquals(0)
        rule.onAllNodes(hasText("Transcribing…")).assertCountEquals(0)
        val firstFile = fakeFactory.lastFile
        assertNotNull(firstFile)
        assertTrue("Expected temp file kept after refusal for retry", firstFile!!.exists())

        // Leaving and coming back keeps the failed row visible
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().openConversation("s_mer366")
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Try again").assertIsDisplayed()
        rule.onNodeWithText("Discard").assertIsDisplayed()
        captureIfRequested("failed")

        // Tap Discard on the failed row -> row disappears and temp file is deleted
        rule.onNodeWithText("Discard").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isEmpty()
        }
        rule.onAllNodes(hasText("Try again")).assertCountEquals(0)
        assertFalse("Expected temp file deleted after Discard", firstFile.exists())

        // A second note, refused the same way; after Restore, Try again succeeds
        rule.onNodeWithTag("chat_restore").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_mic")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodes(hasText("0:02")).fetchSemanticsNodes().isNotEmpty()
        }
        sendIntoArchivedSession()
        val secondFile = fakeFactory.lastFile
        assertNotNull(secondFile)
        assertTrue("Expected second temp file kept on refusal", secondFile!!.exists())

        rule.onNodeWithTag("chat_restore").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_mic")).fetchSemanticsNodes().isNotEmpty()
        }
        val retryGate = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.voiceSendGateForTest = { retryGate.await(10, TimeUnit.SECONDS) }
        }
        rule.onNodeWithText("Try again").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Transcribing…")).fetchSemanticsNodes().isNotEmpty()
        }
        assertTrue("Expected Try again to reuse recorded audio without recording again", fakeFactory.starts.get() == 2)
        retryGate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Transcribing…")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).assertCountEquals(1)
        rule.onAllNodes(hasText("Restore it first")).assertCountEquals(0)
        assertFalse("Expected temp file deleted after retry succeeds", secondFile.exists())
    }

    @Test
    fun fakeRecorder_archivedWhileRecording_stopsTheMicrophoneAndKeepsTheNote() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
            st.openConversation("s_mer366")
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_mic")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("0:01")).fetchSemanticsNodes().isNotEmpty()
        }

        // As from another device
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.archiveConversation("s_mer366", "MER-366")
            st.dismissSnackbar()
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_archived")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.waitUntil(5_000) { fakeFactory.stops.get() == 1 }

        rule.onNodeWithTag("chat_restore").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("voice_send").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    /** Sends the recording and archives its session while the note is on its way. */
    private fun sendIntoArchivedSession() {
        val gate = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().voiceSendGateForTest = { gate.await(10, TimeUnit.SECONDS) }
        }
        rule.onNodeWithTag("voice_send").performClick()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.archiveConversation("s_mer366", "MER-366")
            st.dismissSnackbar()
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_archived")).fetchSemanticsNodes().isNotEmpty()
        }
        gate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Restore it first")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun fakeRecorder_draftShowsPendingRowAndBecomesConversation() {
        val fakeFactory = FakeTestRecorderFactory(voiceDir())
        val gate = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.setVoiceRecorderForTest(factory = fakeFactory, permissionGranted = true)
            st.voiceSendGateForTest = { gate.await(10, TimeUnit.SECONDS) }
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

        // Composer returns at once and pending row shows inside the draft
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty() &&
                rule.onAllNodes(hasText("Transcribing…")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_box").assertIsDisplayed()

        // Release transcription -> creates the session and opens the chat with the voice bubble once
        gate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasTestTag("draft_screen")).assertCountEquals(0)
        rule.onAllNodes(hasText("Transcribing…")).assertCountEquals(0)
        rule.onAllNodes(hasText(FIXTURE_TRANSCRIPT)).assertCountEquals(1)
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

    @Test
    fun liveWaveform_pollsChangingLevelsOffMainThreadAndUpdatesState() {
        val samples = floatArrayOf(0f, 0.20f, 0.85f, 0.35f, 0.95f)
        val pollCount = AtomicInteger(0)
        val polledOnMainThread = AtomicBoolean(false)
        val changingFactory = VoiceRecorderFactory {
            object : VoiceRecorderSession {
                override fun pollAmplitude(): Float {
                    if (Looper.myLooper() == Looper.getMainLooper()) {
                        polledOnMainThread.set(true)
                    }
                    val i = pollCount.getAndIncrement()
                    return samples[i % samples.size]
                }

                override fun stop(): RecordedVoiceFile = RecordedVoiceFile(rawBytes = byteArrayOf(1, 2, 3))
                override fun cancel() = Unit
            }
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().setVoiceRecorderForTest(factory = changingFactory, permissionGranted = true)
        }

        openBotChat("civic")
        rule.onNodeWithTag("composer_mic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_waveform")).fetchSemanticsNodes().isNotEmpty()
        }

        // Wait for several off-main-thread amplitude samples to reach the drawn waveform state
        rule.waitUntil(5_000) {
            val levels = appState().voiceRecording?.levels.orEmpty()
            pollCount.get() >= samples.size &&
                levels.any { it >= 0.80f } &&
                levels.distinct().size >= 3
        }

        val currentLevels = appState().voiceRecording?.levels.orEmpty()
        assertFalse("Recorder amplitude must be read off the main thread", polledOnMainThread.get())
        assertTrue("Expected silence bars preserved alongside live levels", currentLevels.any { it == 0f })
        assertTrue("Expected high speech peak in drawn levels: $currentLevels", currentLevels.any { it >= 0.80f })
        rule.onNodeWithTag("voice_waveform").assertIsDisplayed()

        rule.onNodeWithTag("voice_discard").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("voice_recording_bar")).fetchSemanticsNodes().isEmpty()
        }
    }

    companion object {
        private const val FIXTURE_TRANSCRIPT =
            "This is a sample voice note from the fixture backend."
    }
}
