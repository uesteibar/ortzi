package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

class VoiceLevelTest {

    private fun level(peak: Int) = VoiceRecordingMath.normalizeAmplitude(peak)

    private class MeteredSession(private val meter: LevelMeter) : VoiceRecorderSession {
        override fun pollAmplitude(): Float = meter.take()
        override fun onLevelShown() = meter.shown()
        override fun stats(): RecordingStats = meter.stats()
        override fun stop() = RecordedVoiceFile(VoiceNoteDefaults.MIME_TYPE, rawBytes = byteArrayOf(1))
        override fun cancel() = Unit
    }

    @Test
    fun theBarIsTheLoudestStretchSinceTheLastPoll() {
        val meter = LevelMeter(RecorderKind.MICROPHONE)

        meter.add(20_000)
        meter.add(200)
        assertEquals(level(20_000), meter.take(), 0.0001f)
        // A poll that comes before the next stretch keeps the bar instead of showing silence.
        assertEquals(level(20_000), meter.take(), 0.0001f)

        meter.add(300)
        assertEquals(level(300), meter.take(), 0.0001f)

        // The microphone stopped delivering: nothing more is heard.
        meter.end()
        assertEquals(0f, meter.take(), 0.0001f)
    }

    @Test
    fun statsSayWhatWasMeasuredAndHowMuchReachedTheScreen() {
        val meter = LevelMeter(RecorderKind.MICROPHONE)
        meter.add(18_034)
        meter.add(12)
        meter.take()
        meter.shown()
        meter.add(40)
        meter.take()
        meter.add(50)

        assertEquals(
            RecordingStats(RecorderKind.MICROPHONE, samples = 4, lowestPeak = 12, highestPeak = 18_034, onScreen = 2),
            meter.stats(),
        )
    }

    @Test
    fun theLineSaysWhenTheMicrophoneHadToBeOpenedAgain() {
        val meter = LevelMeter(RecorderKind.MICROPHONE)
        meter.add(40)

        assertFalse(meter.stats().line().contains("reopened"))
        meter.reopened()
        meter.reopened()
        assertTrue(meter.stats().line().endsWith("· microphone reopened 2×"))
    }

    @Test
    fun thePeakIsTheLargestSwingOfTheSamplesThatWereRead() {
        val pcm = shortArrayOf(3, -900, 100, 30_000)

        assertEquals(900, peakOf(pcm, count = 3))
        assertEquals(32_767, peakOf(shortArrayOf(Short.MIN_VALUE), count = 1))
    }

    @Test
    fun aMicrophoneThatCannotStartLeavesTheNoteToTheFallback() {
        val fallback = MeteredSession(LevelMeter(RecorderKind.FALLBACK))
        val factory = FallbackVoiceRecorderFactory(
            primary = { throw IOException("no microphone") },
            fallback = { fallback },
        )

        assertEquals(fallback, factory.start())
    }

    @Test
    fun theLastRecordingStaysReadableAfterItIsOver() {
        val meter = LevelMeter(RecorderKind.MICROPHONE)
        val controller = VoiceRecordingController(recorderFactory = { MeteredSession(meter) }, clockMs = { 0L })

        controller.start(VoiceTarget.Conversation("c1"))
        meter.add(5_000)
        controller.tick()
        controller.discard()

        assertEquals(
            RecordingStats(RecorderKind.MICROPHONE, samples = 1, lowestPeak = 5_000, highestPeak = 5_000, onScreen = 1),
            controller.lastRecording,
        )
    }
}
