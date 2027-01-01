package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.atomic.AtomicInteger

/** The quota on Home: the meter in the top bar and the sheet that it opens, on the fixture. */
@RunWith(AndroidJUnit4::class)
class OrtziQuotaTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    /** The bots that share a login of Claude in the fixture. Vesta has one of its own. */
    private val sharers = "Juno, Orbit, Sentinel, Civic, Ledger, Mirren, Tinker"

    private fun openSheet() {
        rule.awaitShown("home_quota")
        rule.onNodeWithTag("home_quota").performClick()
        rule.awaitShown("quota_sheet")
    }

    /** What each limit says when it is read aloud, from the top. */
    private fun spokenLimits(): List<String> =
        rule.onAllNodes(hasTestTag("quota_limit")).fetchSemanticsNodes().map {
            it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty().joinToString()
        }

    @Test
    fun theMeterSaysWhatIsUsedAndOpensTheSheet() {
        val refreshes = AtomicInteger()
        rule.awaitShown("home_quota")
        rule.runOnIdle {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun refreshQuota() {
                        refreshes.incrementAndGet()
                        delegate.refreshQuota()
                    }
                }
            }
        }
        rule.onNodeWithTag("home_quota")
            .assertHasClickAction()
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
        assertEquals(
            listOf(
                "Quota. Claude $sharers 62 % used, Claude Vesta 91 % used, Codex Work 100 % used, " +
                    "Codex Home 48 % used, Gemini 84 % used, Mistral no reading, OpenCode Go no reading, " +
                    "Kimi no reading",
            ),
            rule.spokenOn("home_quota"),
        )

        openSheet()
        rule.waitUntil(5_000) { refreshes.get() == 1 }
        rule.pressBack()
        rule.awaitNotShown("quota_sheet")
    }

    @Test
    fun theSheetShowsEveryState() {
        openSheet()

        val time = """(\w{3} )?\d\d:\d\d"""
        val expected = listOf(
            "Session: 37 % used, resets $time",
            """Week: 62 % used, resets \w{3} \d\d:\d\d""",
            """Opus week: 97 % used, resets \w{3} \d\d:\d\d""",
            "Session: 91 % used, resets $time",
            """Week: 46 % used, resets \w{3} \d\d:\d\d""",
            "Session: 100 % used, resets $time",
            """Week: 26 % used, resets \w{3} \d\d:\d\d""",
            "Session: 0 % used",
            """Month: 48 % used, resets \d{1,2} \w{3}""",
            "Day: 84 % used, resets $time",
        )
        val spoken = spokenLimits()
        assertEquals(expected.size, spoken.size)
        expected.zip(spoken).forEach { (pattern, said) ->
            assertTrue("$said is not $pattern", Regex(pattern).matches(said))
        }
        for (text in listOf("read at ", "Limited until ", "No reading", "Reading…")) {
            rule.onNode(
                hasText(text, substring = true) and hasAnyAncestor(hasTestTag("quota_list")),
            ).performScrollTo().assertExists()
        }
    }

    @Test
    fun botsShowAsFacesAndAPressNamesThem() {
        openSheet()
        val faces = rule.onAllNodes(hasTestTag("quota_faces"))
        // The two logins of Claude. An account with a label of its own stays text.
        faces.assertCountEquals(2)
        assertEquals(listOf(sharers, "Vesta"), spokenFaces())
        // From seven bots on, five faces and a number.
        assertEquals(listOf(5, 1), listOf(0, 1).map { facesIn(it) })
        // The names say who they are, so a screen reader does not read the number after them.
        rule.onNode(hasText("+2"), useUnmergedTree = true)
            .assert(SemanticsMatcher.keyIsDefined(SemanticsProperties.HideFromAccessibility))
        rule.onNode(hasText("Codex  Work")).assertExists()

        rule.onNodeWithText(sharers).assertDoesNotExist()
        faces[0].performClick()
        rule.onNodeWithText(sharers).assertExists()
        faces[0].performClick()
        rule.onNodeWithText(sharers).assertDoesNotExist()
    }

    @Test
    fun theFacesAreEasyToTouchAndTheTouchTakesNoRoom() {
        openSheet()
        val density = rule.activity.resources.displayMetrics.density
        for (node in rule.onAllNodes(hasTestTag("quota_faces")).fetchSemanticsNodes()) {
            val touch = node.touchBoundsInRoot
            assertTrue("$touch", touch.width >= 48 * density - 1 && touch.height >= 48 * density - 1)
            assertEquals(22 * density, node.size.height.toFloat(), 1f)
        }
        // The line of the provider is no higher than the faces: the first limit comes right under them.
        for (block in checkNotNull(appState().roster).quota.orEmpty().filter { it.faces.isNotEmpty() }) {
            val at = rule.onNodeWithTag("quota_block_${block.id}").fetchSemanticsNode().positionInRoot.y
            val limit = rule.onAllNodes(
                hasTestTag("quota_limit") and hasAnyAncestor(hasTestTag("quota_block_${block.id}")),
            ).fetchSemanticsNodes().first()
            assertEquals(22 * density, limit.positionInRoot.y - at, 1f)
        }
    }

    private fun spokenFaces(): List<String> =
        rule.onAllNodes(hasTestTag("quota_faces")).fetchSemanticsNodes().map {
            it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty().joinToString()
        }

    private fun facesIn(block: Int): Int {
        val id = rule.onAllNodes(hasTestTag("quota_faces")).fetchSemanticsNodes()[block].id
        return rule.onAllNodes(
            hasTestTag("quota_face") and hasAnyAncestor(SemanticsMatcher("that block") { it.id == id }),
            useUnmergedTree = true,
        ).fetchSemanticsNodes().size
    }

    @Test
    fun withoutAProviderThereIsNoMeter() {
        rule.awaitShown("home_quota")
        rule.runOnIdle {
            val roster = checkNotNull(appState().roster)
            appState().deliverRosterAsCoreForTest(roster.copy(quota = emptyList()))
        }
        rule.awaitNotShown("home_quota")
        rule.awaitShown("home_search")
    }
}
