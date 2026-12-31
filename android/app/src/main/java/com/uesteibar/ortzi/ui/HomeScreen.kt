package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.NeedsYouRow
import uniffi.ortzi_core.PinnedRow
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.SessionCounts
import uniffi.ortzi_core.SessionGroup

/** Where the text under an open bot starts: under the name of the bot. */
private val SessionTextStart = 76.dp

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun HomeScreen(
    state: OrtziState,
    onOpenConversation: (String) -> Unit,
    onOpenSearch: () -> Unit,
    onOpenDraft: (PlaceRef) -> Unit,
    onOpenNewDraft: () -> Unit = {},
    onOpenAllSessions: (String) -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val roster = state.roster
    var menuTarget by remember { mutableStateOf<RowMenuTarget?>(null) }
    var showGatewaySheet by remember { mutableStateOf(false) }
    val nowMs = rememberNowMs()

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(OrtziColors.Bg)
            .statusBarsPadding(),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            HomeTopBar(
                connection = roster?.connection,
                onOpenSearch = onOpenSearch,
                onOpenNewDraft = onOpenNewDraft,
                onTitleLongPress = { showGatewaySheet = true },
            )
            ConnectionBanner(connection = roster?.connection)
            val sharedCount = state.sharedIncomingFiles.size
            val sharedText = state.sharedIncomingText
            if (sharedCount > 0 || sharedText != null || state.sharedIncomingError != null) {
                SharedFilesBanner(
                    count = sharedCount,
                    text = sharedText,
                    error = state.sharedIncomingError,
                    onDiscard = { state.discardShare() },
                )
            }

            val listState = state.homeList
            val hasNeedsYou = roster?.needsYou?.isNotEmpty() == true
            val hasPinned = roster?.pinned?.isNotEmpty() == true
            // A list at its top holds on to its first row: "Needs you" or "Pinned" would appear above it,
            // out of sight. An effect, to run before this change is measured.
            DisposableEffect(hasNeedsYou, hasPinned) {
                if (listState.firstVisibleItemIndex == 0 && listState.firstVisibleItemScrollOffset == 0) {
                    listState.requestScrollToItem(0)
                }
                onDispose {}
            }

            LazyColumn(
                state = listState,
                modifier = Modifier
                    .fillMaxSize()
                    .navigationBarsPadding()
                    .testTag("home_list"),
                contentPadding = PaddingValues(bottom = 32.dp),
            ) {
                if (roster != null && roster.needsYou.isNotEmpty()) {
                    item(key = "sec_needs_you") {
                        SectionHeading("Needs you")
                    }
                    items(
                        items = roster.needsYou,
                        key = { "need_${it.conversationId}" },
                    ) { row ->
                        NeedsYouItem(
                            row = row,
                            nowMs = nowMs,
                            onClick = { onOpenConversation(row.conversationId) },
                        )
                    }
                }

                if (roster != null && roster.pinned.isNotEmpty()) {
                    item(key = "sec_pinned") {
                        SectionHeading("Pinned")
                    }
                    items(
                        items = roster.pinned,
                        key = { "pin_${it.session.conversationId}" },
                    ) { row ->
                        val session = row.session
                        SwipeableSession(
                            rowKey = "pin_${session.conversationId}",
                            session = session,
                            state = state,
                            modifier = Modifier.animateItem(),
                        ) {
                            PinnedRowItem(
                                row = row,
                                onClick = { onOpenConversation(session.conversationId) },
                                onLongPress = { menuTarget = sessionMenu(session, row.face) },
                            )
                        }
                    }
                }

                if (roster != null) {
                    if (roster.bots.isEmpty()) {
                        item(key = "home_empty_bots") {
                            val emptyText = if (roster.connection?.state == ConnectionState.CONNECTING) {
                                "Loading bots…"
                            } else {
                                "No bots on this gateway"
                            }
                            Text(
                                text = emptyText,
                                fontSize = 14.sp,
                                lineHeight = 20.sp,
                                color = OrtziColors.Ink3,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp, vertical = 24.dp)
                                    .testTag("home_empty_bots"),
                            )
                        }
                    } else {
                        item(key = "sec_bots") {
                            SectionHeading("Bots")
                        }
                    }

                    roster.bots.forEach { bot ->
                        val open = bot.id in state.openBots
                        val botRowContent: @Composable () -> Unit = {
                            SwipeableHomeRow(
                                rowKey = "bot_${bot.id}",
                                canArchive = false,
                                unread = bot.chat.unread,
                                excludeRight = 56.dp,
                                onArchiveCommit = { onResult -> onResult(false) },
                                onArchiveRefused = {
                                    state.archiveConversation(bot.chat.conversationId, bot.name)
                                },
                                onToggleUnread = {
                                    state.toggleUnread(bot.chat.conversationId, bot.chat.unread)
                                },
                            ) {
                                BotRowItem(
                                    bot = bot,
                                    open = open,
                                    nowMs = nowMs,
                                    onOpenChat = { onOpenConversation(bot.chat.conversationId) },
                                    onLongPress = {
                                        menuTarget = RowMenuTarget.Bot(
                                            botId = bot.id,
                                            conversationId = bot.chat.conversationId,
                                            title = bot.name,
                                            face = bot.face,
                                            unread = bot.chat.unread,
                                            pinned = bot.pinned,
                                        )
                                    },
                                    onToggleOpen = { state.toggleBot(bot.id) },
                                )
                            }
                        }

                        if (open) {
                            stickyHeader(key = "bot_${bot.id}") {
                                botRowContent()
                            }
                        } else {
                            item(key = "bot_${bot.id}") {
                                botRowContent()
                            }
                        }

                        if (!open && hasSessionActivity(bot.sessions)) {
                            item(key = "else_${bot.id}") {
                                SessionWorkLine(
                                    botId = bot.id,
                                    botName = bot.name,
                                    counts = bot.sessions,
                                    onClick = { state.toggleBot(bot.id, open = true) },
                                )
                            }
                        }

                        if (open) {
                            item(key = "new_session_${bot.id}") {
                                NewSessionRow(
                                    botId = bot.id,
                                    botName = bot.name,
                                    onClick = { onOpenDraft(PlaceRef(botId = bot.id, projectId = null)) },
                                )
                            }

                            bot.shortList.forEach { group ->
                                val projectKey = Formatting.projectKey(bot.id, group.projectId)
                                item(key = "proj_$projectKey") {
                                    SessionGroupHeader(
                                        botName = bot.name,
                                        group = group,
                                        projectKey = projectKey,
                                        onNewSession = {
                                            onOpenDraft(PlaceRef(botId = bot.id, projectId = group.projectId))
                                        },
                                        modifier = Modifier.animateItem(),
                                    )
                                }
                                items(
                                    items = group.sessions,
                                    key = { "ses_${it.conversationId}" },
                                ) { session ->
                                    SessionListRow(
                                        session = session,
                                        state = state,
                                        textStart = SessionTextStart,
                                        onClick = { onOpenConversation(session.conversationId) },
                                        onLongPress = { menuTarget = sessionMenu(session, bot.face) },
                                        modifier = Modifier.animateItem(),
                                    )
                                }
                            }

                            if (bot.projects.isNotEmpty()) {
                                item(key = "see_all_${bot.id}") {
                                    SeeAllRow(
                                        botId = bot.id,
                                        botName = bot.name,
                                        total = bot.sessions.total,
                                        onClick = { onOpenAllSessions(bot.id) },
                                        modifier = Modifier.animateItem(),
                                    )
                                }
                            }

                            item(key = "bot_pad_${bot.id}") {
                                Spacer(modifier = Modifier.height(10.dp))
                            }

                            // Releases the sticky header once this bot's children have scrolled past.
                            stickyHeader(key = "bot_end_${bot.id}") {
                                Spacer(modifier = Modifier.height(0.dp))
                            }
                        }
                    }
                }

                val homeUpdate = state.visibleHomeUpdate
                if (homeUpdate != null) {
                    item(key = "home_update_footer") {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(top = 12.dp)
                                .heightIn(min = 48.dp)
                                .clickable(role = Role.Button) { state.openUpdateSheet() }
                                .padding(horizontal = 20.dp)
                                .testTag("home_update_line"),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "Update available · ${homeUpdate.version}",
                                fontSize = 14.sp,
                                lineHeight = 20.sp,
                                fontWeight = OrtziWeights.Medium,
                                color = OrtziColors.Ink2,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }

    RowMenu(
        target = menuTarget,
        state = state,
        onDismiss = { menuTarget = null },
        onOpenConversation = onOpenConversation,
        onOpenDraft = onOpenDraft,
    )

    if (showGatewaySheet) {
        GatewaySheet(
            mode = state.sessionMode,
            versionName = state.installedVersionName,
            selfUpdateEnabled = state.selfUpdateEnabled,
            lastRecordingLine = state.lastRecordingLine,
            manualCheckState = state.manualUpdateCheckState,
            onCheckForUpdates = { state.checkForUpdates(userInitiated = true) },
            onOpenWhatsNew = {
                showGatewaySheet = false
                state.openWhatsNewFromSettings()
            },
            onDismiss = { showGatewaySheet = false },
            onDisconnect = { state.disconnect() },
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun HomeTopBar(
    connection: Connection?,
    onOpenSearch: () -> Unit,
    onOpenNewDraft: () -> Unit,
    onTitleLongPress: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(64.dp)
            .padding(start = 20.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val titleInteraction = remember { MutableInteractionSource() }
        Box(
            contentAlignment = Alignment.CenterStart,
            modifier = Modifier
                .weight(1f)
                .heightIn(min = 48.dp)
                .combinedClickable(
                    interactionSource = titleInteraction,
                    indication = null,
                    onClick = {},
                    onLongClick = onTitleLongPress,
                )
                .testTag("home_title"),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "Ortzi",
                    fontSize = 22.sp,
                    lineHeight = 28.sp,
                    fontWeight = OrtziWeights.BoldTitle,
                    letterSpacing = (-0.01).em,
                    color = OrtziColors.Ink,
                )
                ReturnSign(
                    connection = connection,
                    word = false,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
        }
        OrtziIconButton(
            resId = R.drawable.ic_search,
            contentDescription = "Search",
            onClick = onOpenSearch,
            iconSize = 22.dp,
            tint = OrtziColors.Ink,
            modifier = Modifier.testTag("home_search"),
        )
        OrtziIconButton(
            resId = R.drawable.ic_plus,
            contentDescription = "New session",
            onClick = onOpenNewDraft,
            iconSize = 22.dp,
            tint = OrtziColors.Ink,
            modifier = Modifier.testTag("home_plus"),
        )
    }
}

@Composable
private fun SharedFilesBanner(
    count: Int,
    text: String?,
    error: String?,
    onDiscard: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(OrtziColors.Sunk)
            .testTag("share_banner"),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .padding(start = 16.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .padding(vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                if (count > 0 || text != null) {
                    Text(
                        text = AttachmentPolicy.shareBannerLabel(count, text),
                        fontSize = 14.sp,
                        lineHeight = 19.sp,
                        fontWeight = OrtziWeights.Medium,
                        color = OrtziColors.Ink2,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (error != null) {
                    Text(
                        text = error,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Bad,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.testTag("share_banner_error"),
                    )
                }
            }
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .height(48.dp)
                    .clickable(role = Role.Button, onClick = onDiscard)
                    .padding(horizontal = 14.dp)
                    .testTag("share_discard"),
            ) {
                Text(
                    text = "Discard",
                    fontSize = 14.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Ink2,
                    maxLines = 1,
                )
            }
        }
        HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
    }
}

@Composable
private fun SectionHeading(title: String) {
    Text(
        text = title,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = OrtziWeights.MediumStrong,
        color = OrtziColors.Ink3,
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, top = 14.dp, end = 16.dp, bottom = 6.dp),
    )
}

@Composable
private fun NeedsYouItem(
    row: NeedsYouRow,
    nowMs: Long,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(start = 16.dp, top = 10.dp, end = 20.dp, bottom = 11.dp)
            .testTag("need_${row.conversationId}"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier.width(48.dp),
            contentAlignment = Alignment.Center,
        ) {
            BotFace(face = row.face, size = 22.dp)
        }
        Spacer(modifier = Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = row.asked,
                fontSize = 16.sp,
                lineHeight = 21.6.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.height(3.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                PathInline(
                    path = row.place,
                    fontSize = 14.sp,
                    color = OrtziColors.Ink3,
                )
                DotSeparator()
                Text(
                    text = Formatting.formatWaiting(row.sinceMs, nowMs),
                    fontSize = 14.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                )
            }
        }
        Spacer(modifier = Modifier.width(12.dp))
        Box(
            modifier = Modifier.width(20.dp),
            contentAlignment = Alignment.Center,
        ) {
            StatusMark(
                mark = Mark.NEEDS_YOU,
                modifier = Modifier.testTag("need_mark_${row.conversationId}"),
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun BotRowItem(
    bot: BotRow,
    open: Boolean,
    nowMs: Long,
    onOpenChat: () -> Unit,
    onLongPress: () -> Unit,
    onToggleOpen: () -> Unit,
) {
    val chat = bot.chat
    val highlightPreview = chat.mark == Mark.NEEDS_YOU ||
        (chat.mark != Mark.WORKING && chat.unread)
    val chevronRotation by animateFloatAsState(
        targetValue = if (open) -90f else 90f,
        animationSpec = tween(durationMillis = 200, easing = FastOutSlowInEasing),
        label = "bot_chevron_${bot.id}",
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(72.dp)
            .background(OrtziColors.Bg)
            .testTag("bot_row_${bot.id}"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .combinedClickable(
                    role = Role.Button,
                    onClick = onOpenChat,
                    onLongClick = onLongPress,
                )
                .padding(start = 16.dp, end = 2.dp)
                .testTag("bot_hit_${bot.id}"),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BotFace(face = bot.face, size = 48.dp)
            Spacer(modifier = Modifier.width(12.dp))
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.weight(1f),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Text(
                            text = bot.name,
                            fontSize = 16.5.sp,
                            lineHeight = 21.5.sp,
                            fontWeight = OrtziWeights.Medium,
                            color = OrtziColors.Ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (bot.pinned) {
                            OrtziIcon(
                                resId = R.drawable.ic_pin,
                                contentDescription = "Pinned",
                                size = 13.dp,
                                tint = OrtziColors.Ink3,
                                modifier = Modifier.testTag("bot_pin_${bot.id}"),
                            )
                        }
                    }
                    Text(
                        text = Formatting.formatRelativeTime(chat.timeMs, nowMs),
                        fontSize = 12.5.sp,
                        lineHeight = 16.sp,
                        color = OrtziColors.Ink3,
                        maxLines = 1,
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    val previewText = chat.preview.ifBlank { "No messages yet" }
                    Text(
                        text = previewText,
                        fontSize = 14.sp,
                        lineHeight = 19.sp,
                        color = if (highlightPreview && chat.preview.isNotBlank()) OrtziColors.Ink else OrtziColors.Ink3,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    if (chat.mark != Mark.NONE) {
                        Box(
                            modifier = Modifier.width(16.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            StatusMark(
                                mark = chat.mark,
                                modifier = Modifier.testTag("bot_mark_${bot.id}"),
                            )
                        }
                    }
                }
            }
        }

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .padding(end = 6.dp)
                .size(48.dp)
                .clip(CircleShape)
                .clickable(role = Role.Button, onClick = onToggleOpen)
                .semantics {
                    contentDescription = "Sessions of ${bot.name}"
                    stateDescription = if (open) "Expanded" else "Collapsed"
                }
                .testTag("bot_toggle_${bot.id}"),
        ) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .background(if (open) OrtziColors.Sel2 else OrtziColors.Sunk),
            ) {
                OrtziIcon(
                    resId = R.drawable.ic_chevron_right,
                    contentDescription = null,
                    size = 18.dp,
                    tint = if (open) OrtziColors.Ink else OrtziColors.Ink2,
                    modifier = Modifier.rotate(chevronRotation),
                )
            }
        }
    }
}

private fun hasSessionActivity(counts: SessionCounts): Boolean =
    counts.needsYou > 0u || counts.working > 0u || counts.unread > 0u

@Composable
private fun SessionWorkLine(
    botId: String,
    botName: String,
    counts: SessionCounts,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp)
            .semantics { contentDescription = "Show the sessions of $botName" }
            .testTag("else_$botId"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Text(
            text = "Sessions",
            fontSize = 13.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink3,
            modifier = Modifier.padding(end = 3.dp),
        )
        var shownAny = false
        if (counts.needsYou > 0u) {
            shownAny = true
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                StatusMark(mark = Mark.NEEDS_YOU, dotSize = 5.dp)
                Text(
                    text = "${counts.needsYou} needs you",
                    fontSize = 13.sp,
                    color = OrtziColors.Ink2,
                    maxLines = 1,
                )
            }
        }
        if (counts.working > 0u) {
            if (shownAny) DotSeparator()
            shownAny = true
            Text(
                text = "${counts.working} working",
                fontSize = 13.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
            )
        }
        if (counts.unread > 0u) {
            if (shownAny) DotSeparator()
            Text(
                text = "${counts.unread} unread",
                fontSize = 13.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun NewSessionRow(
    botId: String,
    botName: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(start = 53.dp, end = 20.dp)
            .semantics { contentDescription = "New session in $botName" }
            .testTag("new_session_$botId"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(7.dp),
    ) {
        OrtziIcon(
            resId = R.drawable.ic_plus,
            contentDescription = null,
            size = 16.dp,
            tint = OrtziColors.Ink3,
        )
        Text(
            text = "New session",
            fontSize = 15.sp,
            color = OrtziColors.Ink3,
            maxLines = 1,
        )
    }
}

/** A project in the short list of an open bot. It does not collapse: "See all" has that. */
@Composable
private fun SessionGroupHeader(
    botName: String,
    group: SessionGroup,
    projectKey: String,
    onNewSession: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(48.dp)
            .padding(start = SessionTextStart, end = if (group.projectId == null) 20.dp else 0.dp)
            .testTag("project_row_$projectKey"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = group.name,
            fontSize = 13.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink3,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (group.projectId != null) {
            ProjectPlus(
                botName = botName,
                projectName = group.name,
                projectKey = projectKey,
                onClick = onNewSession,
            )
        }
    }
}

@Composable
private fun SeeAllRow(
    botId: String,
    botName: String,
    total: UInt,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(start = SessionTextStart, end = 22.dp)
            .semantics { contentDescription = "See all sessions of $botName" }
            .testTag("see_all_$botId"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(
            text = "See all",
            fontSize = 15.sp,
            color = OrtziColors.Ink2,
            maxLines = 1,
        )
        if (total > 0u) {
            Text(
                text = total.toString(),
                fontSize = 13.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
            )
        }
        Spacer(modifier = Modifier.weight(1f))
        OrtziIcon(
            resId = R.drawable.ic_chevron_right,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink3,
        )
    }
}

/// A row of "Pinned": it stands outside its project, so the bot's face says whose it is.
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PinnedRowItem(
    row: PinnedRow,
    onClick: () -> Unit,
    onLongPress: () -> Unit,
) {
    val session = row.session
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .combinedClickable(
                role = Role.Button,
                onClick = onClick,
                onLongClick = onLongPress,
            )
            .padding(start = 16.dp, end = 20.dp)
            .testTag("pin_${session.conversationId}"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier.width(48.dp),
            contentAlignment = Alignment.Center,
        ) {
            BotFace(face = row.face, size = 22.dp)
        }
        Spacer(modifier = Modifier.width(12.dp))
        SessionTitle(session = session, modifier = Modifier.weight(1f))
        if (session.mark != Mark.NONE) {
            Spacer(modifier = Modifier.width(12.dp))
            Box(
                modifier = Modifier.width(20.dp),
                contentAlignment = Alignment.Center,
            ) {
                StatusMark(
                    mark = session.mark,
                    modifier = Modifier.testTag("pin_mark_${session.conversationId}"),
                )
            }
        }
    }
}

@Composable
private fun DotSeparator() {
    Canvas(modifier = Modifier.size(2.dp)) {
        drawCircle(color = OrtziColors.Ink3.copy(alpha = 0.7f))
    }
}
