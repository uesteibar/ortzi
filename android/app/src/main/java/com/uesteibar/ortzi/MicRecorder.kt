package com.uesteibar.ortzi

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaMuxer
import android.media.MediaRecorder
import android.os.Process
import android.util.Log
import java.io.File
import java.nio.ByteOrder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private const val TAG = "OrtziMic"

/** About 100 ms: each bar level comes from the peak of one of these. */
private const val STRETCH_SAMPLES = VoiceNoteDefaults.SAMPLE_RATE_HZ / 10

/** A recording that nobody stops ends here, a little after the longest note. */
private const val MAX_SAMPLES =
    (VoiceNoteDefaults.MAX_DURATION_MS + 5_000L) * VoiceNoteDefaults.SAMPLE_RATE_HZ / 1_000L

private const val START_TIMEOUT_MS = 2_000L
private const val STOP_TIMEOUT_MS = 2_000L
private const val CODEC_WAIT_US = 10_000L
private const val CODEC_MAX_WAITS = 100

/** Long enough for the system to put the input on standby, so that the next one starts it afresh. */
private const val REOPEN_PAUSE_MS = 200L

/** The microphone as 16-bit mono PCM, with a second of buffer. The caller holds RECORD_AUDIO. */
@SuppressLint("MissingPermission")
internal fun openMicrophone(): AudioRecord {
    val smallest = AudioRecord.getMinBufferSize(
        VoiceNoteDefaults.SAMPLE_RATE_HZ,
        AudioFormat.CHANNEL_IN_MONO,
        AudioFormat.ENCODING_PCM_16BIT,
    )
    check(smallest > 0) { "No microphone buffer size: $smallest" }
    return AudioRecord(
        MediaRecorder.AudioSource.MIC,
        VoiceNoteDefaults.SAMPLE_RATE_HZ,
        AudioFormat.CHANNEL_IN_MONO,
        AudioFormat.ENCODING_PCM_16BIT,
        maxOf(smallest, VoiceNoteDefaults.SAMPLE_RATE_HZ * Short.SIZE_BYTES),
    )
}

private class AudioRecordInput(private val record: AudioRecord) : MicrophoneInput {
    override val bufferFrames: Int get() = record.bufferSizeInFrames

    override fun read(into: ShortArray): Int = record.read(into, 0, into.size)

    override fun readBuffered(into: ShortArray): Int =
        record.read(into, 0, into.size, AudioRecord.READ_NON_BLOCKING)

    override fun stop() = record.stop()

    override fun close() {
        runCatching { record.stop() }
        record.release()
    }
}

private fun capturing(record: AudioRecord): MicrophoneInput {
    try {
        record.startRecording()
        check(record.recordingState == AudioRecord.RECORDSTATE_RECORDING) { "The microphone did not start." }
    } catch (failure: Exception) {
        record.release()
        throw failure
    }
    return AudioRecordInput(record)
}

/**
 * A voice note from the microphone signal itself. One thread reads the PCM, measures it and encodes
 * it, so a recording that has sound has a level.
 */
internal class MicRecorderSession private constructor(
    openMicrophone: () -> AudioRecord,
    private val outputFile: File,
) : VoiceRecorderSession {
    private val meter = LevelMeter(RecorderKind.MICROPHONE)
    private val microphone = ReopeningMicrophone(
        open = { capturing(openMicrophone()) },
        pause = { Thread.sleep(REOPEN_PAUSE_MS) },
        onReopen = { why ->
            Log.w(TAG, "opening the microphone again: $why")
            meter.reopened()
        },
    )
    private val started = CountDownLatch(1)
    private val thread = Thread(::record, "ortzi-mic-recorder")
    private var ended = false

    @Volatile private var stopRequested = false
    @Volatile private var startFailure: Throwable? = null
    @Volatile private var samplesRecorded = 0L
    @Volatile private var fileClosed = false

    override fun pollAmplitude(): Float = meter.take()

    override fun onLevelShown() = meter.shown()

    override fun stats(): RecordingStats = meter.stats()

    override fun stop(): RecordedVoiceFile {
        if (ended) throw VoiceRecorderException("Recording already stopped.")
        end()
        if (!fileClosed || samplesRecorded == 0L || outputFile.length() == 0L) {
            outputFile.delete()
            throw VoiceRecorderException("Recording was too short.")
        }
        return RecordedVoiceFile(mimeType = VoiceNoteDefaults.MIME_TYPE, file = outputFile)
    }

    override fun cancel() {
        if (!ended) end()
        outputFile.delete()
    }

    private fun end() {
        ended = true
        stopRequested = true
        thread.join(STOP_TIMEOUT_MS)
        if (thread.isAlive) {
            // A read that never returns: stopping the microphone releases it.
            runCatching { microphone.stop() }
            thread.join(STOP_TIMEOUT_MS)
        }
    }

    private fun record() {
        var encoder: Mp4Encoder? = null
        try {
            Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
            val output = Mp4Encoder(outputFile)
            encoder = output

            val stretch = ShortArray(STRETCH_SAMPLES)
            while (!stopRequested && samplesRecorded < MAX_SAMPLES) {
                val count = microphone.read(stretch)
                if (count == 0) continue
                meter.add(peakOf(stretch, count))
                output.encode(stretch, count)
                samplesRecorded += count
                started.countDown()
            }

            // What the microphone had captured when the stop came.
            var buffered = microphone.bufferFrames
            while (buffered > 0) {
                val count = microphone.readBuffered(stretch)
                if (count <= 0) break
                output.encode(stretch, count)
                samplesRecorded += count
                buffered -= count
            }
        } catch (failure: Exception) {
            // Before the first stretch this means "cannot start". Later only the file or the encoder
            // can fail here, and the note keeps what was recorded until then.
            Log.w(TAG, "the recording ended after $samplesRecorded samples", failure)
            if (started.count > 0) startFailure = failure
        } finally {
            meter.end()
            runCatching { microphone.close() }
            fileClosed = encoder?.finish() == true
            started.countDown()
        }
    }

    companion object {
        /** Returns once the first stretch is encoded, and throws when that does not happen. */
        fun start(outputFile: File, openMicrophone: () -> AudioRecord): MicRecorderSession {
            val session = MicRecorderSession(openMicrophone, outputFile)
            session.thread.start()
            val inTime = session.started.await(START_TIMEOUT_MS, TimeUnit.MILLISECONDS)
            if (!inTime || session.startFailure != null) {
                session.cancel()
                throw VoiceRecorderException("The microphone recorder did not start.", session.startFailure)
            }
            return session
        }
    }
}

