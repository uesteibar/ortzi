package com.uesteibar.ortzi

/** A microphone that is open and capturing. */
internal interface MicrophoneInput {
    val bufferFrames: Int

    /** Waits for the next samples. Zero or less means that the read failed. */
    fun read(into: ShortArray): Int

    /** What is captured already, without waiting. */
    fun readBuffered(into: ShortArray): Int

    fun stop()

    fun close()
}

/**
 * A live microphone has a noise floor. One that gives nothing but zeros for this long is taken to be
 * stuck, and each opening that brings nothing doubles the wait, up to the longest.
 */
private const val DEAD_AFTER_SAMPLES = VoiceNoteDefaults.SAMPLE_RATE_HZ * 3 / 2
private const val LONGEST_DEAD_AFTER_SAMPLES = VoiceNoteDefaults.SAMPLE_RATE_HZ * 8

/**
 * The microphone as one stream. An input can stop giving sound while it stays open: its reads fail,
 * or it hands out zeros from then on. Only closing it and opening it again brings the sound back.
 */
internal class ReopeningMicrophone(
    private val open: () -> MicrophoneInput,
    /** Gives the system time to let go of an input before the next one is opened. */
    private val pause: () -> Unit,
    private val onReopen: (why: String) -> Unit = {},
) {
    @Volatile private var input: MicrophoneInput? = null
    private var gaveSamples = false
    private var zeros = 0
    private var deadAfter = DEAD_AFTER_SAMPLES

    val bufferFrames: Int get() = input?.bufferFrames ?: 0

    /**
     * The next samples, or 0 while there are none. Throws only when the first ones never come, so that
     * another recorder can take over.
     */
    fun read(into: ShortArray): Int {
        val current = input ?: openOrWait() ?: return 0
        val count = current.read(into)
        if (count <= 0) {
            check(gaveSamples) { "The microphone read failed: $count" }
            drop("the read failed with $count")
            return 0
        }
        gaveSamples = true
        if (peakOf(into, count) > 0) {
            zeros = 0
            deadAfter = DEAD_AFTER_SAMPLES
            return count
        }
        zeros += count
        if (zeros >= deadAfter) {
            drop("nothing but zeros for $zeros samples")
            deadAfter = minOf(deadAfter * 2, LONGEST_DEAD_AFTER_SAMPLES)
        }
        return count
    }

    fun readBuffered(into: ShortArray): Int = input?.readBuffered(into) ?: 0

    /** May be called from another thread, to end a read that does not return. */
    fun stop() {
        input?.stop()
    }

    fun close() {
        input?.close()
        input = null
    }

    private fun openOrWait(): MicrophoneInput? =
        try {
            open().also { input = it }
        } catch (failure: Exception) {
            if (!gaveSamples) throw failure
            pause()
            null
        }

    private fun drop(why: String) {
        onReopen(why)
        zeros = 0
        close()
        pause()
    }
}
