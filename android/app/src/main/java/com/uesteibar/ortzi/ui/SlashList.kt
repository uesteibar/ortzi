package com.uesteibar.ortzi.ui

import android.os.Build
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import androidx.activity.compose.BackHandler
import androidx.annotation.RequiresApi
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.SlashList
import uniffi.ortzi_core.SlashRow

/** Rows of 52 dp: about four and a half are in sight, and the cut one says that there are more. */
private val LIST_MAX_HEIGHT = 246.dp
private val ROW_MIN_HEIGHT = 52.dp

/** What the core says of [text] in a composer, asked again when a roster says so. */
@Composable
internal fun rememberSlash(
    state: OrtziState,
    text: String,
    conversationId: String? = null,
    botId: String? = null,
): SlashList? {
    // Only a "/" at the start has an answer: nothing else asks the core.
    if (!text.trimStart().startsWith('/')) return null
    return remember(text, conversationId, botId, state.roster?.revision) {
        state.slash(text, conversationId, botId)
    }
}

/** [list] over [below], which is measured first: in a small window the list is what gives way. */
@Composable
internal fun ListOver(
    list: (@Composable () -> Unit)?,
    modifier: Modifier = Modifier,
    below: @Composable () -> Unit,
) {
    val above: @Composable () -> Unit = list ?: {}
    Layout(contents = listOf(above, below), modifier = modifier) { (lists, belows), constraints ->
        val loose = constraints.copy(minHeight = 0)
        val under = belows.single().measure(loose)
        val room = if (constraints.hasBoundedHeight) {
            (constraints.maxHeight - under.height).coerceAtLeast(0)
        } else {
            constraints.maxHeight
        }
        val over = lists.singleOrNull()?.measure(loose.copy(maxHeight = room))
        val taken = over?.height ?: 0
        layout(under.width, taken + under.height) {
            over?.place(0, 0)
            under.place(0, taken)
        }
    }
}

/** The skills, each with what it does. A tap completes, and the field keeps the focus. */
@Composable
internal fun SlashRows(rows: List<SlashRow>, onPick: (SlashRow) -> Unit) {
    val shape = RoundedCornerShape(18.dp)
    val scroll = rememberLazyListState()
    // Another search starts at its first row.
    LaunchedEffect(rows) { scroll.scrollToItem(0) }
    Surface(
        shape = shape,
        color = OrtziColors.Bg,
        border = BorderStroke(1.dp, OrtziColors.FieldLine),
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 8.dp)
            .dropShadow(
                shape,
                Shadow(radius = 28.dp, color = OrtziColors.PopShadow, offset = DpOffset(0.dp, 8.dp)),
            )
            .testTag("slash_list"),
    ) {
        LazyColumn(
            state = scroll,
            modifier = Modifier.heightIn(max = LIST_MAX_HEIGHT).testTag("slash_rows"),
            contentPadding = PaddingValues(5.dp),
        ) {
            items(rows) { row -> SkillRow(row, onPick) }
        }
    }
}

@Composable
private fun SkillRow(row: SlashRow, onPick: (SlashRow) -> Unit) {
    Column(
        verticalArrangement = Arrangement.Center,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = ROW_MIN_HEIGHT)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button) { onPick(row) }
            .testTag("slash_row_${row.name}")
            .padding(horizontal = 12.dp, vertical = 7.dp),
    ) {
        Text(
            text = buildAnnotatedString {
                val from = row.from.toInt() + 1
                val to = row.to.toInt() + 1
                append("/")
                append(row.name)
                if (row.to > row.from) addStyle(SpanStyle(fontWeight = OrtziWeights.Strong), from, to)
            },
            fontSize = 15.5.sp,
            lineHeight = 19.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = row.about,
            fontSize = 13.5.sp,
            lineHeight = 19.sp,
            color = OrtziColors.Ink3,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Back closes the list before anything else, the keyboard too. */
@Composable
internal fun BackClosesFirst(onBack: () -> Unit) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        BackOverKeyboard(onBack)
    } else {
        BackHandler(onBack = onBack)
    }
}

/** The keyboard takes Back at the default priority: the list is over it. */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
@Composable
private fun BackOverKeyboard(onBack: () -> Unit) {
    val view = LocalView.current
    val latest by rememberUpdatedState(onBack)
    DisposableEffect(view) {
        val dispatcher = view.findOnBackInvokedDispatcher()
        val callback = OnBackInvokedCallback { latest() }
        dispatcher?.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_OVERLAY, callback)
        onDispose { dispatcher?.unregisterOnBackInvokedCallback(callback) }
    }
}
