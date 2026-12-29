package com.uesteibar.ortzi

import android.content.Context
import android.media.MediaRecorder
import android.os.Build
import uniffi.ortzi_core.VoiceNote
import java.io.File
import java.util.Base64
import java.util.UUID
import kotlin.math.abs
import kotlin.math.log10
import kotlin.math.roundToInt
import kotlin.math.sin

object VoiceNoteDefaults {
    const val MIME_TYPE = "audio/mp4"
    const val MAX_DURATION_SECONDS = 300
    const val MAX_DURATION_MS = MAX_DURATION_SECONDS * 1000L
    const val WAVEFORM_BARS = 56
    const val SAMPLE_INTERVAL_MS = 100L
    const val SAMPLE_RATE_HZ = 16_000
    const val BIT_RATE_BPS = 32_000
    const val VOICE_DIR_NAME = "voice_notes"
    const val PERMISSION_DENIED_MESSAGE = "Microphone permission is needed to record voice notes."
}

enum class VoiceRecordingPhase {
    RECORDING,
    STOPPED,
    SENDING,
}

sealed interface VoiceTarget {
    data class Conversation(val conversationId: String) : VoiceTarget
    data class Draft(val placeKey: String) : VoiceTarget
}

data class VoiceRecordingUiState(
    val phase: VoiceRecordingPhase,
    val elapsedMs: Long,
    val levels: List<Float>,
    val target: VoiceTarget,
) {
    val elapsedSeconds: Int
        get() = (elapsedMs / 1000L).toInt().coerceIn(0, VoiceNoteDefaults.MAX_DURATION_SECONDS)

    val isRecording: Boolean
        get() = phase == VoiceRecordingPhase.RECORDING

    val isSending: Boolean
        get() = phase == VoiceRecordingPhase.SENDING

    val reachedLimit: Boolean
        get() = elapsedMs >= VoiceNoteDefaults.MAX_DURATION_MS
}

object VoiceRecordingMath {
    private const val MAX_AMPLITUDE = 32767.0
    private const val MIN_DB = -48.0

    fun normalizeAmplitude(maxAmplitude: Int): Float {
        if (maxAmplitude <= 0) return 0f
        if (maxAmplitude >= MAX_AMPLITUDE) return 1f
        val db = 20.0 * log10(maxAmplitude.toDouble() / MAX_AMPLITUDE)
        return ((db - MIN_DB) / -MIN_DB).toFloat().coerceIn(0f, 1f)
    }

    fun formatDuration(seconds: Int): String {
        val safe = seconds.coerceAtLeast(0)
        val minutes = safe / 60
        val secs = safe % 60
        return "$minutes:${secs.toString().padStart(2, '0')}"
    }

    fun initialLevels(barCount: Int = VoiceNoteDefaults.WAVEFORM_BARS): List<Float> =
        List(barCount) { 0f }

    fun appendLevel(levels: List<Float>, level: Float): List<Float> {
        if (levels.isEmpty()) return emptyList()
        val clamped = level.coerceIn(0f, 1f)
        val next = ArrayList<Float>(levels.size)
        for (i in 1 until levels.size) {
            next.add(levels[i])
        }
        next.add(clamped)
        return next
    }

    fun bubbleBarHeightsDp(barCount: Int = 22): List<Float> =
        List(barCount) { j -> (4 + (13.0 * abs(sin(j * 1.7 + 1.0))).roundToInt()).toFloat() }
}

class RecordedVoiceFile(
    val mimeType: String = VoiceNoteDefaults.MIME_TYPE,
    val file: File? = null,
    private val rawBytes: ByteArray? = null,
) {
    fun encodeBase64(): String {
        val bytes = rawBytes ?: file?.readBytes() ?: ByteArray(0)
        return Base64.getEncoder().encodeToString(bytes)
    }

    fun isEmpty(): Boolean =
        if (rawBytes != null) rawBytes.isEmpty() else (file == null || !file.exists() || file.length() <= 0L)

    fun delete() {
        try {
            file?.delete()
        } catch (_: Throwable) {
        }
    }
}

class VoiceRecorderException(message: String, cause: Throwable? = null) : RuntimeException(message, cause)

interface VoiceRecorderSession {
    fun pollAmplitude(): Float
    fun stop(): RecordedVoiceFile
    fun cancel()
}

fun interface VoiceRecorderFactory {
    fun start(): VoiceRecorderSession
}

sealed interface VoiceStartResult {
    data object Started : VoiceStartResult
    data class Failed(val message: String) : VoiceStartResult
}

sealed interface VoicePrepareSendResult {
    data class Ready(val voiceNote: VoiceNote, val target: VoiceTarget) : VoicePrepareSendResult
    data class Failed(val message: String, val keepRecording: Boolean) : VoicePrepareSendResult
}

/**
 * Pure recording state machine managing the live timer, waveform history, 5-minute auto-stop,
 * retryable sending state, and recorded file lifecycle.
 */
