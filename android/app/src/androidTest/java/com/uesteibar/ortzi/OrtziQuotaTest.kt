package com.uesteibar.ortzi

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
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
                "Quota. Claude 62 % used, Codex Work 100 % used, Codex Home 48 % used, Gemini 84 % used, " +
                    "Mistral no reading, OpenCode Go no reading, Kimi no reading",
            ),
            rule.spokenOn("home_quota"),
        )

        openSheet()
        rule.waitUntil(5_000) { refreshes.get() == 1 }
        Espresso.pressBack()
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
