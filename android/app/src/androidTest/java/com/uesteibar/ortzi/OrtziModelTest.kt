package com.uesteibar.ortzi

import android.content.Context
import android.os.ParcelFileDescriptor
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isOff
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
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
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger

private const val FABLE = "anthropic/fable-5.2"
private const val OPUS = "anthropic/opus-5.6"
private const val HAIKU = "anthropic/haiku-5.5"
private const val SOL = "openai/gpt-6.2-sol"
private const val TERA = "openai/gpt-5.6-tera"
private const val GEMMA = "openrouter/gemma-4-27b"
private const val REFUSED = "openrouter/nova-lite-2"

/** The composer's name and the model and effort of its one sheet, against the fixture backend. */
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

    private fun exists(tag: String) = rule.shows(tag)

    private fun await(tag: String) = rule.awaitShown(tag)

    private fun awaitGone(tag: String) = rule.awaitNotShown(tag)

    private fun says(tag: String, label: String) =
        rule.onAllNodes(hasTestTag(tag) and hasText(label), useUnmergedTree = true)
            .fetchSemanticsNodes().isNotEmpty()

    /** What the composer's name says once it is open; a null [effort] is the name alone. */
    private fun awaitName(model: String, effort: String?) {
        rule.openComposer()
        rule.waitUntil(5_000) {
            says("composer_name_model", model) &&
                if (effort == null) !exists("composer_name_effort") else says("composer_name_effort", effort)
        }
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

    /** The model sheet, reached from the one sheet by "All models". */
    private fun openModels() = rule.openAllModels()

    /** Closes the model sheet, then the sheet under it. */
    private fun closeSheets() {
        Espresso.pressBack()
        awaitGone("model_sheet")
        await("controls_sheet")
        rule.closeControls()
    }

    /** A pick there returns to the one sheet, which he then closes. */
    private fun pick(modelId: String) {
        openModels()
        rule.onNodeWithTag("model_opt_$modelId").performClick()
        awaitGone("model_sheet")
        rule.closeControls()
    }

    /** The fixture gives most models every level, so a stop's place is the level's. */
    private fun stop(level: Effort) = Effort.entries.indexOf(level)

    private fun takeLevel(level: Effort) {
        rule.openControls()
        rule.takeStop(stop(level))
        rule.closeControls()
    }

    private fun sliderRange(): ProgressBarRangeInfo = rule.onNodeWithTag("controls_effort_slider")
        .fetchSemanticsNode().config[SemanticsProperties.ProgressBarRangeInfo]

    private fun recordEfforts(): List<Effort> {
        val sent = CopyOnWriteArrayList<Effort>()
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun setEffort(conversationId: String, effort: Effort) {
                        sent.add(effort)
                        delegate.setEffort(conversationId, effort)
                    }
                }
            }
        }
        return sent
    }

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
    fun theComposerNamesTheModelAndItsEffortInOneControl() {
        openSession()
        awaitName("Opus 5.6", "High")

        rule.onNodeWithTag("composer_name")
            .assertIsDisplayed()
            .assertContentDescriptionEquals("Model Opus 5.6, effort High, approvals Ask")
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)

        captureScreenshot("composer_name.png")
    }

    @Test
    fun theSheetShowsTheFirstThreeKeptModelsWithTheOneInUseChecked() {
        openSession()
        rule.openControls()

        for (id in listOf(FABLE, OPUS, SOL)) {
            rule.onNodeWithTag("controls_model_$id").assertIsDisplayed().assertHeightIsAtLeast(48.dp)
        }
        for (id in listOf(TERA, GEMMA)) {
            rule.onAllNodes(hasTestTag("controls_model_$id")).assertCountEquals(0)
        }
        rule.onNodeWithTag("controls_model_$OPUS").assertIsSelected()
        rule.onNodeWithTag("controls_effort_value", useUnmergedTree = true).assertTextEquals("High")
        captureScreenshot("controls_sheet.png")
    }

    @Test
    fun theModelInUseStandsInTheSheetWhenItIsNotAmongTheFirstThree() {
        openSession()
        pick(GEMMA)

        rule.openControls()

        for (id in listOf(FABLE, OPUS, SOL, GEMMA)) {
            rule.onNodeWithTag("controls_model_$id").performScrollTo().assertIsDisplayed()
        }
        rule.onNodeWithTag("controls_model_$GEMMA").assertIsSelected()
    }

    @Test
    fun aTapOnAModelOfTheSheetUsesItAndTheEffortFollows() {
        openSession()
        rule.openControls()

        rule.onNodeWithTag("controls_model_$FABLE").performClick()

        rule.waitUntil(5_000) { rule.sliderLevel() == "X-high" }
        rule.onNodeWithTag("controls_model_$FABLE").assertIsSelected()
        rule.closeControls()
        awaitName("Fable 5.2", "X-high")
    }

    @Test
    fun allModelsAndBackReturnsToTheSheet() {
        openSession()
        openModels()

        // The model sheet lists the kept models with the level that each remembers.
        for (id in listOf(FABLE, OPUS, SOL, TERA, GEMMA)) {
            rule.onNodeWithTag("model_opt_$id").assertIsDisplayed()
        }
        rule.onAllNodes(hasTestTag("model_opt_$HAIKU")).assertCountEquals(0)
        rule.onNodeWithTag("model_opt_$OPUS").assertIsSelected()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("X-high")
        rule.onNodeWithTag("model_search_input").assertIsNotFocused()
        captureScreenshot("model_sheet.png")

        Espresso.pressBack()
        awaitGone("model_sheet")
        await("controls_sheet")

        rule.onNodeWithTag("controls_all_models").performScrollTo().performClick()
        await("model_sheet")
        rule.onNodeWithTag("model_opt_$TERA").performClick()
        awaitGone("model_sheet")

        await("controls_sheet")
        rule.onNodeWithTag("controls_model_$TERA").assertIsSelected()
    }

    private fun openById(conversationId: String) {
        await("home_list")
        onMain { appState().openConversation(conversationId) }
        await("chat_screen")
    }

    @Test
    fun theGatewaysQuestionOnAModelAndATurnThatAnotherModelTookAreSaidInTheGreyLine() {
        openById("s_disk")
        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal").assertTextContains("could not respond", substring = true)
        Espresso.pressBack()
        awaitGone("chat_screen")

        openById("s_docker")
        await("composer_model_question")
        val button = rule.onNodeWithTag("composer_model_confirm").getUnclippedBoundsInRoot()
        assertTrue("the target is under 48 dp", button.bottom - button.top >= 48.dp)

        rule.onNodeWithTag("composer_model_confirm").performClick()

        awaitGone("composer_model_question")
        awaitName("GPT-6.2 Sol", "High")
    }

    @Test
    fun theEffortFollowsTheModelAndAModelWithNoLevelsHasNoEffortSection() {
        openSession()

        pick(FABLE)
        awaitName("Fable 5.2", "X-high")

        pick(GEMMA)
        awaitName("Gemma 4 27B", null)
        rule.openControls()
        rule.onAllNodes(hasTestTag("controls_effort_label"), useUnmergedTree = true).assertCountEquals(0)
        rule.onAllNodes(hasTestTag("controls_effort_slider")).assertCountEquals(0)
        rule.closeControls()

        pick(TERA)
        awaitName("GPT-5.6 Tera", "High")
    }

    @Test
    fun aModelWithTwoLevelsHasTwoStops() {
        openSession()
        pick(TERA)
        awaitName("GPT-5.6 Tera", "High")

        rule.openControls()

        assertEquals(ProgressBarRangeInfo(1f, 0f..1f, 0), sliderRange())
        assertEquals("High", rule.sliderLevel())
    }

    @Test
    fun aModelWithOneLevelHasTheLabelAndNoSlider() {
        changeModels { if (it.id == OPUS) it.copy(efforts = listOf(Effort.HIGH)) else it }
        openSession()

        rule.openControls()

        rule.onNodeWithTag("controls_effort_value", useUnmergedTree = true).assertTextEquals("High")
        rule.onAllNodes(hasTestTag("controls_effort_slider")).assertCountEquals(0)
    }

    @Test
    fun theStopsAreTheModelsLevelsInTheCoresOrder() {
        val sent = recordEfforts()
        openSession()
        rule.openControls()
        assertEquals("a level has no stop", Effort.entries.size - 1, sliderRange().range.endInclusive.toInt())

        val others = Effort.entries.filter { it != Effort.HIGH }
        for (level in others) {
            rule.takeStop(stop(level))
            rule.waitUntil(5_000) { rule.sliderLevel() == Formatting.effortLabel(level) }
        }

        assertEquals(others, sent.toList())
    }

    @Test
    fun aDragOfTheSliderSendsOneChangeWhenTheFingerLifts() {
        val sent = recordEfforts()
        openSession()
        rule.openControls()
        val slider = rule.onNodeWithTag("controls_effort_slider").performScrollTo()

        slider.performTouchInput {
            down(center)
            moveTo(centerLeft)
        }
        rule.waitUntil(5_000) { rule.sliderLevel() == Formatting.effortLabel(Effort.NONE) }
        slider.performTouchInput { moveTo(center) }
        slider.performTouchInput { moveTo(centerRight) }
        rule.waitUntil(5_000) { rule.sliderLevel() == "Persistent" }
        rule.onNodeWithTag("controls_effort_value", useUnmergedTree = true).assertTextEquals("Persistent")
        assertEquals("sent while the finger was down", emptyList<Effort>(), sent.toList())

        slider.performTouchInput { up() }

        rule.waitUntil(5_000) { sent.isNotEmpty() }
        rule.waitForIdle()
        assertEquals(listOf(Effort.PERSISTENT), sent.toList())
        assertEquals("Persistent", rule.sliderLevel())
    }

    @Test
    fun aDragThatEndsOnTheLevelInUseSendsNothing() {
        val sent = recordEfforts()
        openSession()
        rule.openControls()
        rule.takeStop(0)
        rule.waitUntil(5_000) { rule.sliderLevel() == Formatting.effortLabel(Effort.NONE) }

        rule.onNodeWithTag("controls_effort_slider").performScrollTo().performTouchInput {
            down(centerLeft)
            moveTo(centerRight)
            moveTo(centerLeft)
            up()
        }
        rule.waitForIdle()

        assertEquals(listOf(Effort.NONE), sent.toList())
    }

    @Test
    fun aLevelTakenIsOnTheNameAndOnThatModelsRow() {
        openSession()
        pick(FABLE)
        awaitName("Fable 5.2", "X-high")

        takeLevel(Effort.MAX)
        awaitName("Fable 5.2", "Max")

        openModels()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("Max")
        closeSheets()

        // Another model brings the name to a level that it has, and back again.
        pick(TERA)
        awaitName("GPT-5.6 Tera", "High")
        pick(FABLE)
        awaitName("Fable 5.2", "Max")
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
        closeSheets()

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
        rule.closeControls()
        awaitName("Haiku 5.5", "High")

        openModels()
        rule.onNodeWithTag("model_search_input").performTextInput("nonexistentmodel")
        await("model_no_match")
        rule.onNodeWithText("No model matches “nonexistentmodel”").assertIsDisplayed()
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

        // A model picked from search is on the draft's short list, as the one in use.
        openModels()
        rule.onNodeWithTag("model_search_input").performTextInput("haiku")
        await("model_match_$HAIKU")
        rule.onNodeWithTag("model_match_$HAIKU").performClick()
        awaitGone("model_sheet")
        rule.closeControls()
        awaitName("Haiku 5.5", "High")
        openModels()
        rule.onNodeWithTag("model_list").performScrollToNode(hasTestTag("model_opt_$HAIKU"))
        rule.onNodeWithTag("model_opt_$HAIKU").assertIsSelected()
        closeSheets()

        pick(FABLE)
        awaitName("Fable 5.2", "X-high")
        takeLevel(Effort.MAX)
        awaitName("Fable 5.2", "Max")
        openModels()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("Max")
        closeSheets()

        rule.onNodeWithTag("composer_input").performTextInput("Draft the release notes")
        rule.onNodeWithTag("composer_action").performClick()
        await("chat_screen")
        awaitName("Fable 5.2", "Max")
        assertEquals(0, gatewayCalls.get())
    }

    @Test
    fun aRefusedLevelIsSaidAndTheSliderGoesBackToTheOneInUse() {
        val refused = "This model does not have that level"
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun setEffort(conversationId: String, effort: Effort) {
                        throw OrtziException.Refused(refused)
                    }
                }
            }
        }
        openSession()
        rule.openControls()

        rule.takeStop(stop(Effort.MAX))

        await("controls_refusal")
        rule.onNodeWithTag("controls_refusal", useUnmergedTree = true).assertTextContains(refused)
        rule.waitUntil(5_000) { rule.sliderLevel() == "High" }
        rule.closeControls()
        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal", useUnmergedTree = true).assertTextContains(refused)
        awaitName("Opus 5.6", "High")
    }

    @Test
    fun aLongModelNameIsCutAndTheEffortStaysWhole() {
        openSession()
        awaitName("Opus 5.6", "High")
        val before = rule.onNodeWithTag("composer_name_effort", useUnmergedTree = true)
            .getUnclippedBoundsInRoot()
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
        awaitName(name, "High")

        val model = rule.onNodeWithTag("composer_name_model", useUnmergedTree = true)
            .getUnclippedBoundsInRoot()
        val effort = rule.onNodeWithTag("composer_name_effort", useUnmergedTree = true)
            .assertIsDisplayed().getUnclippedBoundsInRoot()
        val control = rule.onNodeWithTag("composer_name").getUnclippedBoundsInRoot()
        val mic = rule.onNodeWithTag("composer_mic").assertIsDisplayed().getUnclippedBoundsInRoot()
        assertTrue("the model and the effort overlap", model.right <= effort.left)
        assertTrue("the effort leaves the name", effort.right <= control.right)
        assertTrue("the name overlaps the microphone", control.right <= mic.left)
        assertTrue("the microphone is squeezed", (mic.right - mic.left).value >= 47.4f)
        assertEquals(
            "the effort is squeezed",
            (before.right - before.left).value,
            (effort.right - effort.left).value,
            0.6f,
        )

        captureScreenshot("composer_long_name.png")

        rule.onNodeWithContentDescription("Attach a file").assertIsDisplayed()

        // Typed text brings Send: it keeps its size, and the name stays one line that can be tapped.
        rule.onNodeWithTag("composer_input").performTextInput("Hello")
        Espresso.closeSoftKeyboard()
        rule.waitForIdle()
        assertFullTarget("Send", rule.onNodeWithTag("composer_action"))
        val typed = rule.onNodeWithTag("composer_name").assertIsDisplayed().getUnclippedBoundsInRoot()
        assertTrue("the name is under 48 dp wide", (typed.right - typed.left).value >= 47.9f)
        assertTrue("the name takes a second line", (typed.bottom - typed.top).value <= 52.1f)
        rule.onNodeWithTag("composer_name_effort", useUnmergedTree = true).assertIsDisplayed()

        // While a turn runs the microphone and Stop keep their size beside the same name.
        rule.onNodeWithTag("composer_input").performTextClearance()
        onMain {
            val state = appState()
            val conversation = checkNotNull(state.conversation)
            state.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conversation.id,
                        revision = conversation.revision + 1UL,
                        change = Change.ComposerChanged(conversation.composer.copy(turnRunning = true)),
                    ),
                ),
            )
        }
        rule.waitForIdle()
        assertFullTarget("the microphone", rule.onNodeWithTag("composer_mic"))
        assertFullTarget("Stop", rule.onNodeWithContentDescription("Stop the turn"))
    }

    private fun assertFullTarget(what: String, node: SemanticsNodeInteraction) {
        val bounds = node.assertIsDisplayed().getUnclippedBoundsInRoot()
        assertTrue("$what is under 48 dp wide", (bounds.right - bounds.left).value >= 47.9f)
        assertTrue("$what is under 48 dp high", (bounds.bottom - bounds.top).value >= 47.9f)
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
        rule.closeControls()

        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal", useUnmergedTree = true).assertTextContains(said)
        awaitName("Opus 5.6", "High")
        openModels()
        rule.onNodeWithTag("model_refusal").assertTextContains(said)
        closeSheets()

        takeLevel(Effort.LOW)
        awaitGone("composer_model_refusal")
    }
}
