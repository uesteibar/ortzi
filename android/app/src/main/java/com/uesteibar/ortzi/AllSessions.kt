package com.uesteibar.ortzi

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.ortzi_core.ProjectRow

/** The "See all" screen of one bot. It stays under a chat opened from it, so Back finds it as it was. */
class AllSessions(val botId: String) {
    val list = LazyListState()

    var filter: String by mutableStateOf("")
        private set

    fun updateFilter(value: String) {
        filter = value
        list.requestScrollToItem(0)
    }
}

object SessionFilter {
    /**
     * The projects of a bot as "See all" shows them: those with sessions first. A query keeps the
     * sessions whose title has it, and every session of a project whose name has it.
     */
    fun apply(projects: List<ProjectRow>, query: String): List<ProjectRow> {
        val wanted = query.trim()
        val (filled, empty) = projects.partition { it.sessions.isNotEmpty() }
        return (filled + empty).mapNotNull { project ->
            if (project.name.contains(wanted, ignoreCase = true)) return@mapNotNull project
            val matches = project.sessions.filter { it.title.contains(wanted, ignoreCase = true) }
            if (matches.isEmpty()) null else project.copy(sessions = matches)
        }
    }
}
