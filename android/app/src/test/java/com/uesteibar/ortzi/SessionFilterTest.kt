package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.ortzi_core.Archive
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Pin
import uniffi.ortzi_core.ProjectRow
import uniffi.ortzi_core.SessionRow

class SessionFilterTest {

    private fun project(name: String, vararg titles: String) = ProjectRow(
        id = name,
        name = name,
        count = titles.size.toUInt(),
        mark = Mark.NONE,
        sessions = titles.map { title ->
            SessionRow(
                conversationId = title,
                title = title,
                timeMs = 0L,
                mark = Mark.NONE,
                unread = false,
                archive = Archive(archived = false, allowed = true, reason = null),
                pin = Pin(pinned = false, allowed = true),
            )
        },
    )

    private val projects = listOf(
        project("Garden"),
        project("Home", "Gift ideas", "Paint for the hallway"),
        project("Recipes"),
        project("Paperwork", "Parking permit", "Garden waste permit"),
    )

    private fun found(query: String): List<Pair<String, List<String>>> =
        SessionFilter.apply(projects, query).map { it.name to it.sessions.map { row -> row.title } }

    @Test
    fun withoutAQuery_projectsWithSessionsComeFirst_inTheirOrder() {
        assertEquals(listOf("Home", "Paperwork", "Garden", "Recipes"), found(" ").map { it.first })
    }

    @Test
    fun aTitleThatMatches_leavesOnlyItsRows() {
        assertEquals(listOf("Paperwork" to listOf("Parking permit")), found(" PARKING "))
    }

    @Test
    fun aProjectThatMatches_showsAllItsSessions_alsoWhenItHasNone() {
        assertEquals(
            listOf("Paperwork" to listOf("Garden waste permit"), "Garden" to emptyList()),
            found("garden"),
        )
        assertEquals(
            listOf("Home" to listOf("Gift ideas", "Paint for the hallway")),
            found("home"),
        )
    }

    @Test
    fun nothingThatMatches_leavesNothing() {
        assertEquals(emptyList<Pair<String, List<String>>>(), found("zzz"))
    }
}
