package com.uesteibar.ortzi

import android.content.Context
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Build
import uniffi.ortzi_core.Approval
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.VoiceNote
import java.io.File
import java.util.Base64
import java.util.UUID
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

object VoiceNoteDefaults {
    const val MIME_TYPE = "audio/mp4"
    const val MAX_DURATION_SECONDS = 300
    const val MAX_DURATION_MS = MAX_DURATION_SECONDS * 1000L
    const val WAVEFORM_BARS = 56
    const val SAMPLE_INTERVAL_MS = 125L
    const val SAMPLE_RATE_HZ = 16_000
    const val BIT_RATE_BPS = 32_000
    const val VOICE_DIR_NAME = "voice_notes"
    const val PERMISSION_DENIED_MESSAGE = "Microphone permission is needed to record voice notes."
}

enum class VoiceRecordingPhase {
    RECORDING,
    STOPPED,
}

sealed interface PendingSendStatus {
    data object InFlight : PendingSendStatus
    data class Failed(val reason: String) : PendingSendStatus
}

sealed interface PendingSendPayload {
    data class Voice(
        val seconds: Int,
        val voiceNote: VoiceNote,
        val recordedFile: RecordedVoiceFile,
    ) : PendingSendPayload

    data class Files(
        val text: String,
        val files: List<PickedAttachment>,
        val encoded: List<Attachment>? = null,
    ) : PendingSendPayload
}

data class PendingSend(
    val id: String,
    val target: VoiceTarget,
    val payload: PendingSendPayload,
    val status: PendingSendStatus,
    val draftPlace: PlaceRef? = null,
    val draftModelId: String? = null,
    val draftEffort: Effort? = null,
    val draftApproval: Approval? = null,
)

/**
 * Pure list transitions for shell-owned pending and failed voice note and attached-file rows.
 */
object PendingSendList {
    /** The bytes that a base64 text stands for, without decoding it. */
    private fun Attachment.byteCount(): Long =
        dataBase64.length / 4L * 3L - dataBase64.takeLast(2).count { it == '=' }

    fun markFailed(
        items: List<PendingSend>,
        id: String,
        reason: String,
    ): List<PendingSend> = items.map { item ->
        if (item.id == id) item.copy(status = PendingSendStatus.Failed(reason)) else item
    }

    fun markInFlight(
        items: List<PendingSend>,
        id: String,
    ): List<PendingSend> = items.map { item ->
        if (item.id == id) item.copy(status = PendingSendStatus.InFlight) else item
    }

    fun withEncodedAttachments(
        items: List<PendingSend>,
        id: String,
        encoded: List<Attachment>,
    ): List<PendingSend> = items.map { item ->
        val payload = item.payload
        if (item.id == id && payload is PendingSendPayload.Files) {
            // A picture that was written anew has another name and size than the one picked.
            val files = payload.files.zip(encoded) { file, sent ->
                file.copy(name = sent.name, mimeType = sent.mimeType, sizeBytes = sent.byteCount())
            }
            item.copy(payload = payload.copy(files = files, encoded = encoded))
        } else {
            item
        }
    }

    /**
     * Removes the oldest in-flight voice note for [conversationId] matching [voiceSeconds] when
     * the core's real voice item arrives, so the real row replaces the pending row in one frame
     * with no double.
     */
    fun settleMatchingVoice(
        items: List<PendingSend>,
        conversationId: String,
        voiceSeconds: Int,
    ): Pair<List<PendingSend>, PendingSend?> {
        val target = VoiceTarget.Conversation(conversationId)
        val idx = items.indexOfFirst {
            it.target == target &&
                it.status == PendingSendStatus.InFlight &&
                it.payload is PendingSendPayload.Voice &&
                it.payload.seconds == voiceSeconds
        }.takeIf { it >= 0 } ?: items.indexOfFirst {
            it.target == target &&
                it.status == PendingSendStatus.InFlight &&
                it.payload is PendingSendPayload.Voice
        }
        if (idx < 0) return items to null
        val removed = items[idx]
        val next = items.toMutableList().apply { removeAt(idx) }
        return next to removed
    }

