package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.Base64

class VoiceRecordingTest {

    private class FakeSession(
        private val amplitudes: List<Float> = listOf(0.2f, 0.5f, 0.8f),
        private val payload: ByteArray = "fake-aac-mp4".toByteArray(),
        private val createTempFile: Boolean = false,
        private val stopError: Throwable? = null,
    ) : VoiceRecorderSession {
        var pollCount = 0
        var stopCount = 0
        var cancelCount = 0
        var lastFile: File? = null

        override fun pollAmplitude(): Float {
            val v = amplitudes[pollCount % amplitudes.size]
            pollCount++
            return v
        }

        override fun stop(): RecordedVoiceFile {
            stopCount++
            stopError?.let { throw it }
            return if (createTempFile) {
                val f = File.createTempFile("ortzi_voice_unit_", ".m4a")
                f.writeBytes(payload)
                lastFile = f
                RecordedVoiceFile(mimeType = VoiceNoteDefaults.MIME_TYPE, file = f)
            } else {
                RecordedVoiceFile(mimeType = VoiceNoteDefaults.MIME_TYPE, rawBytes = payload)
            }
        }

        override fun cancel() {
            cancelCount++
            lastFile?.delete()
        }
    }

    @Test
    fun normalizeAmplitudeMapsSilenceSpeechAndPeak() {
        assertEquals(0f, VoiceRecordingMath.normalizeAmplitude(0), 0.0001f)
        assertEquals(0f, VoiceRecordingMath.normalizeAmplitude(-10), 0.0001f)
        assertEquals(1f, VoiceRecordingMath.normalizeAmplitude(32767), 0.0001f)
        assertEquals(1f, VoiceRecordingMath.normalizeAmplitude(50000), 0.0001f)

        val quiet = VoiceRecordingMath.normalizeAmplitude(600)
        val medium = VoiceRecordingMath.normalizeAmplitude(4000)
        val loud = VoiceRecordingMath.normalizeAmplitude(18000)
        assertTrue("Expected 0 < quiet ($quiet) < medium ($medium) < loud ($loud) < 1",
            quiet > 0f && quiet < medium && medium < loud && loud < 1f)
    }

    @Test
    fun formatDurationFormatsMinutesAndPaddedSeconds() {
        assertEquals("0:00", VoiceRecordingMath.formatDuration(0))
        assertEquals("0:00", VoiceRecordingMath.formatDuration(-5))
        assertEquals("0:07", VoiceRecordingMath.formatDuration(7))
        assertEquals("1:05", VoiceRecordingMath.formatDuration(65))
        assertEquals("5:00", VoiceRecordingMath.formatDuration(300))
    }

    @Test
    fun startAndTickAdvanceTimerAndScrollWaveform() {
        var nowMs = 1_000L
        val session = FakeSession(amplitudes = listOf(0.25f, 0.75f))
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { nowMs },
            barCount = 4,
        )

        val started = controller.start(VoiceTarget.Conversation("c_civic"))
        assertEquals(VoiceStartResult.Started, started)
        assertEquals(VoiceRecordingPhase.RECORDING, controller.state?.phase)
        assertEquals(0, controller.state?.elapsedSeconds)
        assertEquals(listOf(0f, 0f, 0f, 0f), controller.state?.levels)

        nowMs += 1_200L
        assertTrue(controller.tick())
        assertEquals(1, controller.state?.elapsedSeconds)
        assertEquals(listOf(0f, 0f, 0f, 0.25f), controller.state?.levels)

