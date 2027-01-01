package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import uniffi.ortzi_core.ModelList

/** The model lists on a narrow phone: their groups, and names as long as real ones. */
@RunWith(AndroidJUnit4::class)
@Config(qualifiers = "w360dp-h800dp-xxhdpi")
class OrtziModelListTest : ModelScreen() {

    private companion object {
        const val SONNET = "anthropic/sonnet-5.6"
        const val SOL_56 = "openai/gpt-5.6-sol"
        const val NOVA = "openrouter/nova-pro-2"

        /** The fixture's names are short. */
        val LONG = mapOf(
            ModelScreen.OPUS to "anthropic/claude-sonnet-5-6[1m]-extended-context",
            ModelScreen.FABLE to "qwen/qwen3-coder-480b-a35b-instruct:free",
        )
    }

    private fun search(query: String) = rule.onNodeWithTag("model_search_input").performTextInput(query)

    private fun inList(text: String) = hasText(text) and hasAnyAncestor(hasTestTag("model_list"))

    private fun top(text: String) = rule.onNode(inList(text), useUnmergedTree = true)
        .assertIsDisplayed()
        .getUnclippedBoundsInRoot().top

    private fun rowTop(id: String) = rule.onNodeWithTag("model_match_$id").getUnclippedBoundsInRoot().top

    @Test
    fun searchResultsAreUnderTheirProviderInTheListsOrder() {
        openSession()
        rule.openAllModels()
        search("5.6")
        await("model_match_$SONNET")

        val tops = listOf(
            top("Anthropic"), rowTop(ModelScreen.OPUS), rowTop(SONNET),
            top("OpenAI"), rowTop(SOL_56), rowTop(ModelScreen.TERA),
        )
        assertEquals(tops.sortedBy { it.value }, tops)
        for (id in listOf(ModelScreen.OPUS, SONNET)) {
            rule.onAllNodes(
                hasText("Anthropic") and hasAnyAncestor(hasTestTag("model_match_$id")),
                useUnmergedTree = true,
            ).assertCountEquals(0)
        }
    }

    @Test
    fun aResultShowsTheEffortThatItsModelRemembers() {
        openSession()
        rule.openAllModels()
        search("fable")
        await("model_match_${ModelScreen.FABLE}")

        rule.onNodeWithTag("model_match_${ModelScreen.FABLE}").assertTextContains("X-high")
    }

    @Test
    fun editListWithAQueryIsGroupedWithNothingAtTheRight() {
        openSession()
        rule.openAllModels()
        rule.onNodeWithTag("model_edit_list").performClick()
        search("fable")
        await("model_edit_${ModelScreen.FABLE}")

        top("Anthropic")
        rule.onNodeWithTag("model_edit_${ModelScreen.FABLE}").assertTextEquals("Fable 5.2")
    }

    @Test
    fun aProviderStaysInSightWhileItsModelsScroll() {
        openSession()
        rule.openAllModels()
        rule.onNodeWithTag("model_edit_list").performClick()
        await("model_edit_$SONNET")

        rule.onNodeWithTag("model_list").performScrollToNode(hasTestTag("model_edit_$NOVA"))

        val list = rule.onNodeWithTag("model_list").getUnclippedBoundsInRoot().top
        val heading = rule.onNodeWithTag("model_group_openrouter").assertIsDisplayed().getUnclippedBoundsInRoot()
        assertEquals(list.value, heading.top.value, 1f)
    }

    /** All of [name] is drawn in [tag], on more than one line that each end after a `-` or a `/`, or end it. */
    private fun expectWhole(tag: String, name: String) {
        val layouts = mutableListOf<TextLayoutResult>()
        rule.onNode(hasText(name) and hasAnyAncestor(hasTestTag(tag)), useUnmergedTree = true)
            .fetchSemanticsNode()
            .config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        val layout = layouts.single()
        val cut = (0 until layout.lineCount).any { layout.isLineEllipsized(it) } || layout.didOverflowHeight
        assertTrue("$tag cuts \"$name\"", !cut)
        assertTrue("$tag keeps \"$name\" on one line", layout.lineCount > 1)
        val drawn = layout.layoutInput.text.text
        val lines = (0 until layout.lineCount).map {
            drawn.substring(layout.getLineStart(it), layout.getLineEnd(it)).replace("\u200B", "")
        }
        assertEquals(name, lines.joinToString(""))
        assertTrue("$tag breaks inside a part: $lines", lines.dropLast(1).all { it.endsWith('-') || it.endsWith('/') })
    }

    private fun giveLongNames() = InstrumentationRegistry.getInstrumentation().runOnMainSync {
        (rule.activity.application as OrtziApp).ortziState.wrapCoreForTest { delegate ->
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
                            group.copy(models = group.models.map { it.copy(name = LONG[it.id] ?: it.name) })
                        },
                    )
                }
            }
        }
    }

    @Test
    fun aLongNameIsWholeOnASecondLine() {
        await("home_list")
        giveLongNames()
        openSession()

        rule.openControls()
        for ((id, name) in LONG) expectWhole("controls_model_$id", name)

        rule.onNodeWithTag("controls_all_models").performClick()
        await("model_sheet")
        for ((id, name) in LONG) expectWhole("model_opt_$id", name)

        rule.onNodeWithTag("model_edit_list").performClick()
        await("model_edit_${ModelScreen.OPUS}")
        for ((id, name) in LONG) expectWhole("model_edit_$id", name)

        rule.onNodeWithTag("model_edit_done").performClick()
        // The core matches the fixture's name, which is not the one that is drawn here.
        search("fable")
        await("model_match_${ModelScreen.FABLE}")
        expectWhole("model_match_${ModelScreen.FABLE}", LONG.getValue(ModelScreen.FABLE))
    }
}
