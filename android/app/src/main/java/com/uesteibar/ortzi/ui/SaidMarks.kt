package com.uesteibar.ortzi.ui

import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.buildAnnotatedString
import com.uesteibar.ortzi.theme.OrtziColors
import uniffi.ortzi_core.TextRange

/** Set around the message that a result of the search opened: its texts mark the words. */
internal val LocalSaidMarks = staticCompositionLocalOf<SaidMarks?> { null }

/** The marks in one message. [find] says where the words are in a text that is drawn. */
internal class SaidMarks(val find: (String) -> List<TextRange>) {
    internal val texts = mutableListOf<MarkedText>()

    /** Brings the first mark into view, away from the edges of a view of this height. */
    suspend fun show(viewHeightPx: Int) {
        val placed = texts.filter { it.place?.isAttached == true }
        placed.minByOrNull { it.place!!.positionInRoot().y }?.show(viewHeightPx / 3f)
    }
}

/** A text as it is drawn, with its marks. The [modifier] and [onLayout] go to the `Text`. */
internal class MarkedText(val text: AnnotatedString, private val first: TextRange?) {
    private val requester = BringIntoViewRequester()
    private var layout: TextLayoutResult? = null
    var place: LayoutCoordinates? = null
        private set

    val onLayout: (TextLayoutResult) -> Unit = { layout = it }
    val modifier: Modifier =
        if (first == null) Modifier else Modifier.bringIntoViewRequester(requester).onGloballyPositioned { place = it }

    suspend fun show(marginPx: Float) {
        val layout = layout ?: return
        val from = first!!.from.toInt()
        val to = first.to.toInt() - 1
        val start = layout.getBoundingBox(from)
        val sameLine = layout.getLineForOffset(from) == layout.getLineForOffset(to)
        val right = if (sameLine) layout.getBoundingBox(to).right else start.right
        requester.bringIntoView(Rect(start.left, start.top - marginPx, right, start.bottom + marginPx))
    }
}

/** [text] with what he looked for in it marked, on a white surface or, [onInk], in a bubble of his. */
@Composable
internal fun rememberMarked(text: AnnotatedString, onInk: Boolean = false): MarkedText {
    val marks = LocalSaidMarks.current
    val marked = remember(text, marks, onInk) {
        val ranges = marks?.find?.invoke(text.text).orEmpty()
        val style = SpanStyle(
            color = if (onInk) OrtziColors.Ink else OrtziColors.Bg,
            background = if (onInk) OrtziColors.Bg else OrtziColors.Ink,
        )
        val drawn = if (ranges.isEmpty()) {
            text
        } else {
            buildAnnotatedString {
                append(text)
                for (range in ranges) addStyle(style, range.from.toInt(), range.to.toInt())
            }
        }
        MarkedText(drawn, ranges.firstOrNull())
    }
    if (marks != null && marked.text !== text) {
        DisposableEffect(marks, marked) {
            marks.texts += marked
            onDispose { marks.texts -= marked }
        }
    }
    return marked
}
