package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import uniffi.ortzi_core.FoundConversation
import uniffi.ortzi_core.FoundMessage
import uniffi.ortzi_core.FoundMore
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Place

@Composable
fun SearchScreen(
    state: OrtziState,
    onBack: () -> Unit,
    onOpenConversation: (String) -> Unit,
    onOpenFound: (FoundMessage) -> Unit,
    onOpenPlace: (Place) -> Unit,
    modifier: Modifier = Modifier,
) {
    var query by remember { mutableStateOf("") }
    val focusRequester = remember { FocusRequester() }
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }

    LaunchedEffect(Unit) {
        focusRequester.requestFocus()
        while (true) {
            delay(30_000L)
            nowMs = System.currentTimeMillis()
        }
    }

    val rosterRevision = state.roster?.revision
    val results = remember(query, rosterRevision) { state.search(query) }
    // The chats in which it was said come later, for the query that they name.
    val said = state.said?.takeIf { it.query == query.trim() }
    val saidRows = said?.rows.orEmpty()
    val whole = query.isBlank() || said?.done == true
    LaunchedEffect(query) { state.searchMessages(query) }
    DisposableEffect(state) { onDispose { state.searchMessages("") } }
    // The list starts at its top with a query and again without one: kept on a row that both
    // have, it would leave what waits for him above what he sees
    val listState = remember(query.isBlank()) { LazyListState() }
    // And one at its top stays there: a group that comes would else go above the row it is kept on
    SideEffect {
        if (!listState.canScrollBackward && !listState.isScrollInProgress) listState.requestScrollToItem(0)
    }
    val hasAny = saidRows.isNotEmpty() ||
        results.waiting.isNotEmpty() ||
        results.recent.isNotEmpty() ||
        results.botChats.isNotEmpty() ||
        results.sessions.isNotEmpty() ||
        results.newSession.isNotEmpty() ||
        results.more.isNotEmpty()

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(OrtziColors.Bg)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .testTag("search_screen"),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(64.dp)
                .padding(start = 4.dp, end = if (query.isNotEmpty()) 4.dp else 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            OrtziIconButton(
                resId = R.drawable.ic_arrow_left,
                contentDescription = "Back",
                onClick = onBack,
                iconSize = 24.dp,
                tint = OrtziColors.Ink,
                modifier = Modifier.testTag("search_up"),
            )

            BasicTextField(
                value = query,
                onValueChange = { query = it },
                singleLine = true,
                textStyle = OrtziBaseTextStyle.copy(
                    fontSize = 17.sp,
                    lineHeight = 22.sp,
                    color = OrtziColors.Ink,
                ),
                cursorBrush = SolidColor(OrtziColors.Ink),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                decorationBox = { innerTextField ->
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        if (query.isEmpty()) {
                            Text(
                                text = "Search bot chats and sessions",
                                fontSize = 17.sp,
                                lineHeight = 22.sp,
                                color = OrtziColors.Ink3,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        innerTextField()
                    }
                },
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 48.dp)
                    .focusRequester(focusRequester)
                    .testTag("search_input"),
            )

            if (query.isNotEmpty()) {
                OrtziIconButton(
                    resId = R.drawable.ic_x,
                    contentDescription = "Clear search",
                    onClick = { query = "" },
                    iconSize = 18.dp,
                    tint = OrtziColors.Ink3,
                    modifier = Modifier.testTag("search_clear"),
                )
            }
        }
        // It takes no room: it stands under the line that he types, at the foot of the header.
        Box(modifier = Modifier.fillMaxWidth().height(0.dp)) {
            ReturnSign(
                connection = state.roster?.connection,
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .wrapContentHeight(align = Alignment.Bottom, unbounded = true)
                    .padding(end = 16.dp, bottom = 2.dp),
            )
        }
        HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)

        LazyColumn(
            state = listState,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .testTag("search_list"),
            contentPadding = PaddingValues(bottom = 16.dp),
        ) {
            if (!hasAny && whole) {
                item(key = "empty") {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 28.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "Nothing matches",
                            fontSize = 15.sp,
                            color = OrtziColors.Ink3,
                        )
                    }
                }
            }

            if (results.waiting.isNotEmpty()) {
                item(key = "g_waiting") {
                    SearchGroupHeader("Waiting for you")
                }
                items(
                    items = results.waiting,
                    key = { "wait_${it.conversationId}" },
                ) { row ->
                    SearchConversationRow(
                        row = row,
                        isBotChat = false,
                        nowMs = nowMs,
                        onClick = { onOpenConversation(row.conversationId) },
                    )
                }
            }

            if (results.recent.isNotEmpty()) {
                item(key = "g_recent") {
                    SearchGroupHeader("Recent")
                }
                items(
                    items = results.recent,
                    key = { "rec_${it.conversationId}" },
                ) { row ->
                    SearchConversationRow(
                        row = row,
                        isBotChat = false,
                        nowMs = nowMs,
                        onClick = { onOpenConversation(row.conversationId) },
                    )
                }
            }

            if (results.botChats.isNotEmpty()) {
                item(key = "g_botchats") {
                    SearchGroupHeader("Bot chats")
                }
                items(
                    items = results.botChats,
                    key = { "bc_${it.conversationId}" },
                ) { row ->
                    SearchConversationRow(
                        row = row,
                        isBotChat = true,
                        nowMs = nowMs,
                        onClick = { onOpenConversation(row.conversationId) },
                    )
                }
            }

            if (results.sessions.isNotEmpty()) {
                item(key = "g_sessions") {
                    SearchGroupHeader("Sessions")
                }
                items(
                    items = results.sessions,
                    key = { "ses_${it.conversationId}" },
                ) { row ->
                    SearchConversationRow(
                        row = row,
                        isBotChat = false,
                        nowMs = nowMs,
                        onClick = { onOpenConversation(row.conversationId) },
                    )
                }
            }

            if (saidRows.isNotEmpty()) {
                item(key = "g_said") {
                    SearchGroupHeader("In messages")
                }
                items(
                    items = saidRows,
                    key = { "said_${it.conversationId}" },
                ) { row ->
                    SearchSaidRow(
                        row = row,
                        nowMs = nowMs,
                        onClick = { onOpenFound(row) },
                    )
                }
            }

            if (results.newSession.isNotEmpty()) {
                item(key = "g_new") {
                    SearchGroupHeader("New session")
                }
                items(
                    items = results.newSession,
                    key = { "new_${it.botId}_${it.projectId ?: "none"}" },
                ) { place ->
                    SearchNewSessionRow(
                        place = place,
                        onClick = { onOpenPlace(place) },
                    )
                }
            }

            if (results.more.isNotEmpty()) {
                item(key = "g_more") {
                    SearchGroupHeader("More")
                }
                itemsIndexed(
                    items = results.more,
                    key = { index, item -> "more_${index}_${item.title}" },
                ) { index, row ->
                    SearchMoreRow(
                        row = row,
                        nowMs = nowMs,
                        index = index,
                        onClick = row.conversationId?.let { id -> { onOpenConversation(id) } },
                    )
                }
            }
        }
    }
}

