package com.uesteibar.ortzi

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.QuotaMeter
import com.uesteibar.ortzi.ui.QuotaTally
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.QuotaBlock
import uniffi.ortzi_core.QuotaLevel
import uniffi.ortzi_core.QuotaLimit
import uniffi.ortzi_core.QuotaState

/** The phone paints the level that the core says. The drawn pixels are read. */
@RunWith(AndroidJUnit4::class)
class OrtziQuotaColourTest {

    @get:Rule
    val rule = createComposeRule()

    /** The level is not that of the number: the phone has no thresholds of its own. */
    private fun block(name: String, level: QuotaLevel) = QuotaBlock(
        id = name,
        name = name,
        account = null,
        faces = emptyList(),
        moreFaces = 0u,
        state = QuotaState.Live,
        note = null,
        noteUntilMs = null,
        used = 60u,
        level = level,
        limits = listOf(QuotaLimit("Week", 60u, 12u, false, level, false, null)),
    )

    private val colours = listOf(OrtziColors.Mid, OrtziColors.Bad)

    /** Which of the two colours of a level are in what is drawn. */
    private fun SemanticsNodeInteraction.levelColours(): List<Color> {
        val image = captureToImage().asAndroidBitmap()
        val drawn = IntArray(image.width * image.height)
        image.getPixels(drawn, 0, image.width, 0, 0, image.width, image.height)
        val found = drawn.toHashSet()
        return colours.filter { it.toArgb() in found }
    }

    @Test
    fun theStrokesThePercentAndTheBarsTakeTheColourOfTheirLevel() {
        val blocks = listOf(
            block("Aster", QuotaLevel.PLAIN),
            block("Birch", QuotaLevel.MID),
            block("Cedar", QuotaLevel.TIGHT),
        )
        rule.setContent {
            OrtziTheme {
                Column {
                    QuotaMeter(blocks, onClick = {})
                    QuotaTally(blocks, System.currentTimeMillis(), Modifier.size(411.dp, 420.dp))
                }
            }
        }

        val limits = rule.onAllNodes(hasTestTag("quota_limit"))
        assertEquals(listOf(emptyList<Color>()), listOf(limits[0].levelColours()))
        assertEquals(listOf(OrtziColors.Mid), limits[1].levelColours())
        assertEquals(listOf(OrtziColors.Bad), limits[2].levelColours())
        assertEquals(colours, rule.onNodeWithTag("home_quota").levelColours())
    }
}
