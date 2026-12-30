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
    fun barsStayLowForRoomNoiseAndSpreadSpeechOverTheHeight() {
        val noise = VoiceRecordingMath.normalizeAmplitude(200)
        val soft = VoiceRecordingMath.normalizeAmplitude(1500)
        val loud = VoiceRecordingMath.normalizeAmplitude(20000)

        assertTrue("Room noise should be a still, low bar: $noise", noise <= 0.1f)
        assertTrue("Soft speech should rise a little: $soft", soft in 0.15f..0.3f)
        assertTrue("Loud speech should be tall: $loud", loud >= 0.75f)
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
        val taken = controller.takeForSend() as VoiceTakeForSendResult.Ready
        assertEquals(1, session.stopCount)
        assertEquals(300u, taken.voiceNote.seconds)
        assertEquals(300, taken.seconds)
        assertEquals(VoiceNoteDefaults.MIME_TYPE, taken.voiceNote.mimeType)
        assertEquals(
            Base64.getEncoder().encodeToString("five-min-audio".toByteArray()),
            taken.voiceNote.audioBase64,
        )
        assertNull(controller.state)
        assertFalse(controller.hasRecordedFile())
    }

    @Test
    fun takeForSendReturnsComposerImmediatelyAndTransfersFileOwnership() {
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

        val ready = controller.takeForSend() as VoiceTakeForSendResult.Ready
        assertEquals(VoiceTarget.Draft("draft:orbit:p_meridian"), ready.target)
        assertEquals(3u, ready.voiceNote.seconds)
        assertEquals(3, ready.seconds)
        assertEquals(VoiceNoteDefaults.MIME_TYPE, ready.voiceNote.mimeType)
        assertEquals(Base64.getEncoder().encodeToString(payload), ready.voiceNote.audioBase64)
        // Composer recording state is cleared immediately so a new recording or text can start
        assertNull(controller.state)
        assertFalse(controller.hasRecordedFile())

        val file = session.lastFile
        assertNotNull(file)
        assertTrue(file!!.exists())
        ready.recordedFile.delete()
        assertFalse(file.exists())
    }

    @Test
    fun pendingSendListTracksFailRetrySettleAndDiscardWithoutDoubles() {
        val f1 = File.createTempFile("ortzi_pv1_", ".m4a").apply { writeBytes("a".toByteArray()) }
        val f2 = File.createTempFile("ortzi_pv2_", ".m4a").apply { writeBytes("b".toByteArray()) }
        val n1 = PendingSend(
            id = "pv_1",
            target = VoiceTarget.Conversation("c_civic"),
            payload = PendingSendPayload.Voice(
                seconds = 2,
                voiceNote = uniffi.ortzi_core.VoiceNote("YQ==", VoiceNoteDefaults.MIME_TYPE, 2u),
                recordedFile = RecordedVoiceFile(file = f1),
            ),
            status = PendingSendStatus.InFlight,
        )
        val n2 = PendingSend(
            id = "pv_2",
            target = VoiceTarget.Conversation("c_civic"),
            payload = PendingSendPayload.Voice(
                seconds = 5,
                voiceNote = uniffi.ortzi_core.VoiceNote("Yg==", VoiceNoteDefaults.MIME_TYPE, 5u),
                recordedFile = RecordedVoiceFile(file = f2),
            ),
            status = PendingSendStatus.InFlight,
        )

        var list = listOf(n1, n2)
        list = PendingSendList.markFailed(list, "pv_1", "Restore it first")
        assertEquals(PendingSendStatus.Failed("Restore it first"), list[0].status)
        assertEquals(PendingSendStatus.InFlight, list[1].status)

        // Settling a 5s voice item removes only the in-flight 5s note, leaving the failed 2s note
        val (afterSettle, settled) = PendingSendList.settleMatchingVoice(list, "c_civic", 5)
        assertEquals("pv_2", settled?.id)
        assertEquals(1, afterSettle.size)
        assertEquals("pv_1", afterSettle[0].id)

        // Retrying moves failed note back to in-flight
        val retried = PendingSendList.markInFlight(afterSettle, "pv_1")
        assertEquals(PendingSendStatus.InFlight, retried[0].status)

        // Discarding removes the note so caller can delete its file
        val (afterDiscard, discarded) = PendingSendList.removeById(retried, "pv_1")
        assertTrue(afterDiscard.isEmpty())
        assertEquals("pv_1", discarded?.id)
        f1.delete()
        f2.delete()
    }

    @Test
    fun shortRecordingErrorCleansUpAndReturnsFailure() {
        val session = FakeSession(stopError = VoiceRecorderException("Recording was too short."))
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { 100L },
        )

        controller.start(VoiceTarget.Conversation("c_civic"))
        val result = controller.takeForSend() as VoiceTakeForSendResult.Failed
        assertEquals("Recording was too short.", result.message)
        assertNull(controller.state)
        assertEquals(1, session.cancelCount)
    }

    @Test
    fun offMainThreadRecorderDouble_levelsReachVoiceRecordingState() {
        var nowMs = 500L
        val callerThread = Thread.currentThread().name
        val polledThreads = java.util.Collections.synchronizedList(mutableListOf<String>())
        val inputs = listOf(0f, 0.22f, 0.84f, 0.45f)
        var idx = 0
        val session = object : VoiceRecorderSession {
            override fun pollAmplitude(): Float {
                polledThreads.add(Thread.currentThread().name)
                return inputs[idx++ % inputs.size]
            }

            override fun stop(): RecordedVoiceFile = RecordedVoiceFile(rawBytes = byteArrayOf(1))
            override fun cancel() = Unit
        }
        val controller = VoiceRecordingController(
            recorderFactory = { session },
            clockMs = { nowMs },
            barCount = 4,
        )
        assertEquals(VoiceStartResult.Started, controller.start(VoiceTarget.Conversation("c_civic")))
        assertEquals(listOf(0f, 0f, 0f, 0f), controller.state?.levels)

        val worker = CoreCommandWorker("ortzi-test-voice-level")
        try {
            repeat(inputs.size) {
                val active = controller.activeSessionForPoll()!!
                val latch = java.util.concurrent.CountDownLatch(1)
                var sampled = 0f
                worker.enqueue {
                    sampled = active.pollAmplitude()
                    latch.countDown()
                }
                assertTrue(latch.await(5, java.util.concurrent.TimeUnit.SECONDS))
                nowMs += VoiceNoteDefaults.SAMPLE_INTERVAL_MS
                assertTrue(controller.recordSample(sampled))
            }
        } finally {
            worker.shutdown()
        }

        assertEquals(listOf(0f, 0.22f, 0.84f, 0.45f), controller.state?.levels)
        assertTrue("All polls must run off calling thread", polledThreads.all { it != callerThread })
    }
}
