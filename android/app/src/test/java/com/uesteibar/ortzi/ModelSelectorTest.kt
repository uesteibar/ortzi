package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.Place

class ModelSelectorTest {
    private fun option(id: String, efforts: List<Effort>, start: Effort?) = ModelOption(
        id = id,
        name = "Small",
        provider = "Maker",
        kept = true,
        efforts = efforts,
        lastEffort = null,
        startEffort = start,
        price = null,
    )

    private val usual = Draft(
        place = Place(
            botId = "alpha",
            botName = "alpha",
            face = Face(FaceShape.CIRCLE, "#7a5af5", emptyList(), null),
            projectId = null,
            projectName = null,
            label = "alpha",
        ),
        composer = Composer(modelId = "maker/usual", modelName = "Usual", effort = Effort.MEDIUM, turnRunning = false),
    )

    @Test
    fun theChipNamesAnEffortOnlyForAModelThatHasOne() {
        val large = option("maker/large", listOf(Effort.XHIGH), Effort.XHIGH)
        val plain = option("maker/plain", emptyList(), null)

        assertEquals("Large · X-high", ModelSelector.chipLabel("Large", Effort.XHIGH, large))
        assertEquals("Plain", ModelSelector.chipLabel("Plain", Effort.HIGH, plain))
        // Before the models are listed nothing says that it has none.
        assertEquals("Large · High", ModelSelector.chipLabel("Large", Effort.HIGH, null))
    }

    @Test
    fun aModelPickedInADraftStartsAtItsOwnEffortAndARefreshKeepsBoth() {
        val opened = ActiveDraft(draft = usual, modelId = "maker/usual", modelName = "Usual", effort = Effort.MEDIUM)

        val picked = DraftRefreshPolicy.pick(opened, option("maker/small", listOf(Effort.LOW), Effort.LOW))
        val refreshed = DraftRefreshPolicy.merge(picked, usual)

        assertEquals("maker/small", refreshed.modelId)
        assertEquals("Small", refreshed.modelName)
        assertEquals(Effort.LOW, refreshed.effort)
    }
}
