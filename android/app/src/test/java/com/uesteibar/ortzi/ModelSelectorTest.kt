package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.Confirm
import uniffi.ortzi_core.Draft
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.Place
import uniffi.ortzi_core.ProviderSign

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
        sign = ProviderSign(name = "Maker", mark = null, letter = "M"),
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
    fun anEffortStandsOnlyBesideAModelThatHasLevels() {
        val large = option("maker/large", listOf(Effort.XHIGH), Effort.XHIGH)
        val plain = option("maker/plain", emptyList(), null)

        assertEquals("X-high", ModelSelector.nameEffort(Effort.XHIGH, large))
        assertNull(ModelSelector.nameEffort(Effort.HIGH, plain))
        // Before the models are listed nothing says that it has none.
        assertEquals("High", ModelSelector.nameEffort(Effort.HIGH, null))
    }

    @Test
    fun aDraftsRowOfTheModelInUseShowsTheLevelThatTheDraftHolds() {
        val held = option("maker/large", listOf(Effort.HIGH, Effort.MAX), Effort.HIGH).copy(lastEffort = Effort.HIGH)
        val other = option("maker/other", listOf(Effort.LOW), Effort.LOW).copy(lastEffort = Effort.LOW)
        val unused = option("maker/unused", listOf(Effort.LOW), Effort.LOW)
        val plain = option("maker/plain", emptyList(), null)

        assertEquals(Effort.MAX, ModelSelector.rowEffort(held, held.id, Effort.MAX))
        assertEquals(Effort.LOW, ModelSelector.rowEffort(other, held.id, Effort.MAX))
        assertNull(ModelSelector.rowEffort(unused, held.id, Effort.MAX))
        assertNull(ModelSelector.rowEffort(plain, plain.id, Effort.MAX))
        // A conversation holds nothing of its own: the row says what the model remembers.
        assertEquals(Effort.HIGH, ModelSelector.rowEffort(held, held.id, null))
    }

    @Test
    fun theGreyLineSaysAChoiceNotTakenBeforeAFallbackAndNoFallbackUnderAQuestion() {
        val fell = usual.composer.copy(fallback = "Large could not respond. Usual answered.")
        val asked = fell.copy(confirm = Confirm(text = "Costs more.", modelId = "maker/large", effort = null))

        assertEquals("Large could not respond. Usual answered.", ComposerPolicy.greyLine(null, fell))
        assertEquals("Not taken.", ComposerPolicy.greyLine("Not taken.", fell))
        assertEquals(null, ComposerPolicy.greyLine(null, asked))
        assertEquals("Not taken.", ComposerPolicy.greyLine("Not taken.", asked))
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
