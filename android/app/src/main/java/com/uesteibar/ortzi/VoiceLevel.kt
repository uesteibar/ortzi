package com.uesteibar.ortzi

/** Which recorder ran. */
enum class RecorderKind(val label: String) {
    MICROPHONE("AudioRecord"),
    FALLBACK("MediaRecorder (fallback)"),
}

/** What one recording measured, in raw peaks (0..32767), and how much of it reached the screen. */
data class RecordingStats(
    val recorder: RecorderKind,
    val samples: Int,
    val lowestPeak: Int,
    val highestPeak: Int,
    val onScreen: Int,
    val reopened: Int = 0,
) {
    fun line(): String =
        "Last recording: ${recorder.label} · $samples samples · peak $lowestPeak–$highestPeak · $onScreen on screen" +
            if (reopened > 0) " · microphone reopened $reopened×" else ""
}

/**
 * Between the thread that measures and the screen that polls. The recorder adds the raw peak of
 * each stretch; a poll takes the loudest one since the last poll, so no peak is lost between them.
 */
class LevelMeter(private val recorder: RecorderKind) {
    private var waitingPeak = 0
    private var waiting = 0
    private var taken = 0
    private var lastPeak = 0
    private var ended = false
    private var samples = 0
    private var lowest = 0
    private var highest = 0
    private var onScreen = 0
    private var reopened = 0

    /** The microphone stopped giving sound and was opened again. */
    @Synchronized
    fun reopened() {
        reopened += 1
    }

    @Synchronized
    fun add(peak: Int) {
        lowest = if (samples == 0) peak else minOf(lowest, peak)
        highest = maxOf(highest, peak)
        samples += 1
        waiting += 1
        waitingPeak = maxOf(waitingPeak, peak)
    }

    /** The level (0..1) to draw now. */
    @Synchronized
    fun take(): Float {
        if (waiting > 0) {
            lastPeak = waitingPeak
        } else if (ended) {
            lastPeak = 0
        }
        taken = waiting
        waiting = 0
        waitingPeak = 0
        return VoiceRecordingMath.normalizeAmplitude(lastPeak)
    }

    /** What the last [take] covered is now in the screen state. */
    @Synchronized
    fun shown() {
        onScreen += taken
        taken = 0
    }

    /** No more stretches will come. */
    @Synchronized
    fun end() {
        ended = true
    }

    @Synchronized
    fun stats(): RecordingStats = RecordingStats(recorder, samples, lowest, highest, onScreen, reopened)
}

/** The largest swing from silence in the first [count] samples, 0..32767. */
internal fun peakOf(pcm: ShortArray, count: Int): Int {
    var peak = 0
    for (index in 0 until count) {
        peak = maxOf(peak, kotlin.math.abs(pcm[index].toInt()))
    }
    return minOf(peak, Short.MAX_VALUE.toInt())
}

/** A voice note is recorded by [fallback] when [primary] cannot start. */
class FallbackVoiceRecorderFactory(
    private val primary: VoiceRecorderFactory,
    private val fallback: VoiceRecorderFactory,
) : VoiceRecorderFactory {
    override fun start(): VoiceRecorderSession =
        try {
            primary.start()
        } catch (_: Exception) {
            fallback.start()
        }
}
