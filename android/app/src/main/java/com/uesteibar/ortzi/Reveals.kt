package com.uesteibar.ortzi

import uniffi.ortzi_core.Change
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part

/**
 * How a reply that comes in shows (docs/decisions/stream-pace.md), as on the Mac. Text shows at a
 * steady pace, at least [PACE] characters a second and fast enough to end [MOST_MS] after it came.
 * What showed in the last [EDGE_MS] is still on its way to full ink.
 */
private const val PACE = 240.0
private const val MOST_MS = 2000.0
private const val EDGE_MS = 240L

/** From [start] the shown point goes from [at] to [target], [rate] characters a second. */
private class Run(val start: Long, val at: Double, val rate: Double, val target: Int) {
    fun passed(now: Long): Double = (at + (now - start) * rate / 1000).coerceIn(at, maxOf(at, target.toDouble()))
}

/** Of a reply's words: [shown] of them are on screen, and from [solid] on they are on the soft edge. */
internal data class Reveal(val shown: Int, val solid: Int)

/** The words of a reply: the markdown of its text, without the names of its files. */
private fun wordsOf(body: ItemBody.Reply): String = if (body.parts.isEmpty()) {
    body.markdown
} else {
    body.parts.filterIsInstance<Part.Markdown>().joinToString("\n\n") { it.text }
}

/** The end of the word that holds [at]: half a word never shows. */
private fun wordEnd(text: String, at: Int): Int {
    var end = at.coerceAtMost(text.length)
    while (end < text.length && !text[end].isWhitespace()) end++
    return end
}

/** The replies that are coming in. [now] is a clock in milliseconds that only goes on. */
internal class Reveals(private val now: () -> Long = { System.nanoTime() / 1_000_000 }) {
    private val runs = mutableMapOf<String, ArrayDeque<Run>>()

    /** A reply that does not stream when it is first heard of is history: it shows at once. */
    fun heard(item: Item) {
        val body = item.body as? ItemBody.Reply ?: return
        val held = runs[item.id]
        if (held == null && !body.streaming) return
        val target = wordsOf(body).length
        val last = held?.last()
        if (last?.target == target) return
        val time = now()
        val at = last?.let { minOf(it.passed(time), target.toDouble()) } ?: 0.0
        val rate = maxOf(PACE, (target - at) * 1000 / MOST_MS)
        val list = held ?: ArrayDeque<Run>().also { runs[item.id] = it }
        // The edge looks back [EDGE_MS]: older runs than that are done with.
        while (list.size > 1 && list[1].start <= time - EDGE_MS) list.removeFirst()
        list.addLast(Run(time, at, rate, target))
    }

    /** Each added or replaced item on its own: one frame can bring a reply and end it. */
    fun heard(change: Change) {
        when (change) {
            is Change.ItemAdded -> heard(change.item)
            is Change.ItemReplaced -> heard(change.item)
            else -> {}
        }
    }

    /** What of [item] shows now, or null when all of it shows. [still] is reduced motion. */
    fun at(item: Item, still: Boolean): Reveal? {
        val list = runs[item.id] ?: return null
        val body = item.body as? ItemBody.Reply
        if (still || body == null) return null
        val text = wordsOf(body)
        val time = now()
        val shown = wordEnd(text, shownAt(list, time))
        val solid = minOf(shown, shownAt(list, time - EDGE_MS))
        return if (solid < text.length) Reveal(shown, solid) else null
    }

    fun clear() = runs.clear()

    private fun shownAt(list: List<Run>, time: Long): Int =
        (list.lastOrNull { it.start <= time } ?: list.first()).passed(time).toInt()
}