class VoiceRecordingController(
    private val recorderFactory: VoiceRecorderFactory,
    private val clockMs: () -> Long,
    private val barCount: Int = VoiceNoteDefaults.WAVEFORM_BARS,
) {
    var state: VoiceRecordingUiState? = null
        private set

    private var activeSession: VoiceRecorderSession? = null
    private var recordedFile: RecordedVoiceFile? = null
    private var startedAtMs: Long = 0L

    fun hasRecordedFile(): Boolean = recordedFile != null

    fun start(target: VoiceTarget): VoiceStartResult {
        discard()
        val session = try {
            recorderFactory.start()
        } catch (e: Throwable) {
            return VoiceStartResult.Failed(e.message?.takeIf { it.isNotBlank() } ?: "Could not start recording.")
        }
        activeSession = session
        startedAtMs = clockMs()
        state = VoiceRecordingUiState(
            phase = VoiceRecordingPhase.RECORDING,
            elapsedMs = 0L,
            levels = VoiceRecordingMath.initialLevels(barCount),
            target = target,
        )
        return VoiceStartResult.Started
    }

    /**
     * Advances the timer and waveform by one sample. Returns true while recording should keep
     * ticking, or false once stopped or cleared.
     */
    fun tick(): Boolean {
        val current = state ?: return false
        val session = activeSession ?: return false
        if (current.phase != VoiceRecordingPhase.RECORDING) return false

        val rawElapsed = (clockMs() - startedAtMs).coerceAtLeast(0L)
        val level = try {
            session.pollAmplitude()
        } catch (_: Throwable) {
            0f
        }
        val nextLevels = VoiceRecordingMath.appendLevel(current.levels, level)

        if (rawElapsed >= VoiceNoteDefaults.MAX_DURATION_MS) {
            return stopForLimit(current, nextLevels)
        }

        state = current.copy(
            elapsedMs = rawElapsed,
            levels = nextLevels,
        )
        return true
    }

    /**
     * Stops an active recording cleanly (for example when the app moves to the background) while
     * keeping the recorded audio available to send or discard.
     */
    fun pauseToStopped() {
        val current = state ?: return
        val session = activeSession ?: return
        if (current.phase != VoiceRecordingPhase.RECORDING) return
        val elapsed = (clockMs() - startedAtMs).coerceIn(0L, VoiceNoteDefaults.MAX_DURATION_MS)
        try {
            val file = session.stop()
            activeSession = null
            if (file.isEmpty()) {
                file.delete()
                state = null
                return
            }
            recordedFile = file
            state = current.copy(
                phase = VoiceRecordingPhase.STOPPED,
                elapsedMs = elapsed,
            )
        } catch (_: Throwable) {
            try {
                session.cancel()
            } catch (_: Throwable) {
            }
            activeSession = null
            state = null
        }
    }

    fun prepareForSend(): VoicePrepareSendResult {
        val current = state ?: return VoicePrepareSendResult.Failed("No recording to send.", keepRecording = false)
        if (current.phase == VoiceRecordingPhase.SENDING) {
            return VoicePrepareSendResult.Failed("Already sending.", keepRecording = true)
        }

        var finalElapsedMs = current.elapsedMs
        val file = if (current.phase == VoiceRecordingPhase.RECORDING) {
            val session = activeSession
            if (session == null) {
                state = null
                return VoicePrepareSendResult.Failed("No active recording.", keepRecording = false)
            }
            finalElapsedMs = (clockMs() - startedAtMs).coerceIn(0L, VoiceNoteDefaults.MAX_DURATION_MS)
            try {
                val stopped = session.stop()
                activeSession = null
                if (stopped.isEmpty()) {
                    stopped.delete()
                    state = null
                    return VoicePrepareSendResult.Failed("Recording was too short.", keepRecording = false)
                }
                recordedFile = stopped
                stopped
            } catch (e: Throwable) {
                try {
                    session.cancel()
                } catch (_: Throwable) {
                }
                activeSession = null
                state = null
                val msg = e.message?.takeIf { it.isNotBlank() } ?: "Recording was too short."
                return VoicePrepareSendResult.Failed(msg, keepRecording = false)
            }
        } else {
            recordedFile ?: run {
                state = null
                return VoicePrepareSendResult.Failed("Recording is no longer available.", keepRecording = false)
            }
        }

        val encoded = try {
            file.encodeBase64()
        } catch (_: Throwable) {
            return VoicePrepareSendResult.Failed("Could not read the recording.", keepRecording = true)
        }
        if (encoded.isEmpty()) {
            file.delete()
            recordedFile = null
            state = null
            return VoicePrepareSendResult.Failed("Recording was empty.", keepRecording = false)
        }

        val durationSeconds = ((finalElapsedMs / 1000L).toInt())
            .coerceIn(1, VoiceNoteDefaults.MAX_DURATION_SECONDS)
        state = current.copy(
            phase = VoiceRecordingPhase.SENDING,
            elapsedMs = finalElapsedMs,
        )
        return VoicePrepareSendResult.Ready(
            voiceNote = VoiceNote(
                audioBase64 = encoded,
                mimeType = file.mimeType,
                seconds = durationSeconds.toUInt(),
            ),
            target = current.target,
        )
    }

    fun onSendSucceeded() {
        recordedFile?.delete()
        recordedFile = null
        activeSession = null
        state = null
    }

    fun onSendFailed() {
        val current = state ?: return
        if (current.phase == VoiceRecordingPhase.SENDING) {
            state = current.copy(phase = VoiceRecordingPhase.STOPPED)
        }
    }

    fun discard() {
        activeSession?.let { session ->
            try {
                session.cancel()
            } catch (_: Throwable) {
            }
        }
        activeSession = null
        recordedFile?.delete()
        recordedFile = null
        state = null
    }

    private fun stopForLimit(
        current: VoiceRecordingUiState,
        nextLevels: List<Float>,
    ): Boolean {
        val session = activeSession
        activeSession = null
        if (session == null) {
            state = current.copy(
                phase = VoiceRecordingPhase.STOPPED,
                elapsedMs = VoiceNoteDefaults.MAX_DURATION_MS,
                levels = nextLevels,
            )
            return false
        }
        try {
            val file = session.stop()
            if (file.isEmpty()) {
                file.delete()
                state = null
                return false
            }
            recordedFile = file
            state = current.copy(
                phase = VoiceRecordingPhase.STOPPED,
                elapsedMs = VoiceNoteDefaults.MAX_DURATION_MS,
                levels = nextLevels,
            )
        } catch (_: Throwable) {
            try {
                session.cancel()
            } catch (_: Throwable) {
            }
            state = null
        }
        return false
    }
}

