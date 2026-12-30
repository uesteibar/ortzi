package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.ortzi_core.Approval
import uniffi.ortzi_core.Approvals
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.Place

class DraftApprovalTest {

    private fun draft(approvals: Approvals?, botId: String = "orbit") = Draft(
        place = Place(
            botId = botId,
            botName = "Orbit",
            face = Face(FaceShape.CIRCLE, "#7a5af5", emptyList(), null),
            projectId = null,
            projectName = null,
            label = "Orbit",
        ),
        composer = Composer(
            modelId = "maker/usual",
            modelName = "Usual",
            effort = Effort.MEDIUM,
            turnRunning = false,
            approvals = approvals,
        ),
    )

    private fun offered(current: Approval) =
        Approvals(title = "Approvals · this chat", current = current, rows = emptyList())

    private fun opened(approvals: Approvals?) =
        ActiveDraft(draft = draft(approvals), modelId = "maker/usual", modelName = "Usual", effort = Effort.MEDIUM)

    @Test
    fun anOffChoiceStaysWhenTheDraftIsAskedForAgain() {
        val picked = opened(offered(Approval.ASK)).approve(Approval.OFF)
        val refreshed = DraftRefreshPolicy.merge(picked, draft(offered(Approval.ASK)))

        assertEquals(Approval.OFF, refreshed.approvals?.current)
        assertEquals(Approval.OFF, refreshed.approval)
    }

    @Test
    fun anOffChoiceDoesNotGoAlongToAnotherBot() {
        val picked = opened(offered(Approval.ASK)).approve(Approval.OFF)
        val moved = DraftRefreshPolicy.merge(picked, draft(offered(Approval.ASK), botId = "juno"))

        assertNull(moved.approval)
        assertEquals(Approval.ASK, moved.approvals?.current)
    }

    @Test
    fun askIsNoChoiceOfItsOwnSoTheDraftFollowsTheBot() {
        val back = opened(offered(Approval.ASK)).approve(Approval.OFF).approve(Approval.ASK)
        val botNowOff = DraftRefreshPolicy.merge(back, draft(offered(Approval.OFF)))

        assertNull(botNowOff.approval)
        assertEquals(Approval.OFF, botNowOff.approvals?.current)
    }

    @Test
    fun nothingIsShownWhileTheCoreOffersNoValue() {
        val picked = opened(offered(Approval.ASK)).approve(Approval.OFF)

        assertNull(DraftRefreshPolicy.merge(picked, draft(null)).approvals)
    }
}
