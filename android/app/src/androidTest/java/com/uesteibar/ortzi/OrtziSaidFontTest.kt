package com.uesteibar.ortzi

import android.content.res.Configuration
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.SearchSaidRow
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.FaceShape
import uniffi.ortzi_core.FoundMessage

/** A row of what was said, on narrow screens and with a large system font. */
@RunWith(AndroidJUnit4::class)
class OrtziSaidFontTest {

    @get:Rule
    val rule = createComposeRule()

    private data class Phone(val width: Int, val fontScale: Float)

    /** As much before the match as the core gives. */
    private val row = FoundMessage(
        conversationId = "c",
        botId = "b",
        face = Face(FaceShape.CLOUD, "#7a5af5", emptyList(), null),
        title = "Home server migration log",
        path = "Sentinel › Home server",
        timeMs = 0L,
        his = true,
        before = "…when the morning light, ",
        hit = "heron",
        after = " camera on the old disk until spring, and the other one on the new disk.",
        words = "heron",
        reason = "Archived",
    )

    @Test
    fun nothingIsCutInHeight_andTheMatchIsInSight() {
        var phone by mutableStateOf(Phone(411, 1f))
        rule.setContent {
            val context = LocalContext.current
            val configuration = LocalConfiguration.current
            val density = remember(configuration, phone) {
                val config = Configuration(configuration).apply { fontScale = phone.fontScale }
                Density(context.createConfigurationContext(config))
            }
            CompositionLocalProvider(LocalDensity provides density) {
                OrtziTheme { Box(Modifier.width(phone.width.dp)) { SearchSaidRow(row, 0L) {} } }
            }
        }
        for (width in listOf(320, 360, 411)) {
            for (fontScale in listOf(1f, 1.3f, 2f)) {
                rule.runOnIdle { phone = Phone(width, fontScale) }
                rule.waitForIdle()
                rule.onNodeWithTag("search_said_c").assertHeightIsAtLeast(48.dp)
                val texts = SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult) and
                    hasAnyAncestor(hasTestTag("search_said_c"))
                val nodes = rule.onAllNodes(texts, useUnmergedTree = true).fetchSemanticsNodes()
                for (node in nodes) {
                    val layout = layoutOf(node)
                    val cut = layout.multiParagraph.height > layout.size.height + 1
                    assertFalse("$phone cuts \"${layout.layoutInput.text.text}\"", cut)
                }
                val words = layoutOf(
                    rule.onNodeWithTag("search_words_c", useUnmergedTree = true).fetchSemanticsNode(),
                )
                val end = words.layoutInput.text.text.indexOf(row.hit) + row.hit.length
                val line = words.getLineForOffset(end - 1)
                assertTrue("$phone cuts the match", words.getLineEnd(line, visibleEnd = true) >= end)
            }
        }
    }

    private fun layoutOf(node: SemanticsNode): TextLayoutResult {
        val layouts = mutableListOf<TextLayoutResult>()
        node.config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        return layouts.single()
    }
}