        nowMs += 1_000L
        assertTrue(controller.tick())
        assertEquals(2, controller.state?.elapsedSeconds)
        assertEquals(listOf(0f, 0f, 0.25f, 0.75f), controller.state?.levels)
    }

    @Test
    fun discardCancelsRecordingAndDeletesTempFile() {
        var nowMs = 0L
        val session = FakeSession(createTempFile = true)
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { nowMs },
            barCount = 4,
        )

        controller.start(VoiceTarget.Conversation("c_civic"))
        controller.discard()
        assertNull(controller.state)
        assertEquals(1, session.cancelCount)

        // Also verify discard after auto-stop deletes the materialized temp file
        val session2 = FakeSession(createTempFile = true)
        val controller2 = VoiceRecordingController(
            recorderFactory = { session2 },
            clockMs = { nowMs },
            barCount = 4,
        )
        controller2.start(VoiceTarget.Conversation("c_civic"))
        nowMs = VoiceNoteDefaults.MAX_DURATION_MS
        assertFalse(controller2.tick())
        val file = session2.lastFile
        assertNotNull(file)
        assertTrue(file!!.exists())

        controller2.discard()
        assertNull(controller2.state)
        assertFalse(controller2.hasRecordedFile())
        assertFalse(file.exists())
    }

    @Test
    fun autoStopsAtFiveMinutesAndWaitsForSendOrDiscard() {
        var nowMs = 10_000L
        val session = FakeSession(amplitudes = listOf(0.5f), payload = "five-min-audio".toByteArray())
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { nowMs },
            barCount = 4,
        )

        controller.start(VoiceTarget.Conversation("c_civic"))
        nowMs += 299_000L
        assertTrue(controller.tick())
        assertEquals(VoiceRecordingPhase.RECORDING, controller.state?.phase)
        assertEquals(299, controller.state?.elapsedSeconds)

        nowMs += 2_000L // past 5 minutes
        assertFalse(controller.tick())
        assertEquals(1, session.stopCount)
        assertEquals(VoiceRecordingPhase.STOPPED, controller.state?.phase)
        assertEquals(300, controller.state?.elapsedSeconds)
        assertTrue(controller.state?.reachedLimit == true)
        assertTrue(controller.hasRecordedFile())

        // Sending after auto-stop uses the already-stopped recording without calling stop() again
        val prepared = controller.prepareForSend() as VoicePrepareSendResult.Ready
        assertEquals(1, session.stopCount)
        assertEquals(300u, prepared.voiceNote.seconds)
        assertEquals(VoiceNoteDefaults.MIME_TYPE, prepared.voiceNote.mimeType)
        assertEquals(
            Base64.getEncoder().encodeToString("five-min-audio".toByteArray()),
            prepared.voiceNote.audioBase64,
        )
        assertEquals(VoiceRecordingPhase.SENDING, controller.state?.phase)
    }

    @Test
    fun sendSuccessDeletesFileAndClearsState() {
        var nowMs = 5_000L
        val payload = "hello-voice".toByteArray()
        val session = FakeSession(payload = payload, createTempFile = true)
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { nowMs },
        )

        controller.start(VoiceTarget.Draft("draft:orbit:p_meridian"))
        nowMs += 3_400L
        assertTrue(controller.tick())

        val ready = controller.prepareForSend() as VoicePrepareSendResult.Ready
        assertEquals(VoiceTarget.Draft("draft:orbit:p_meridian"), ready.target)
        assertEquals(3u, ready.voiceNote.seconds)
        assertEquals(VoiceNoteDefaults.MIME_TYPE, ready.voiceNote.mimeType)
        assertEquals(Base64.getEncoder().encodeToString(payload), ready.voiceNote.audioBase64)
        assertEquals(VoiceRecordingPhase.SENDING, controller.state?.phase)

        val file = session.lastFile
        assertNotNull(file)
        assertTrue(file!!.exists())

        controller.onSendSucceeded()
        assertNull(controller.state)
        assertFalse(controller.hasRecordedFile())
        assertFalse(file.exists())
    }

    @Test
    fun refusalKeepsRecordingFileAndAllowsRetryOrDiscard() {
        var nowMs = 0L
        val payload = "retryable-audio".toByteArray()
        val session = FakeSession(payload = payload, createTempFile = true)
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { nowMs },
        )

        controller.start(VoiceTarget.Conversation("s_archived"))
        nowMs += 2_200L
        controller.tick()

        val first = controller.prepareForSend() as VoicePrepareSendResult.Ready
        assertEquals(VoiceRecordingPhase.SENDING, controller.state?.phase)
        val file = session.lastFile!!
        assertTrue(file.exists())

        // Core refuses: recording stays in STOPPED with file intact
        controller.onSendFailed()
        assertEquals(VoiceRecordingPhase.STOPPED, controller.state?.phase)
        assertEquals(2, controller.state?.elapsedSeconds)
        assertTrue(controller.hasRecordedFile())
        assertTrue(file.exists())

        // Retry send reuses the exact same recording
        val retry = controller.prepareForSend() as VoicePrepareSendResult.Ready
        assertEquals(first.voiceNote, retry.voiceNote)
        assertEquals(1, session.stopCount)

        // Refused again, then discarded deletes the file
        controller.onSendFailed()
        controller.discard()
        assertNull(controller.state)
        assertFalse(file.exists())
    }

    @Test
    fun shortRecordingErrorCleansUpAndReturnsFailure() {
        val session = FakeSession(stopError = VoiceRecorderException("Recording was too short."))
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { 100L },
        )

        controller.start(VoiceTarget.Conversation("c_civic"))
        val result = controller.prepareForSend() as VoicePrepareSendResult.Failed
        assertEquals("Recording was too short.", result.message)
        assertFalse(result.keepRecording)
        assertNull(controller.state)
        assertEquals(1, session.cancelCount)
    }
}