    /**
     * Removes the oldest in-flight file message for [conversationId] matching [fileNames] when
     * the core's real user item with files arrives, replacing the pending row in the same frame.
     */
    fun settleMatchingFiles(
        items: List<PendingSend>,
        conversationId: String,
        fileNames: List<String>,
    ): Pair<List<PendingSend>, PendingSend?> {
        val target = VoiceTarget.Conversation(conversationId)
        val idx = items.indexOfFirst {
            it.target == target &&
                it.status == PendingSendStatus.InFlight &&
                it.payload is PendingSendPayload.Files &&
                it.payload.files.map { f -> f.name } == fileNames
        }.takeIf { it >= 0 } ?: items.indexOfFirst {
            it.target == target &&
                it.status == PendingSendStatus.InFlight &&
                it.payload is PendingSendPayload.Files
        }
        if (idx < 0) return items to null
        val removed = items[idx]
        val next = items.toMutableList().apply { removeAt(idx) }
        return next to removed
    }

    fun removeById(
        items: List<PendingSend>,
        id: String,
    ): Pair<List<PendingSend>, PendingSend?> {
        val idx = items.indexOfFirst { it.id == id }
        if (idx < 0) return items to null
        val removed = items[idx]
        val next = items.toMutableList().apply { removeAt(idx) }
        return next to removed
    }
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

    val reachedLimit: Boolean
        get() = elapsedMs >= VoiceNoteDefaults.MAX_DURATION_MS
}

object VoiceRecordingMath {
    private const val MAX_AMPLITUDE = 32767f

    /**
     * The height of a bar, 0 to 1, for a peak of `MediaRecorder.maxAmplitude`. The square root
     * keeps room noise low and still, and spreads speech over the height, without a guess about
     * the gain of a phone's microphone. A decibel scale drew soft and loud speech almost alike.
     */
    fun normalizeAmplitude(maxAmplitude: Int): Float =
        sqrt((maxAmplitude / MAX_AMPLITUDE).coerceIn(0f, 1f))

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

    /** The level from the last [pollAmplitude] is now in the screen state. */
    fun onLevelShown() {}

    /** What this recording measured, still readable after it ends. */
    fun stats(): RecordingStats? = null
}

fun interface VoiceRecorderFactory {
    fun start(): VoiceRecorderSession
}

sealed interface VoiceStartResult {
    data object Started : VoiceStartResult
    data class Failed(val message: String) : VoiceStartResult
}

sealed interface VoiceTakeForSendResult {
    data class Ready(
        val voiceNote: VoiceNote,
        val recordedFile: RecordedVoiceFile,
        val seconds: Int,
        val target: VoiceTarget,
    ) : VoiceTakeForSendResult

    data class Failed(val message: String) : VoiceTakeForSendResult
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

    private var lastSession: VoiceRecorderSession? = null

    val lastRecording: RecordingStats?
        get() = lastSession?.stats()

    fun hasRecordedFile(): Boolean = recordedFile != null

