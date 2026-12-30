package com.uesteibar.ortzi

import android.Manifest
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.os.SystemClock
import android.util.Log
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs

/**
 * The real recorder with real sound. It needs an emulator whose microphone the host feeds:
 * `just android-audio-test`. The host turns the sound on and off when the test logs
 * [SOUND_ON] and [SOUND_OFF].
 */
@RunWith(AndroidJUnit4::class)
class OrtziRealMicTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun levels(): List<Float> {
        var levels = emptyList<Float>()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val state = (rule.activity.application as OrtziApp).ortziState
            levels = state.voiceRecording?.levels.orEmpty()
        }
        return levels
    }

    @Test
    fun realRecorder_barsStayLowInSilenceAndFollowTheSound() {
        assumeTrue(
            "Needs the sound-enabled emulator: run `just android-audio-test`",
            InstrumentationRegistry.getArguments().getString("ortzi_real_mic") == "true",
        )
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        instrumentation.uiAutomation.grantRuntimePermission(
            instrumentation.targetContext.packageName,
            Manifest.permission.RECORD_AUDIO,
        )
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_mic").performClick()

        // The host starts this test with the sound off.
        rule.waitUntil(10_000) { levels().isNotEmpty() }
        Thread.sleep(2_000)
        val silence = levels().takeLast(RECENT)
        Log.i(TAG, "silence $silence")
        assertTrue("Silence is not low: $silence", silence.all { it <= LOW })

        Log.i(TAG, SOUND_ON)
        rule.waitUntil(15_000) { levels().takeLast(RECENT).any { it >= HIGH } }
        Thread.sleep(3_000)
        val sound = levels().takeLast(SOUND_BARS)
        Log.i(TAG, "sound $sound")
        assertTrue("Loud sound does not rise: $sound", sound.max() >= HIGH)
        // The test sound has syllables far softer than its loudest: the bars must show that.
        assertTrue("Soft and loud look alike: $sound", sound.min() <= SOFT)

        Log.i(TAG, SOUND_OFF)
        rule.waitUntil(15_000) { levels().takeLast(RECENT).all { it <= LOW } }
        Log.i(TAG, "silence again ${levels().takeLast(RECENT)}")
        rule.onNodeWithTag("voice_discard").performClick()
        rule.waitForIdle()

        // MediaRecorder hears this emulator too: the bars above must be the new recorder's.
        val line = lastRecordingLine()
        Log.i(TAG, line)
        assertTrue("Not the microphone recorder: $line", line.startsWith("Last recording: AudioRecord ·"))

        theRecordedFileHoldsTheSound()
    }

    private fun lastRecordingLine(): String {
        var line = ""
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            line = (rule.activity.application as OrtziApp).ortziState.lastRecordingLine.orEmpty()
        }
        return line
    }

    /** Silence, sound, silence, straight through the recorder, and then the file is read back. */
    private fun theRecordedFileHoldsTheSound() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val session = AndroidVoiceRecorderFactory(context).start()
        val startedAt = SystemClock.elapsedRealtime()
        assertEquals(RecorderKind.MICROPHONE, session.stats()?.recorder)
        Thread.sleep(2_000)
        Log.i(TAG, SOUND_ON)
        Thread.sleep(4_000)
        Log.i(TAG, SOUND_OFF)
        Thread.sleep(2_000)
        val recordedMs = SystemClock.elapsedRealtime() - startedAt
        val note = session.stop()
        val file = checkNotNull(note.file)

        val extractor = MediaExtractor()
        try {
            extractor.setDataSource(file.absolutePath)
            assertEquals(1, extractor.trackCount)
            val format = extractor.getTrackFormat(0)
            assertEquals(MediaFormat.MIMETYPE_AUDIO_AAC, format.getString(MediaFormat.KEY_MIME))
            assertEquals(VoiceNoteDefaults.SAMPLE_RATE_HZ, format.getInteger(MediaFormat.KEY_SAMPLE_RATE))
            assertEquals(1, format.getInteger(MediaFormat.KEY_CHANNEL_COUNT))
            val fileMs = format.getLong(MediaFormat.KEY_DURATION) / 1_000L
            Log.i(TAG, "recorded ${recordedMs}ms, the file holds ${fileMs}ms in ${file.length()} bytes")
            assertTrue(
                "The file lasts ${fileMs}ms, the recording ${recordedMs}ms",
                abs(fileMs - recordedMs) <= recordedMs / 10,
            )

            extractor.selectTrack(0)
            val pcm = decode(extractor, format)
            val quiet = peakBetween(pcm, 0.3, 1.5)
            val loud = peakBetween(pcm, 3.0, 5.5)
            Log.i(TAG, "decoded ${pcm.size} samples, peak $quiet in the silence and $loud with sound")
            assertTrue("The file is silent where the sound played: $loud", loud >= AUDIBLE_PEAK)
            assertTrue("The file is not silent before the sound: $quiet", quiet < loud / 8)
        } finally {
            extractor.release()
            note.delete()
        }
    }

    private fun peakBetween(pcm: ShortArray, fromSeconds: Double, toSeconds: Double): Int {
        val rate = VoiceNoteDefaults.SAMPLE_RATE_HZ
        val part = pcm.copyOfRange((fromSeconds * rate).toInt(), (toSeconds * rate).toInt())
        return peakOf(part, part.size)
    }

    private fun decode(extractor: MediaExtractor, format: MediaFormat): ShortArray {
        val decoder = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_AUDIO_AAC)
        decoder.configure(format, null, null, 0)
        decoder.start()
        val pcm = ByteArrayOutputStream()
        val info = MediaCodec.BufferInfo()
        var inputDone = false
        val deadline = SystemClock.elapsedRealtime() + 20_000
        try {
            while (true) {
                check(SystemClock.elapsedRealtime() < deadline) { "The decoder did not finish." }
                val input = if (inputDone) -1 else decoder.dequeueInputBuffer(10_000)
                if (input >= 0) {
                    val size = extractor.readSampleData(checkNotNull(decoder.getInputBuffer(input)), 0)
                    if (size < 0) {
                        decoder.queueInputBuffer(input, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                        inputDone = true
                    } else {
                        decoder.queueInputBuffer(input, 0, size, extractor.sampleTime, 0)
                        extractor.advance()
                    }
                }
                val output = decoder.dequeueOutputBuffer(info, 10_000)
                if (output >= 0) {
                    val bytes = ByteArray(info.size)
                    checkNotNull(decoder.getOutputBuffer(output)).apply { position(info.offset) }.get(bytes)
                    pcm.write(bytes)
                    decoder.releaseOutputBuffer(output, false)
                    if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) break
                }
            }
        } finally {
            decoder.stop()
            decoder.release()
        }
        val shorts = ByteBuffer.wrap(pcm.toByteArray()).order(ByteOrder.nativeOrder()).asShortBuffer()
        return ShortArray(shorts.remaining()).also { shorts.get(it) }
    }

    private companion object {
        const val TAG = "OrtziRealMicTest"
        const val SOUND_ON = "SOUND_ON"
        const val SOUND_OFF = "SOUND_OFF"
        const val RECENT = 8
        const val SOUND_BARS = 20
        const val LOW = 0.15f
        const val HIGH = 0.6f
        const val SOFT = 0.4f
        const val AUDIBLE_PEAK = 3_000
    }
}
