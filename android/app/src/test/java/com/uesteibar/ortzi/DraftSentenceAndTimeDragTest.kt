package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ortzi_core.BotChatRow
import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Place
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.Places
import uniffi.ortzi_core.ProjectRow
import uniffi.ortzi_core.SessionCounts

class DraftSentenceAndTimeDragTest {

    private fun face() = Face(
        shape = FaceShape.CIRCLE,
        color = "#141414",
        paths = emptyList(),
        image = null,
    )

    private fun project(id: String, name: String) = ProjectRow(
        id = id,
        name = name,
        count = 0u,
        mark = Mark.NONE,
        sessions = emptyList(),
    )

    private fun bot(id: String, name: String, projects: List<ProjectRow>) = BotRow(
        id = id,
        name = name,
        face = face(),
        pinned = false,
        chat = BotChatRow(
            conversationId = "c_$id",
            preview = "",
            timeMs = 0L,
            mark = Mark.NONE,
            unread = false,
        ),
        sessions = SessionCounts(0u, 0u, 0u),
        projects = projects,
    )

    @Test
    fun botChangeRule_keepsSameProjectName_otherwiseFallsToNoProject() {
        val targetWithMeridian = bot(
            id = "civic",
            name = "Civic",
            projects = listOf(project("p_civic_meridian", "Meridian"), project("p_harbour", "Harbour")),
        )
        val targetWithoutMeridian = bot(
            id = "juno",
            name = "Juno",
            projects = listOf(project("p_home", "Home")),
        )

        val kept = DraftPlacePolicy.resolvePlaceForBotChange("Meridian", targetWithMeridian)
        assertEquals(PlaceRef(botId = "civic", projectId = "p_civic_meridian"), kept)

        val fallen = DraftPlacePolicy.resolvePlaceForBotChange("Meridian", targetWithoutMeridian)
        assertEquals(PlaceRef(botId = "juno", projectId = null), fallen)

        val alreadyNone = DraftPlacePolicy.resolvePlaceForBotChange(null, targetWithMeridian)
        assertEquals(PlaceRef(botId = "civic", projectId = null), alreadyNone)
    }

    @Test
    fun draftPlacePolicy_labelsAndDefaultPlace() {
        assertEquals("no projects", DraftPlacePolicy.projectCountLabel(0))
        assertEquals("1 project", DraftPlacePolicy.projectCountLabel(1))
        assertEquals("4 projects", DraftPlacePolicy.projectCountLabel(4))

        assertEquals("Bot: Orbit. Change", DraftPlacePolicy.botAccessibilityLabel("Orbit"))
        assertEquals("Project: Meridian. Change", DraftPlacePolicy.projectAccessibilityLabel("Meridian"))
        assertEquals("Project: No project. Change", DraftPlacePolicy.projectAccessibilityLabel(null))

        val recent = Place(
            botId = "orbit",
            projectId = "p_meridian",
            botName = "Orbit",
            projectName = "Meridian",
            face = face(),
            label = "Orbit › Meridian",
        )
        val all = Place(
            botId = "juno",
            projectId = null,
            botName = "Juno",
            projectName = null,
            face = face(),
            label = "Juno",
        )
        assertEquals(
            PlaceRef("orbit", "p_meridian"),
            DraftPlacePolicy.defaultPlace(Places(listOf(recent), listOf(all)), null),
        )
        assertEquals(
            PlaceRef("juno", null),
            DraftPlacePolicy.defaultPlace(Places(emptyList(), listOf(all)), null),
        )
        assertNull(DraftPlacePolicy.defaultPlace(Places(emptyList(), emptyList()), null))
    }

    @Test
    fun timeDragMath_directionEdgeGuardAndBoundedResistance() {
        val edge = 24f
        assertTrue(TranscriptTimeDragMath.isInLeftEdgeGuard(10f, edge))
        assertTrue(TranscriptTimeDragMath.isInLeftEdgeGuard(24f, edge))
        assertFalse(TranscriptTimeDragMath.isInLeftEdgeGuard(40f, edge))

        val slop = 10f
        // Vertical scroll wins when |dy| >= |dx|
        assertTrue(TranscriptTimeDragMath.shouldYieldToVerticalScroll(dx = -12f, dy = 12f, slopPx = slop))
        assertTrue(TranscriptTimeDragMath.shouldYieldToVerticalScroll(dx = -5f, dy = -20f, slopPx = slop))
        assertFalse(TranscriptTimeDragMath.shouldStartLeftDrag(dx = -12f, dy = 14f, slopPx = slop))

        // Rightward drag never starts left time reveal
        assertFalse(TranscriptTimeDragMath.shouldStartLeftDrag(dx = 30f, dy = 0f, slopPx = slop))

        // Clearly leftward drag starts
        assertTrue(TranscriptTimeDragMath.shouldStartLeftDrag(dx = -20f, dy = 4f, slopPx = slop))

        // Smooth bounded resistance: never exceeds maxRevealPx
        val maxPx = 192f // e.g. 64dp at 3x density
        assertEquals(0f, TranscriptTimeDragMath.computeTranslationX(0f, maxPx), 0.001f)
        assertEquals(0f, TranscriptTimeDragMath.computeTranslationX(50f, maxPx), 0.001f)

        val smallPull = TranscriptTimeDragMath.computeTranslationX(-60f, maxPx)
        val mediumPull = TranscriptTimeDragMath.computeTranslationX(-180f, maxPx)
        val hugePull = TranscriptTimeDragMath.computeTranslationX(-10_000f, maxPx)

        assertTrue("Small pull should move left", smallPull < 0f)
        assertTrue("Medium pull should move further left than small", mediumPull < smallPull)
        assertTrue("Huge pull must not exceed -maxRevealPx", hugePull >= -maxPx - 0.001f && hugePull <= -maxPx + 1f)

        assertEquals(0f, TranscriptTimeDragMath.revealAlpha(0f, maxPx), 0.001f)
        assertTrue(TranscriptTimeDragMath.revealAlpha(smallPull, maxPx) in 0.1f..1f)
        assertEquals(1f, TranscriptTimeDragMath.revealAlpha(mediumPull, maxPx), 0.001f)
    }
}
