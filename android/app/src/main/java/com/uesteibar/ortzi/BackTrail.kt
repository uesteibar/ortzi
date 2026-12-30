package com.uesteibar.ortzi

/**
 * The chats under the screen that is on, the oldest first, for Back. Home is the root: going there
 * ends the trail. It is view state and lasts as long as the visit.
 */
object BackTrail {
    fun push(trail: List<String>, conversationId: String): List<String> =
        if (trail.lastOrNull() == conversationId) trail else trail + conversationId

    /** The nearest chat that he can be taken to, or null for Home, and what is under it. */
    fun pop(
        trail: List<String>,
        current: String?,
        exists: (String) -> Boolean,
    ): Pair<String?, List<String>> {
        val at = trail.indexOfLast { it != current && exists(it) }
        return if (at < 0) null to emptyList() else trail[at] to trail.take(at)
    }
}
