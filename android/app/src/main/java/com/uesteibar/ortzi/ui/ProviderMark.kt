package com.uesteibar.ortzi.ui

import android.content.res.AssetManager
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.ProviderSign

/** The square that the drawings of `assets/provider-marks` are made in. */
private const val SQUARE = 24f

private class MarkPath(val path: Path, val alpha: Float)

private val PATH = Regex("""<path\b[^>]*>""")
private val DATA = Regex("""\sd="([^"]+)"""")
private val OPACITY = Regex("""\sfill-opacity="([^"]+)"""")

private val NUMBER = Regex("""[-+]?(\d+(\.\d*)?|\.\d+)([eE][-+]?\d+)?""")

/**
 * SVG lets the two flags of an arc stand against each other and against the number after them,
 * which Compose's parser cannot read: every part of [data] is set apart.
 */
internal fun setApart(data: String): String {
    val parts = StringBuilder()
    var arc = false
    var argument = 0
    var at = 0
    while (at < data.length) {
        val next = data[at]
        if (next == ',' || next.isWhitespace()) {
            at++
            continue
        }
        val part = when {
            next.isLetter() -> {
                arc = next == 'a' || next == 'A'
                argument = 0
                next.toString()
            }
            // The fourth and fifth of an arc's seven numbers are one digit each.
            arc && argument++ % 7 in 3..4 -> next.toString()
            else -> {
                if (!arc) argument++
                checkNotNull(NUMBER.matchAt(data, at)) { "not a path: $data" }.value
            }
        }
        parts.append(part).append(' ')
        at += part.length
    }
    return parts.toString()
}

/** The paths of a mark's SVG, which fills by the even-odd rule. */
private fun marks(assets: AssetManager, mark: String): List<MarkPath> {
    val svg = assets.open("provider-marks/$mark.svg").bufferedReader().use { it.readText() }
    return PATH.findAll(svg).mapNotNull { element ->
        val data = DATA.find(element.value)?.groupValues?.get(1) ?: return@mapNotNull null
        val path = PathParser().parsePathString(setApart(data)).toPath().apply { fillType = PathFillType.EvenOdd }
        MarkPath(path, OPACITY.find(element.value)?.groupValues?.get(1)?.toFloat() ?: 1f)
    }.toList()
}

/**
 * The mark of the provider that serves a model, in one grey: its drawing, or, where it has none,
 * the first letter of its name in a thin ring. It is a picture only: what holds it says the name.
 */
@Composable
fun ProviderMark(sign: ProviderSign, size: Dp, modifier: Modifier = Modifier, tint: Color = OrtziColors.Ink2) {
    val mark = sign.mark
    if (mark != null) {
        val assets = LocalContext.current.assets
        val paths = remember(mark) { marks(assets, mark) }
        Canvas(modifier.size(size).testTag("provider_mark_$mark")) {
            scale(this.size.width / SQUARE, pivot = Offset.Zero) {
                paths.forEach { drawPath(it.path, tint, alpha = it.alpha) }
            }
        }
    } else {
        // The letter is a part of the drawing: its size follows the ring, not the font scale.
        val fontSize = with(LocalDensity.current) { (size * (12.5f / SQUARE)).toSp() }
        val measurer = rememberTextMeasurer()
        val style = OrtziBaseTextStyle.copy(fontSize = fontSize, lineHeight = fontSize, fontWeight = OrtziWeights.SemiBold, color = tint)
        val letter = remember(sign.letter, style) { measurer.measure(sign.letter, style) }
        Canvas(modifier.size(size).testTag("provider_letter_${sign.letter}")) {
            val unit = this.size.width / SQUARE
            drawCircle(tint, radius = 10.5f * unit, style = Stroke(1.75f * unit))
            drawText(
                letter,
                topLeft = Offset(center.x - letter.size.width / 2f, center.y - letter.size.height / 2f),
            )
        }
    }
}
