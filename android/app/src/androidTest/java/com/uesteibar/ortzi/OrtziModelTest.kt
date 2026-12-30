package com.uesteibar.ortzi

import android.content.Context
import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isOff
import androidx.compose.ui.test.isSelected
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

/** The model and effort selector, against the fixture backend. */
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

    private fun awaitChip(label: String) = rule.waitUntil(5_000) {
        rule.onAllNodes(hasTestTag("model_chip") and hasText(label)).fetchSemanticsNodes().isNotEmpty()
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

    private fun openSheet() {
        rule.onNodeWithTag("model_chip").performClick()
        await("model_sheet")
    }

    private fun closeSheet() {
        Espresso.pressBack()
        awaitGone("model_sheet")
    }

    private fun pick(modelId: String) {
        openSheet()
        rule.onNodeWithTag("model_opt_$modelId").performClick()
        awaitGone("model_sheet")
    }

    private fun tapLevel(level: String) {
        rule.onNodeWithTag("effort_$level").performScrollTo().performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("effort_$level") and isSelected()).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun theSheetListsTheKeptModelsWithTheLevelThatEachRemembers() {
        openSession()
        awaitChip("Opus 5.6 · High")
        openSheet()

        for (id in listOf(FABLE, OPUS, SOL, TERA, GEMMA)) {
            rule.onNodeWithTag("model_opt_$id").assertIsDisplayed()
        }
        rule.onAllNodes(hasTestTag("model_opt_$HAIKU")).assertCountEquals(0)
        rule.onNodeWithTag("model_opt_$OPUS").assertIsSelected()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("X-high")
        rule.onNodeWithTag("effort_high").assertIsSelected()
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
        awaitChip("GPT-6.2 Sol · High")
    }

    @Test
    fun aTurnThatAnotherModelTookIsSaidInTheGreyLine() {
        openById("s_disk")

        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal").assertTextContains("could not respond", substring = true)
    }

    @Test
    fun theStripHasTheLevelsOfTheModelInUse() {
        openSession()

        pick(TERA)
        awaitChip("GPT-5.6 Tera · High")
        openSheet()
        rule.onNodeWithTag("effort_low").assertIsDisplayed()
        rule.onNodeWithTag("effort_high").assertIsSelected()
        rule.onAllNodes(hasTestTag("effort_medium")).assertCountEquals(0)
        closeSheet()

        pick(GEMMA)
        awaitChip("Gemma 4 27B")
        openSheet()
        rule.onNodeWithTag("effort_none", useUnmergedTree = true).assertIsDisplayed()
        rule.onAllNodes(hasTestTag("effort_strip")).assertCountEquals(0)
    }

    @Test
    fun aModelBringsItsLevelAndATappedLevelIsRemembered() {
        openSession()

        pick(FABLE)
        awaitChip("Fable 5.2 · X-high")

        openSheet()
        tapLevel("max")
        // The sheet stays open, and shows that the level was taken.
        rule.onNodeWithTag("model_sheet").assertIsDisplayed()
        closeSheet()
        awaitChip("Fable 5.2 · Max")

        openSheet()
        rule.onNodeWithTag("model_opt_$FABLE").assertTextContains("Max")
        rule.onNodeWithTag("model_opt_$OPUS").performClick()
        awaitGone("model_sheet")

        pick(FABLE)
        awaitChip("Fable 5.2 · Max")
    }

    @Test
    fun aModelTakenOffTheListStaysOffAfterARestart() {
        openSession()
        openSheet()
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
        openSheet()
        rule.onNodeWithTag("model_opt_$TERA").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("model_opt_$GEMMA")).assertCountEquals(0)
    }

    @Test
    fun searchReachesAModelThatIsNotKept() {
        openSession()
        openSheet()

        rule.onNodeWithTag("model_search_input").performTextInput("haiku")
        await("model_match_$HAIKU")
        rule.onNodeWithTag("model_match_$HAIKU").assertTextContains("Anthropic")
        rule.onNodeWithTag("model_match_$HAIKU").performClick()
        awaitGone("model_sheet")
        awaitChip("Haiku 5.5 · High")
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
        awaitChip("Fable 5.2 · X-high")
        openSheet()
        tapLevel("max")
        closeSheet()
        awaitChip("Fable 5.2 · Max")

        rule.onNodeWithTag("composer_input").performTextInput("Draft the release notes")
        rule.onNodeWithTag("composer_action").performClick()
        await("chat_screen")
        awaitChip("Fable 5.2 · Max")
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
        openSheet()

        rule.onNodeWithTag("effort_max").performScrollTo().performClick()
        await("model_refusal")
        rule.onNodeWithTag("model_refusal").assertTextContains("This model does not have that level")
        rule.onNodeWithTag("effort_high").performScrollTo().assertIsSelected()
        closeSheet()
        awaitChip("Opus 5.6 · High")
    }

    @Test
    fun aModelThatIsRefusedIsSaidWithTheReasonUntilHisNextChoice() {
        val said = "The gateway refused the model Nova Lite 2: model_unavailable."
        openSession()
        openSheet()
        rule.onNodeWithTag("model_search_input").performTextInput("nova lite")
        await("model_match_$REFUSED")
        rule.onNodeWithTag("model_match_$REFUSED").performClick()
        awaitGone("model_sheet")

        await("composer_model_refusal")
        rule.onNodeWithTag("composer_model_refusal").assertTextContains(said)
        awaitChip("Opus 5.6 · High")
        openSheet()
        rule.onNodeWithTag("model_refusal").assertTextContains(said)

        tapLevel("low")
        awaitGone("model_refusal")
        closeSheet()
        awaitGone("composer_model_refusal")
    }

    @Test
    fun theShortListOfADraftHoldsAModelPickedFromSearch() {
        openDraft()
        openSheet()
        rule.onNodeWithTag("model_search_input").performTextInput("haiku")
        await("model_match_$HAIKU")
        rule.onNodeWithTag("model_match_$HAIKU").performClick()
        awaitGone("model_sheet")
        awaitChip("Haiku 5.5 · High")

        openSheet()
        rule.onNodeWithTag("model_list").performScrollToNode(hasTestTag("model_opt_$HAIKU"))
        rule.onNodeWithTag("model_opt_$HAIKU").assertIsSelected()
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
        openSheet()

        rule.onNodeWithTag("model_empty", useUnmergedTree = true).assertIsDisplayed()
        rule.onNodeWithTag("model_edit_list").assertIsDisplayed()
    }

    /** No fixture model has five levels. Run on a 360 dp screen for the narrow case. */
    @Test
    fun fiveLevelsFitTheSheetWithoutScrolling() {
        val five = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH, Effort.XHIGH, Effort.MAX)
        fun ModelOption.withFive() = if (id == OPUS) copy(efforts = five) else this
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
                        return list.copy(
                            groups = list.groups.map { group ->
                                group.copy(models = group.models.map { it.withFive() })
                            },
                            matches = list.matches.map { it.withFive() },
                        )
                    }
                }
            }
        }
        openSession()
        openSheet()

        val strip = rule.onNodeWithTag("effort_strip").getUnclippedBoundsInRoot()
        for (level in five) {
            val segment = rule.onNodeWithTag("effort_${level.name.lowercase()}")
            segment.assertIsDisplayed()
            val bounds = segment.getUnclippedBoundsInRoot()
            assertTrue("$level is outside the strip", bounds.left >= strip.left && bounds.right <= strip.right)
        }

        captureScreenshot("model_five_levels.png")
    }
}