/** AAC-LC in an MP4 file, at the rate and bit rate of a voice note. Used from one thread. */
private class Mp4Encoder(file: File) {
    private val codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC)
    private val muxer: MediaMuxer
    private val info = MediaCodec.BufferInfo()
    private var track = -1
    private var samplesIn = 0L
    private var lastWrittenUs = -1L

    init {
        try {
            val format = MediaFormat.createAudioFormat(
                MediaFormat.MIMETYPE_AUDIO_AAC,
                VoiceNoteDefaults.SAMPLE_RATE_HZ,
                1,
            ).apply {
                setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
                setInteger(MediaFormat.KEY_BIT_RATE, VoiceNoteDefaults.BIT_RATE_BPS)
            }
            codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            codec.start()
            muxer = MediaMuxer(file.absolutePath, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
        } catch (failure: Exception) {
            codec.release()
            throw failure
        }
    }

    fun encode(samples: ShortArray, count: Int) {
        var offset = 0
        while (offset < count) {
            val index = inputBuffer()
            val buffer = checkNotNull(codec.getInputBuffer(index))
            buffer.clear()
            val room = buffer.order(ByteOrder.nativeOrder()).asShortBuffer()
            val length = minOf(count - offset, room.remaining())
            room.put(samples, offset, length)
            codec.queueInputBuffer(index, 0, length * Short.SIZE_BYTES, inputTimeUs(), 0)
            samplesIn += length
            offset += length
            drain(toEnd = false)
        }
    }

    /** Drains the encoder and closes the file. False when the file could not be closed. */
    fun finish(): Boolean {
        runCatching {
            codec.queueInputBuffer(inputBuffer(), 0, 0, inputTimeUs(), MediaCodec.BUFFER_FLAG_END_OF_STREAM)
            drain(toEnd = true)
        }
        runCatching { codec.stop() }
        codec.release()
        val closed = runCatching { muxer.stop() }.isSuccess
        muxer.release()
        return closed
    }

    private fun inputTimeUs(): Long = samplesIn * 1_000_000L / VoiceNoteDefaults.SAMPLE_RATE_HZ

    private fun inputBuffer(): Int {
        repeat(CODEC_MAX_WAITS) {
            val index = codec.dequeueInputBuffer(CODEC_WAIT_US)
            if (index >= 0) return index
            drain(toEnd = false)
        }
        error("The encoder takes no input.")
    }

    private fun drain(toEnd: Boolean) {
        var waits = 0
        while (true) {
            val index = codec.dequeueOutputBuffer(info, if (toEnd) CODEC_WAIT_US else 0L)
            if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                track = muxer.addTrack(codec.outputFormat)
                muxer.start()
            } else if (index == MediaCodec.INFO_TRY_AGAIN_LATER) {
                if (!toEnd || ++waits > CODEC_MAX_WAITS) return
            } else if (index >= 0) {
                // The codec configuration is already part of the track format.
                val isConfig = info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
                if (!isConfig && info.size > 0) {
                    info.presentationTimeUs = maxOf(info.presentationTimeUs, lastWrittenUs + 1)
                    lastWrittenUs = info.presentationTimeUs
                    muxer.writeSampleData(track, checkNotNull(codec.getOutputBuffer(index)), info)
                }
                codec.releaseOutputBuffer(index, false)
                if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return
            }
        }
    }
}