@Composable
private fun SearchGroupHeader(title: String) {
    Text(
        text = title,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = OrtziWeights.MediumStrong,
        color = OrtziColors.Ink3,
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 20.dp, top = 14.dp, end = 20.dp, bottom = 4.dp),
    )
}

@Composable
private fun SearchConversationRow(
    row: FoundConversation,
    isBotChat: Boolean,
    nowMs: Long,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(60.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 20.dp)
            .testTag("search_conv_${row.conversationId}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        BotFace(face = row.face, size = 24.dp)
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(1.dp),
        ) {
            Text(
                text = row.title,
                fontSize = 16.sp,
                lineHeight = 20.sp,
                color = OrtziColors.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (isBotChat) {
                Text(
                    text = row.path,
                    fontSize = 13.5.sp,
                    lineHeight = 17.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            } else {
                PathInline(
                    path = row.path,
                    fontSize = 13.5.sp,
                    color = OrtziColors.Ink3,
                )
            }
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (row.mark != Mark.NONE) {
                SignMark(mark = row.mark)
            }
            Text(
                text = Formatting.formatRelativeTime(row.timeMs, nowMs),
                fontSize = 12.5.sp,
                lineHeight = 16.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
            )
        }
    }
}

/** A chat in which the words were said: its title, its place, and the words around the match. */
@Composable
internal fun SearchSaidRow(
    row: FoundMessage,
    nowMs: Long,
    onClick: () -> Unit,
) {
    val quiet = row.reason != null
    val titleColor = if (quiet) OrtziColors.Ink3 else OrtziColors.Ink
    val quietColor = if (quiet) OrtziColors.DimMore else OrtziColors.Ink3
    val words = buildAnnotatedString {
        if (row.his) withStyle(SpanStyle(color = OrtziColors.Ink2)) { append("You: ") }
        append(row.before)
        withStyle(SpanStyle(color = OrtziColors.Ink, fontWeight = OrtziWeights.SemiBold)) { append(row.hit) }
        append(row.after)
    }
    // One line, or as many as it takes to have the match in sight.
    val matchEnd = words.length - row.after.length
    var lines by remember(words, LocalDensity.current) { mutableIntStateOf(1) }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 8.dp)
            .testTag("search_said_${row.conversationId}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        BotFace(
            face = row.face,
            size = 24.dp,
            modifier = if (quiet) Modifier.alpha(0.45f) else Modifier,
        )
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(1.dp),
        ) {
            Text(
                text = row.title,
                fontSize = 16.sp,
                lineHeight = 20.sp,
                color = titleColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            PathInline(
                path = row.path,
                fontSize = 13.5.sp,
                color = quietColor,
            )
            Text(
                text = words,
                fontSize = 13.5.sp,
                lineHeight = 17.sp,
                color = OrtziColors.Ink3,
                maxLines = lines,
                overflow = TextOverflow.Ellipsis,
                onTextLayout = { layout ->
                    val last = layout.lineCount - 1
                    if (layout.isLineEllipsized(last) && layout.getLineEnd(last, visibleEnd = true) < matchEnd) lines++
                },
                modifier = Modifier.testTag("search_words_${row.conversationId}"),
            )
        }
        Column(horizontalAlignment = Alignment.End) {
            row.reason?.let { reason ->
                Text(
                    text = reason,
                    fontSize = 12.sp,
                    lineHeight = 16.sp,
                    color = quietColor,
                    maxLines = 1,
                )
            }
            Text(
                text = Formatting.formatRelativeTime(row.timeMs, nowMs),
                fontSize = 12.5.sp,
                lineHeight = 16.sp,
                color = quietColor,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun SearchNewSessionRow(
    place: Place,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(60.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 20.dp)
            .testTag("search_new_${place.botId}_${place.projectId ?: "none"}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        BotFace(face = place.face, size = 24.dp)
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(1.dp),
        ) {
            Text(
                text = "New session in ${place.label}",
                fontSize = 16.sp,
                lineHeight = 20.sp,
                color = OrtziColors.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (place.projectId == null) {
                Text(
                    text = "No project",
                    fontSize = 13.5.sp,
                    lineHeight = 17.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                )
            }
        }
        OrtziIcon(
            resId = R.drawable.ic_plus,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink3,
        )
    }
}

@Composable
private fun SearchMoreRow(
    row: FoundMore,
    nowMs: Long,
    index: Int,
    onClick: (() -> Unit)?,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(60.dp)
            .then(if (onClick != null) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier)
            .padding(horizontal = 20.dp)
            .testTag("search_more_$index"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        val face = row.face
        if (face != null) {
            BotFace(
                face = face,
                size = 24.dp,
                modifier = Modifier.alpha(0.45f),
            )
        } else {
            Spacer(modifier = Modifier.size(24.dp))
        }
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(1.dp),
        ) {
            Text(
                text = row.title,
                fontSize = 16.sp,
                lineHeight = 20.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            PathInline(
                path = row.path,
                fontSize = 13.5.sp,
                color = OrtziColors.DimMore,
            )
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = row.reason,
                fontSize = 12.sp,
                lineHeight = 16.sp,
                color = OrtziColors.DimMore,
                maxLines = 1,
            )
            Text(
                text = Formatting.formatRelativeTime(row.timeMs, nowMs),
                fontSize = 12.5.sp,
                lineHeight = 16.sp,
                color = OrtziColors.DimMore,
                maxLines = 1,
            )
        }
    }
}
