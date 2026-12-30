package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

private const val STRETCH = VoiceNoteDefaults.SAMPLE_RATE_HZ / 10
private const val VOICE = 9_000
private const val NOISE_FLOOR = 2
private const val ZEROS = 0
private const val FAILED = -6

class ReopeningMicrophoneTest {
    /** One input per opening. Each read gives a stretch of the next peak, and the last one goes on. */
    private class Fake(private val reads: List<Int>) : MicrophoneInput {
        private var next = 0
        var closed = false

        override val bufferFrames = VoiceNoteDefaults.SAMPLE_RATE_HZ

        override fun read(into: ShortArray): Int {
            val peak = reads[minOf(next++, reads.lastIndex)]
            if (peak < 0) return peak
            into.fill(peak.toShort())
            return into.size
        }

        override fun readBuffered(into: ShortArray) = 0

        override fun stop() = Unit

        override fun close() {
            closed = true
        }
    }

    private val opened = mutableListOf<Fake>()

    /** Opens the inputs in order; a null one cannot be opened. */
    private fun microphone(vararg inputs: List<Int>?): ReopeningMicrophone {
        var next = 0
        return ReopeningMicrophone(
            open = {
                val reads = checkNotNull(inputs[minOf(next++, inputs.lastIndex)]) { "busy" }
                Fake(reads).also { opened.add(it) }
            },
            pause = {},
        )
    }

    private fun ReopeningMicrophone.peaks(reads: Int): List<Int> {
        val stretch = ShortArray(STRETCH)
        return List(reads) {
            val count = read(stretch)
            peakOf(stretch.copyOf(), count)
        }
    }

    @Test
    fun aMicrophoneThatGivesOnlyZerosIsOpenedAgain() {
        val microphone = microphone(listOf(NOISE_FLOOR, ZEROS), listOf(VOICE))

        val peaks = microphone.peaks(30)

        assertEquals(2, opened.size)
        assertEquals(true, opened.first().closed)
        assertEquals(VOICE, peaks.last())
    }

    @Test
    fun aQuietRoomIsNotADeadMicrophone() {
        val quiet = List(100) { if (it % 10 == 0) NOISE_FLOOR else ZEROS }

        microphone(quiet).peaks(quiet.size)

        assertEquals(1, opened.size)
    }

    @Test
    fun aReadThatFailsAfterTheStartOpensTheMicrophoneAgain() {
        val microphone = microphone(listOf(VOICE, FAILED), listOf(VOICE))

        val peaks = microphone.peaks(3)

        assertEquals(listOf(VOICE, ZEROS, VOICE), peaks)
        assertEquals(2, opened.size)
    }

    @Test
    fun aMicrophoneThatNeverGivesASampleDoesNotStart() {
        assertThrows(Exception::class.java) { microphone(listOf(FAILED)).read(ShortArray(STRETCH)) }
        assertThrows(Exception::class.java) { microphone(null).read(ShortArray(STRETCH)) }
    }

    @Test
    fun aMicrophoneThatCannotBeOpenedAgainYetIsTriedAgain() {
        val microphone = microphone(listOf(VOICE, FAILED), null, null, listOf(VOICE))

        val peaks = microphone.peaks(6)

        assertEquals(VOICE, peaks.last())
    }

    @Test
    fun aMicrophoneThatStaysSilentIsOpenedLessAndLessOften() {
        val minuteOfReads = 600

        microphone(listOf(ZEROS)).peaks(minuteOfReads)

        // Every 1.5 s would be 40 openings; the wait doubles up to eight seconds.
        assertEquals(10, opened.size)
    }
}