class AndroidVoiceRecorderFactory(context: Context) : VoiceRecorderFactory {
    private val appContext = context.applicationContext

    override fun start(): VoiceRecorderSession {
        val dir = voiceNotesDir(appContext)
        if (!dir.exists()) {
            dir.mkdirs()
        }
        val outputFile = File(dir, "voice_${System.currentTimeMillis()}_${UUID.randomUUID()}.m4a")
        val recorder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            MediaRecorder(appContext)
        } else {
            @Suppress("DEPRECATION")
            MediaRecorder()
        }
        try {
            recorder.setAudioSource(MediaRecorder.AudioSource.MIC)
            recorder.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            recorder.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
            recorder.setAudioChannels(1)
            recorder.setAudioSamplingRate(VoiceNoteDefaults.SAMPLE_RATE_HZ)
            recorder.setAudioEncodingBitRate(VoiceNoteDefaults.BIT_RATE_BPS)
            recorder.setMaxDuration((VoiceNoteDefaults.MAX_DURATION_MS + 5_000L).toInt())
            recorder.setOutputFile(outputFile.absolutePath)
            recorder.prepare()
            recorder.start()
        } catch (e: Throwable) {
            try {
                recorder.release()
            } catch (_: Throwable) {
            }
            outputFile.delete()
            throw VoiceRecorderException("Could not start recording.", e)
        }

        return AndroidVoiceRecorderSession(recorder, outputFile)
    }

    companion object {
        fun voiceNotesDir(context: Context): File =
            File(context.applicationContext.noBackupFilesDir, VoiceNoteDefaults.VOICE_DIR_NAME)

        fun cleanupOrphanedFiles(context: Context) {
            val dir = voiceNotesDir(context)
            val files = dir.listFiles() ?: return
            for (file in files) {
                try {
                    file.delete()
                } catch (_: Throwable) {
                }
            }
        }
    }
}

private class AndroidVoiceRecorderSession(
    private val recorder: MediaRecorder,
    private val outputFile: File,
) : VoiceRecorderSession {
    private var released = false

    override fun pollAmplitude(): Float {
        if (released) return 0f
        val raw = try {
            recorder.maxAmplitude
        } catch (_: Throwable) {
            0
        }
        return VoiceRecordingMath.normalizeAmplitude(raw)
    }

    override fun stop(): RecordedVoiceFile {
        if (released) {
            throw VoiceRecorderException("Recording already stopped.")
        }
        released = true
        return try {
            recorder.stop()
            recorder.release()
            if (!outputFile.exists() || outputFile.length() <= 0L) {
                outputFile.delete()
                throw VoiceRecorderException("Recording was too short.")
            }
            RecordedVoiceFile(
                mimeType = VoiceNoteDefaults.MIME_TYPE,
                file = outputFile,
            )
        } catch (e: VoiceRecorderException) {
            throw e
        } catch (e: Throwable) {
            try {
                recorder.release()
            } catch (_: Throwable) {
            }
            outputFile.delete()
            throw VoiceRecorderException("Recording was too short.", e)
        }
    }

    override fun cancel() {
        if (!released) {
            released = true
            try {
                recorder.stop()
            } catch (_: Throwable) {
            }
            try {
                recorder.release()
            } catch (_: Throwable) {
            }
        }
        try {
            outputFile.delete()
        } catch (_: Throwable) {
        }
    }
}
