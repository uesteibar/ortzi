package com.uesteibar.ortzi

import android.content.res.Configuration
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.QuotaTally
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.QuotaBlock
import uniffi.ortzi_core.QuotaLevel
import uniffi.ortzi_core.QuotaLimit
import uniffi.ortzi_core.QuotaState

/** The tally on narrow screens and with a large system font: every word is whole and stands free. */
@RunWith(AndroidJUnit4::class)
class OrtziQuotaFontTest {

    @get:Rule
    val rule = createComposeRule()

    private data class Phone(val width: Int, val fontScale: Float)

    private val now = System.currentTimeMillis()

    private fun limit(name: String, used: Int, resetsMs: Long?) = QuotaLimit(
        name = name,
        used = used.toUInt(),
        strokes = (used / 5).toUInt(),
        low = used >= 75,
        level = QuotaLevel.PLAIN,
        out = used == 100,
        resetsMs = resetsMs,
    )

    private fun block(
        name: String,
        account: String?,
        state: QuotaState,
        limits: List<QuotaLimit>,
        faces: Int = 0,
        moreFaces: Int = 0,
    ) = QuotaBlock(
        id = name,
        name = name,
        account = account,
        faces = List(faces) { Face(FaceShape.CIRCLE, "#7a5af5", emptyList(), null) },
        moreFaces = moreFaces.toUInt(),
        state = state,
        note = null,
        noteUntilMs = null,
        used = limits.maxOfOrNull { it.used },
        level = QuotaLevel.PLAIN,
        limits = limits,
    )

    private val blocks = listOf(
        block(
            "Aster", "Alpha, Beta", QuotaState.Old(now),
            listOf(limit("Session", 100, now), limit("Large models", 0, now + 3 * DAY_MS)),
        ),
        block("OpenCode Go", null, QuotaState.None, emptyList()),
        block("Birch", "Work", QuotaState.Live, listOf(limit("Week", 74, now + 5 * DAY_MS))),
        block("Cedar", null, QuotaState.Reading, emptyList()),
        // A long name, many bots and a note, on one line or more.
        block(
            "Deodar Code (subscription)", "Alpha, Beta, Gamma, Delta, Epsilon, Zeta, Eta, Theta",
            QuotaState.Old(now), listOf(limit("Week", 20, now)), faces = 5, moreFaces = 3,
        ),
    )

    @Test
    fun noWordIsCutOrCoveredOnAnyPhoneAndFont() {
        var phone by mutableStateOf(Phone(411, 1f))
        rule.setContent {
            val context = LocalContext.current
            val configuration = LocalConfiguration.current
            val density = remember(configuration, phone) {
                val config = Configuration(configuration).apply { fontScale = phone.fontScale }
                Density(context.createConfigurationContext(config))
            }
            CompositionLocalProvider(LocalDensity provides density) {
                OrtziTheme { QuotaTally(blocks, now, Modifier.size(phone.width.dp, 420.dp)) }
            }
        }
        rule.onNodeWithTag("quota_faces").performScrollTo().performClick()
        for (width in listOf(320, 360, 411)) {
            for (fontScale in listOf(1f, 1.3f, 2f)) {
                rule.runOnIdle { phone = Phone(width, fontScale) }
                rule.waitForIdle()
                expectWhole(phone)
                // What does not fit is reached by scrolling, and the heading stays.
                rule.onNodeWithTag("quota_block_Cedar").performScrollTo()
                expectWhole(phone)
                rule.onNodeWithTag("quota_block_Deodar Code (subscription)").performScrollTo()
                expectWhole(phone)
                rule.onNodeWithTag("quota_block_Aster").performScrollTo()
            }
        }
    }

    private fun expectWhole(phone: Phone) {
        val sheet = rule.onNodeWithTag("quota_sheet").fetchSemanticsNode().boundsInRoot
        val texts = rule.onAllNodes(
            hasAnyAncestor(hasTestTag("quota_sheet")) and
                SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult),
            useUnmergedTree = true,
        ).fetchSemanticsNodes().map { it to layoutOf(it) }
        assertTrue("$phone has its texts", texts.size > 10)
        for ((node, layout) in texts) {
            val words = layout.layoutInput.text.text
            // Not `hasVisualOverflow`: that compares with the room that the text could have taken.
            val widest = (0 until layout.lineCount).maxOf { layout.getLineRight(it) - layout.getLineLeft(it) }
            assertTrue("$phone cuts \"$words\": $widest in ${layout.size}", widest <= layout.size.width + 1)
            assertTrue("$phone cuts the lines of \"$words\"", !layout.didOverflowHeight)
            for (line in 0 until layout.lineCount - 1) {
                val end = layout.getLineEnd(line)
                assertTrue("$phone breaks \"$words\" in a word", words[end - 1].isWhitespace())
            }
            val at = whole(node)
            assertTrue("$phone puts \"$words\" outside", at.left >= sheet.left && at.right <= sheet.right)
        }
        // The faces are whole too, and the names are told under them.
        val faces = whole(rule.onNodeWithTag("quota_faces").fetchSemanticsNode())
        assertTrue("$phone puts the faces outside", faces.left >= sheet.left && faces.right <= sheet.right)
        assertTrue("$phone names the bots", texts.any { it.second.layoutInput.text.text.startsWith("Alpha, Beta, ") })
        // In the scrolled part only: the heading stays over what passes under it.
        val places = rule.onAllNodes(
            hasAnyAncestor(hasTestTag("quota_list")) and
                hasAnyAncestor(hasTestTag("quota_faces")).not() and
                SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult),
            useUnmergedTree = true,
        ).fetchSemanticsNodes().map(::whole) + faces
        for (i in places.indices) {
            for (j in 0 until i) {
                assertEquals("$phone lays texts over each other", false, places[i].overlaps(places[j]))
            }
        }
    }

    /** Where a text stands, also the part that is scrolled away. */
    private fun whole(node: SemanticsNode): Rect =
        Rect(node.positionInRoot, androidx.compose.ui.geometry.Size(node.size.width.toFloat(), node.size.height.toFloat()))

    private fun layoutOf(node: SemanticsNode): TextLayoutResult {
        val layouts = mutableListOf<TextLayoutResult>()
        node.config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        return layouts.single()
    }

    private companion object {
        const val DAY_MS = 86_400_000L
    }
}