    fun start(target: VoiceTarget): VoiceStartResult {
        discard()
        val session = try {
            recorderFactory.start()
        } catch (e: Throwable) {
            return VoiceStartResult.Failed(e.message?.takeIf { it.isNotBlank() } ?: "Could not start recording.")
        }
        activeSession = session
        lastSession = session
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
     * Returns the live [VoiceRecorderSession] while recording so callers can poll amplitude off
     * the main thread and feed the result back via [recordSample].
     */
    fun activeSessionForPoll(): VoiceRecorderSession? {
        val current = state ?: return null
        if (current.phase != VoiceRecordingPhase.RECORDING) return null
        return activeSession
    }

    /**
     * Advances the timer and waveform by one already-sampled [level] (in `0f..1f`). Returns true
     * while recording should keep ticking, or false once stopped or cleared.
     */
    fun recordSample(level: Float): Boolean {
        val current = state ?: return false
        val session = activeSession ?: return false
        if (current.phase != VoiceRecordingPhase.RECORDING) return false

        val rawElapsed = (clockMs() - startedAtMs).coerceAtLeast(0L)
        val nextLevels = VoiceRecordingMath.appendLevel(current.levels, level)
        session.onLevelShown()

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
     * Advances the timer and waveform by one sample. Returns true while recording should keep
     * ticking, or false once stopped or cleared.
     */
    fun tick(): Boolean {
        val session = activeSessionForPoll() ?: return false
        val level = try {
            session.pollAmplitude()
        } catch (_: Throwable) {
            0f
        }
        return recordSample(level)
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

    /**
     * Stops any active recording, encodes it into a [VoiceNote], transfers ownership of the
     * [RecordedVoiceFile] to the caller, and immediately clears the composer recording state.
     */
    fun takeForSend(): VoiceTakeForSendResult {
        val current = state ?: return VoiceTakeForSendResult.Failed("No recording to send.")

        var finalElapsedMs = current.elapsedMs
        val file = if (current.phase == VoiceRecordingPhase.RECORDING) {
            val session = activeSession
            if (session == null) {
                state = null
                return VoiceTakeForSendResult.Failed("No active recording.")
            }
            finalElapsedMs = (clockMs() - startedAtMs).coerceIn(0L, VoiceNoteDefaults.MAX_DURATION_MS)
            try {
                val stopped = session.stop()
                activeSession = null
                if (stopped.isEmpty()) {
                    stopped.delete()
                    state = null
                    return VoiceTakeForSendResult.Failed("Recording was too short.")
                }
                stopped
            } catch (e: Throwable) {
                try {
                    session.cancel()
                } catch (_: Throwable) {
                }
                activeSession = null
                state = null
                val msg = e.message?.takeIf { it.isNotBlank() } ?: "Recording was too short."
                return VoiceTakeForSendResult.Failed(msg)
            }
        } else {
            val existing = recordedFile
            recordedFile = null
            existing ?: run {
                state = null
                return VoiceTakeForSendResult.Failed("Recording is no longer available.")
            }
        }

        val encoded = try {
            file.encodeBase64()
        } catch (_: Throwable) {
            file.delete()
            state = null
            return VoiceTakeForSendResult.Failed("Could not read the recording.")
        }
        if (encoded.isEmpty()) {
            file.delete()
            state = null
            return VoiceTakeForSendResult.Failed("Recording was empty.")
        }

        val durationSeconds = ((finalElapsedMs / 1000L).toInt())
            .coerceIn(1, VoiceNoteDefaults.MAX_DURATION_SECONDS)
        state = null
        recordedFile = null
        activeSession = null
        return VoiceTakeForSendResult.Ready(
            voiceNote = VoiceNote(
                audioBase64 = encoded,
                mimeType = file.mimeType,
                seconds = durationSeconds.toUInt(),
            ),
            recordedFile = file,
            seconds = durationSeconds,
            target = current.target,
        )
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

/**
 * Records from the microphone signal ([MicRecorderSession]). `MediaRecorder` records the note on a
 * phone where that cannot start.
 */
class AndroidVoiceRecorderFactory internal constructor(
    context: Context,
    openMicrophone: () -> AudioRecord,
) : VoiceRecorderFactory {
    constructor(context: Context) : this(context, ::openMicrophone)

    private val appContext = context.applicationContext
    private val recorders = FallbackVoiceRecorderFactory(
        primary = { MicRecorderSession.start(newNoteFile(), openMicrophone) },
        fallback = { startMediaRecorder(newNoteFile()) },
    )

    override fun start(): VoiceRecorderSession = recorders.start()

    private fun newNoteFile(): File {
        val dir = voiceNotesDir(appContext)
        if (!dir.exists()) {
            dir.mkdirs()
        }
        return File(dir, "voice_${System.currentTimeMillis()}_${UUID.randomUUID()}.m4a")
    }

    private fun startMediaRecorder(outputFile: File): VoiceRecorderSession {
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
            // Prime MediaRecorder's internal max-amplitude tracker (first call always returns 0).
            try {
                recorder.maxAmplitude
            } catch (_: Throwable) {
            }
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
    private val lock = Any()
    private var released = false
    private val meter = LevelMeter(RecorderKind.FALLBACK)

    override fun pollAmplitude(): Float {
        val raw = synchronized(lock) {
            if (released) return 0f
            try {
                recorder.maxAmplitude
            } catch (_: Throwable) {
                0
            }
        }
        meter.add(raw)
        return meter.take()
    }

    override fun onLevelShown() = meter.shown()

    override fun stats(): RecordingStats = meter.stats()

    override fun stop(): RecordedVoiceFile = synchronized(lock) {
        if (released) {
            throw VoiceRecorderException("Recording already stopped.")
        }
        released = true
        return@synchronized try {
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
        synchronized(lock) {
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
}
