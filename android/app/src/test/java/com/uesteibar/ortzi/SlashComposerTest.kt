package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SlashComposerTest {

    private fun resolve(turnRunning: Boolean, waits: Boolean, hasAttachments: Boolean = false) =
        ComposerPolicy.resolve(
            botName = "Orbit",
            turnRunning = turnRunning,
            request = null,
            isEditingQueued = false,
            hasText = true,
            hasAttachments = hasAttachments,
            waits = waits,
        )

    @Test
    fun aSkillDuringATurnOffersOnlyTheQueue() {
        val ui = resolve(turnRunning = true, waits = true)

        assertTrue(ui.showQueueButton)
        assertFalse(ui.showActionButton)
    }

    @Test
    fun otherTextDuringATurnSteersAsBefore() {
        val ui = resolve(turnRunning = true, waits = false)

        assertEquals(ComposerActionMode.STEER, ui.mode)
        assertTrue(ui.showActionButton)
    }

    @Test
    fun withNoTurnASkillIsSentAtOnce() {
        val ui = resolve(turnRunning = false, waits = true)

        assertEquals(ComposerActionMode.SEND, ui.mode)
        assertTrue(ui.showActionButton)
        assertFalse(ui.showQueueButton)
    }

    @Test
    fun aSkillWithFilesKeepsTheOneButtonThatQueuesThem() {
        val ui = resolve(turnRunning = true, waits = true, hasAttachments = true)

        assertTrue(ui.showActionButton)
        assertFalse(ui.showQueueButton)
    }
}
