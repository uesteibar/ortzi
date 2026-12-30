package com.uesteibar.ortzi

import android.content.Context
import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isOff
import androidx.compose.ui.test.onChildren
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelList
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.OrtziException
import java.util.concurrent.atomic.AtomicInteger

private const val FABLE = "anthropic/fable-5.2"
private const val OPUS = "anthropic/opus-5.6"
private const val HAIKU = "anthropic/haiku-5.5"
private const val SOL = "openai/gpt-6.2-sol"
private const val TERA = "openai/gpt-5.6-tera"
private const val GEMMA = "openrouter/gemma-4-27b"
private const val REFUSED = "openrouter/nova-lite-2"

/** The model chip, the effort chip and their two sheets, against the fixture backend. */
@RunWith(AndroidJUnit4::class)
class OrtziModelTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun onMain(block: () -> Unit) {
        InstrumentationRegistry.getInstrumentation().runOnMainSync(block)
    }

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun exists(tag: String) =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    private fun await(tag: String) = rule.waitUntil(5_000) { exists(tag) }

    private fun awaitGone(tag: String) = rule.waitUntil(5_000) { !exists(tag) }

    private fun chipSays(tag: String, label: String) =
        rule.onAllNodes(hasTestTag(tag) and hasText(label)).fetchSemanticsNodes().isNotEmpty()

    /** What the two chips say; a null [effort] is no effort chip. */
    private fun awaitChips(model: String, effort: String?) = rule.waitUntil(5_000) {
        chipSays("model_chip", model) &&
            if (effort == null) !exists("effort_chip") else chipSays("effort_chip", effort)
    }

    private fun openSession() {
        await("home_list")
        if (!exists("session_s_mer378")) rule.onNodeWithTag("bot_toggle_orbit").performClick()
        await("session_s_mer378")
        rule.onNodeWithTag("session_s_mer378").performClick()
        await("chat_screen")
    }

    private fun openDraft() {
        await("home_list")
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        await("project_plus_orbit:p_meridian")
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        await("draft_screen")
        Espresso.closeSoftKeyboard()
    }

    private fun openModels() {
        rule.onNodeWithTag("model_chip").performClick()
        await("model_sheet")
    }

    private fun openEfforts() {
        rule.onNodeWithTag("effort_chip").performClick()
        await("effort_sheet")
    }

    private fun closeSheet(tag: String = "model_sheet") {
        Espresso.pressBack()
        awaitGone(tag)
    }

    private fun pick(modelId: String) {
        openModels()
        rule.onNodeWithTag("model_opt_$modelId").performClick()
        awaitGone("model_sheet")
    }

    private fun takeLevel(level: String) {
        openEfforts()
        rule.onNodeWithTag("effort_$level").performScrollTo().performClick()
        awaitGone("effort_sheet")
    }

    private fun levelRows() = rule.onNodeWithTag("effort_list").onChildren()

    /** The fixture's list, with [change] made to every model in it. */
    private fun changeModels(change: (ModelOption) -> ModelOption) = onMain {
        appState().wrapCoreForTest { delegate ->
            object : CoreClient by delegate {
                override fun models(
                    query: String,
                    botId: String?,
                    conversationId: String?,
                    all: Boolean,
                    inUse: String?,
                ): ModelList {
                    val list = delegate.models(query, botId, conversationId, all, inUse)
                    return list.copy(
                        groups = list.groups.map { group -> group.copy(models = group.models.map(change)) },
                        matches = list.matches.map(change),
                    )
                }
            }
        }
    }

    @Test
    fun theComposerHasAChipForTheModelAndOneForItsEffort() {
        openSession()
        awaitChips("Opus 5.6", "High")

        for ((tag, spoken) in listOf("model_chip" to "Model: Opus 5.6", "effort_chip" to "Effort: High")) {
            rule.onNodeWithTag(tag)
                .assertIsDisplayed()
                .assertContentDescriptionEquals(spoken)
                .assertWidthIsAtLeast(48.dp)
                .assertHeightIsAtLeast(48.dp)
        }

        captureScreenshot("composer_chips.png")
    }

    @Test
    fun theModelSheetListsTheKeptModelsWithTheLevelThatEachRemembersAndNoLevels() {
        openSession()
        openModels()

        for (id in listOf(FABLE, OPUS, SOL, TERA, GEMMA)) {
            rule.onNodeWithTag("model_opt_$id").assertIsDisplayed()
        }
        rule.onAllNodes(hasTestTag("model_opt_$HAIKU")).assertCountEquals(0)
        rule.onNodeWithTag("model_opt_$OPUS").assertIsSelected()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("X-high")
        rule.onAllNodes(hasTestTag("effort_high")).assertCountEquals(0)
        rule.onNodeWithTag("model_search_input").assertIsNotFocused()

        captureScreenshot("model_sheet.png")
    }

    private fun openById(conversationId: String) {
        await("home_list")
        onMain { appState().openConversation(conversationId) }
        await("chat_screen")
    }

    @Test
    fun theGatewaysQuestionOnAModelIsSaidAndUseItTakesTheModel() {
        openById("s_docker")
        await("composer_model_question")
        val button = rule.onNodeWithTag("composer_model_confirm").getUnclippedBoundsInRoot()
        assertTrue("the target is under 48 dp", button.bottom - button.top >= 48.dp)

        rule.onNodeWithTag("composer_model_confirm").performClick()

        awaitGone("composer_model_question")
        awaitChips("GPT-6.2 Sol", "High")
    }

    @Test
    fun aTurnThatAnotherModelTookIsSaidInTheGreyLine() {
        openById("s_disk")

        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal").assertTextContains("could not respond", substring = true)
    }

    @Test
    fun aTapOnAModelClosesTheSheetAndTheEffortChipFollowsTheModel() {
        openSession()

        pick(FABLE)
        awaitChips("Fable 5.2", "X-high")

        pick(GEMMA)
        awaitChips("Gemma 4 27B", null)

        pick(TERA)
        awaitChips("GPT-5.6 Tera", "High")
    }

    @Test
    fun aModelWithTwoLevelsHasTwoRows() {
        openSession()
        pick(TERA)
        awaitChips("GPT-5.6 Tera", "High")

        openEfforts()

        rule.onNodeWithTag("effort_title", useUnmergedTree = true)
            .assertTextContains("Effort · GPT-5.6 Tera")
        levelRows().assertCountEquals(2)
        rule.onNodeWithTag("effort_low").assertIsDisplayed()
        rule.onNodeWithTag("effort_high").assertIsDisplayed().assertIsSelected()

        captureScreenshot("effort_two.png")
    }

    /** No fixture model has every level. */
    @Test
    fun aModelWithNineLevelsHasNineRowsInTheCoresOrder() {
        val nine = Effort.entries.toList()
        changeModels { if (it.id == OPUS) it.copy(efforts = nine) else it }
        openSession()

        openEfforts()

        levelRows().assertCountEquals(nine.size)
        val tops = nine.map {
            rule.onNodeWithTag("effort_${it.name.lowercase()}").getUnclippedBoundsInRoot().top.value
        }
        assertEquals("rows are not in the core's order", tops.sorted(), tops)
        rule.onNodeWithTag("effort_high").assertIsSelected()
        captureScreenshot("effort_nine.png")
        rule.onNodeWithTag("effort_persistent").performScrollTo().assertIsDisplayed()
    }

    @Test
    fun aLevelTakenIsOnTheChipAndOnThatModelsRow() {
        openSession()
        pick(FABLE)
        awaitChips("Fable 5.2", "X-high")

        takeLevel("max")
        awaitChips("Fable 5.2", "Max")

        openModels()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("Max")
        closeSheet()

        // Another model brings the chip to a level that it has, and back again.
        pick(TERA)
        awaitChips("GPT-5.6 Tera", "High")
        pick(FABLE)
        awaitChips("Fable 5.2", "Max")
    }

    @Test
    fun aModelTakenOffTheListStaysOffAfterARestart() {
        openSession()
        openModels()
        rule.onNodeWithTag("model_opt_$GEMMA").assertIsDisplayed()

        rule.onNodeWithTag("model_edit_list").performClick()
        rule.onNodeWithTag("model_list").performScrollToNode(hasTestTag("model_edit_$GEMMA"))
        rule.onNodeWithTag("model_edit_$GEMMA").assertIsOn()
        rule.onNodeWithTag("model_list").performScrollToNode(hasTestTag("model_edit_$FABLE"))
        captureScreenshot("model_edit.png")
        rule.onNodeWithTag("model_list").performScrollToNode(hasTestTag("model_edit_$GEMMA"))
        rule.onNodeWithTag("model_edit_$GEMMA").performClick()

        val stored = rule.activity.getSharedPreferences(OrtziState.PREFS_NAME, Context.MODE_PRIVATE)
        rule.waitUntil(5_000) {
            stored.contains(OrtziState.KEY_DEMO_MODEL_PREFS) &&
                rule.onAllNodes(hasTestTag("model_edit_$GEMMA") and isOff()).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("model_edit_done").performClick()
        await("model_opt_$TERA")
        rule.onAllNodes(hasTestTag("model_opt_$GEMMA")).assertCountEquals(0)
        closeSheet()

        onMain { (rule.activity.application as OrtziApp).recreateStateForRestart() }
        rule.activityRule.scenario.recreate()

        openSession()
        openModels()
        rule.onNodeWithTag("model_opt_$TERA").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("model_opt_$GEMMA")).assertCountEquals(0)
    }

    @Test
    fun searchReachesAModelThatIsNotKept() {
        openSession()
        openModels()

        rule.onNodeWithTag("model_search_input").performTextInput("haiku")
        await("model_match_$HAIKU")
        rule.onNodeWithTag("model_match_$HAIKU").assertTextContains("Anthropic")
        rule.onNodeWithTag("model_match_$HAIKU").performClick()
        awaitGone("model_sheet")
        awaitChips("Haiku 5.5", "High")
    }

    @Test
    fun theChoiceOfADraftGoesWithTheNewSessionAndNotToTheGatewayBefore() {
        val gatewayCalls = AtomicInteger(0)
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun setModel(conversationId: String, modelId: String) {
                        gatewayCalls.incrementAndGet()
                        delegate.setModel(conversationId, modelId)
                    }

                    override fun setEffort(conversationId: String, effort: Effort) {
                        gatewayCalls.incrementAndGet()
                        delegate.setEffort(conversationId, effort)
                    }
                }
            }
        }
        openDraft()

        pick(FABLE)
        awaitChips("Fable 5.2", "X-high")
        takeLevel("max")
        awaitChips("Fable 5.2", "Max")

        rule.onNodeWithTag("composer_input").performTextInput("Draft the release notes")
        rule.onNodeWithTag("composer_action").performClick()
        await("chat_screen")
        awaitChips("Fable 5.2", "Max")
        assertEquals(0, gatewayCalls.get())
    }

    @Test
    fun aRefusalShowsOneLineAndTheChipKeepsTheOldValue() {
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun setEffort(conversationId: String, effort: Effort) {
                        throw OrtziException.Refused("This model does not have that level")
                    }
                }
            }
        }
        openSession()

        takeLevel("max")

        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal", useUnmergedTree = true)
            .assertTextContains("This model does not have that level")
        awaitChips("Opus 5.6", "High")
    }

    @Test
    fun aLongModelNameIsCutAndTheEffortChipStaysWhole() {
        openSession()
        awaitChips("Opus 5.6", "High")
        val before = rule.onNodeWithTag("effort_chip").getUnclippedBoundsInRoot()
        val name = "A model with a very long name that no composer of a phone can hold in one line"

        onMain {
            val state = appState()
            val conversation = checkNotNull(state.conversation)
            state.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conversation.id,
                        revision = conversation.revision + 1UL,
                        change = Change.ComposerChanged(
                            Composer(
                                modelId = name,
                                modelName = name,
                                effort = Effort.HIGH,
                                turnRunning = false,
                                approvals = conversation.composer.approvals,
                            ),
                        ),
                    ),
                ),
            )
        }
        awaitChips(name, "High")

        val model = rule.onNodeWithTag("model_chip").getUnclippedBoundsInRoot()
        val effort = rule.onNodeWithTag("effort_chip").assertIsDisplayed().getUnclippedBoundsInRoot()
        val composer = rule.onNodeWithTag("composer_box").getUnclippedBoundsInRoot()
        assertTrue("the chips overlap", model.right <= effort.left)
        val shield = rule.onNodeWithTag("approval_chip").assertIsDisplayed().getUnclippedBoundsInRoot()
        assertTrue("the shield overlaps the effort chip", effort.right <= shield.left)
        assertTrue("the shield leaves the composer", shield.right <= composer.right)
        assertTrue("the shield is squeezed", (shield.right - shield.left).value >= 47.4f)
        assertEquals(
            "the effort chip is squeezed",
            (before.right - before.left).value,
            (effort.right - effort.left).value,
            0.6f,
        )

        captureScreenshot("composer_long_name.png")
    }

    @Test
    fun aModelThatIsRefusedIsSaidWithTheReasonUntilHisNextChoice() {
        val said = "The gateway refused the model Nova Lite 2: model_unavailable."
        openSession()
        openModels()
        rule.onNodeWithTag("model_search_input").performTextInput("nova lite")
        await("model_match_$REFUSED")
        rule.onNodeWithTag("model_match_$REFUSED").performClick()
        awaitGone("model_sheet")

        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal", useUnmergedTree = true).assertTextContains(said)
        awaitChips("Opus 5.6", "High")
        openModels()
        rule.onNodeWithTag("model_refusal").assertTextContains(said)
        closeSheet()

        takeLevel("low")
        awaitGone("composer_model_refusal")
    }

    @Test
    fun theShortListOfADraftHoldsAModelPickedFromSearch() {
        openDraft()
        openModels()
        rule.onNodeWithTag("model_search_input").performTextInput("haiku")
        await("model_match_$HAIKU")
        rule.onNodeWithTag("model_match_$HAIKU").performClick()
        awaitGone("model_sheet")
        awaitChips("Haiku 5.5", "High")

        openModels()
        rule.onNodeWithTag("model_list").performScrollToNode(hasTestTag("model_opt_$HAIKU"))
        rule.onNodeWithTag("model_opt_$HAIKU").assertIsSelected()
    }

    @Test
    fun inADraftTheRowOfTheModelInUseShowsTheLevelOfTheDraft() {
        openDraft()
        pick(FABLE)
        awaitChips("Fable 5.2", "X-high")
        takeLevel("max")
        awaitChips("Fable 5.2", "Max")

        openModels()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("Max")
    }

    @Test
    fun anEmptyListSaysSoAndOffersToEditIt() {
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun models(
                        query: String,
                        botId: String?,
                        conversationId: String?,
                        all: Boolean,
                        inUse: String?,
                    ): ModelList {
                        val list = delegate.models(query, botId, conversationId, all, inUse)
                        return if (all) list else ModelList(emptyList(), emptyList(), list.efforts)
                    }
                }
            }
        }
        openSession()
        openModels()

        rule.onNodeWithTag("model_empty", useUnmergedTree = true).assertIsDisplayed()
        rule.onNodeWithTag("model_edit_list").assertIsDisplayed()
    }
}
