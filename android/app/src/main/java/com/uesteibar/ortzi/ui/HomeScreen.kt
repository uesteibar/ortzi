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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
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
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.NeedsYouRow
import uniffi.ortzi_core.PinnedRow
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.ProjectRow
import uniffi.ortzi_core.SessionCounts
import uniffi.ortzi_core.SessionRow

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun HomeScreen(
    state: OrtziState,
    onOpenConversation: (String) -> Unit,
    onOpenSearch: () -> Unit,
    onOpenDraft: (PlaceRef) -> Unit,
    onOpenNewDraft: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val roster = state.roster
    var menuTarget by remember { mutableStateOf<RowMenuTarget?>(null) }
    var renameTarget by remember { mutableStateOf<Pair<String, String>?>(null) }
    var showGatewaySheet by remember { mutableStateOf(false) }
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000L)
            nowMs = System.currentTimeMillis()
        }
    }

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
            if (state.sharedIncomingFiles.isNotEmpty() || state.sharedIncomingError != null) {
                SharedFilesBanner(
                    count = state.sharedIncomingFiles.size,
                    error = state.sharedIncomingError,
                    onDiscard = { state.discardSharedFiles() },
                )
            }

            val listState = rememberLazyListState()
            val hasPinned = roster?.pinned?.isNotEmpty() == true
            // A list at its top holds on to its first row: "Pinned" would appear above it, out of sight.
            // An effect, to run before this change is measured.
            DisposableEffect(hasPinned) {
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
                        SwipeableHomeRow(
                            rowKey = "pin_${session.conversationId}",
                            canArchive = session.archive.allowed,
                            unread = session.unread,
                            onArchiveCommit = { onResult ->
                                state.archiveConversation(session.conversationId, session.title, onResult)
                            },
                            onArchiveRefused = {
                                state.archiveConversation(session.conversationId, session.title)
                            },
                            onToggleUnread = {
                                state.toggleUnread(session.conversationId, session.unread)
                            },
                            modifier = Modifier.animateItem(),
                        ) {
                            PinnedRowItem(
                                row = row,
                                onClick = { onOpenConversation(session.conversationId) },
                                onLongPress = {
                                    menuTarget = RowMenuTarget.Session(
                                        conversationId = session.conversationId,
                                        title = session.title,
                                        face = row.face,
                                        unread = session.unread,
                                        archive = session.archive,
                                        pin = session.pin,
                                    )
                                },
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

                            if (bot.projects.isEmpty()) {
                                item(key = "no_sessions_${bot.id}") {
                                    Text(
                                        text = "No sessions yet",
                                        fontSize = 14.sp,
                                        lineHeight = 20.sp,
                                        color = OrtziColors.Ink3,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(start = 53.dp, end = 20.dp, top = 4.dp, bottom = 6.dp)
                                            .testTag("no_sessions_${bot.id}"),
                                    )
                                }
                            }

                            bot.projects.forEach { project ->
                                val projectKey = Formatting.projectKey(bot.id, project.id)
                                val collapsed = state.isProjectCollapsed(bot.id, project.id)
                                val showingAll = state.isProjectShowingAll(bot.id, project.id)

                                item(key = "proj_${projectKey}") {
                                    ProjectHeaderRow(
                                        botName = bot.name,
                                        project = project,
                                        projectKey = projectKey,
                                        collapsed = collapsed,
                                        onToggleCollapse = {
                                            state.toggleProjectCollapsed(bot.id, project.id)
                                        },
                                        onNewSession = {
                                            onOpenDraft(PlaceRef(botId = bot.id, projectId = project.id))
                                        },
                                    )
                                }

                                if (!collapsed) {
                                    val shortList = project.sessions.filter { it.inShortList }
                                    val restList = project.sessions.filter { !it.inShortList }

                                    items(
                                        items = shortList,
                                        key = { "ses_${it.conversationId}" },
                                    ) { session ->
                                        SwipeableHomeRow(
                                            rowKey = "ses_${session.conversationId}",
                                            canArchive = session.archive.allowed,
                                            unread = session.unread,
                                            onArchiveCommit = { onResult ->
                                                state.archiveConversation(session.conversationId, session.title, onResult)
                                            },
                                            onArchiveRefused = {
                                                state.archiveConversation(session.conversationId, session.title)
                                            },
                                            onToggleUnread = {
                                                state.toggleUnread(session.conversationId, session.unread)
                                            },
                                            modifier = Modifier.animateItem(),
                                        ) {
                                            SessionRowItem(
                                                session = session,
                                                onClick = { onOpenConversation(session.conversationId) },
                                                onLongPress = {
                                                    menuTarget = RowMenuTarget.Session(
                                                        conversationId = session.conversationId,
                                                        title = session.title,
                                                        face = bot.face,
                                                        unread = session.unread,
                                                        archive = session.archive,
                                                        pin = session.pin,
                                                    )
                                                },
                                            )
                                        }
                                    }

                                    if (restList.isNotEmpty()) {
                                        item(key = "more_${projectKey}") {
                                            ShowAllSessionsRow(
                                                total = project.count,
                                                showingAll = showingAll,
                                                onClick = {
                                                    state.toggleProjectShowAll(bot.id, project.id)
                                                },
                                            )
                                        }
                                        if (showingAll) {
                                            items(
                                                items = restList,
                                                key = { "ses_rest_${it.conversationId}" },
                                            ) { session ->
                                                SwipeableHomeRow(
                                                    rowKey = "ses_${session.conversationId}",
                                                    canArchive = session.archive.allowed,
                                                    unread = session.unread,
                                                    onArchiveCommit = {
                                                        state.archiveConversation(session.conversationId, session.title)
                                                    },
                                                    onArchiveRefused = {
                                                        state.archiveConversation(session.conversationId, session.title)
                                                    },
                                                    onToggleUnread = {
                                                        state.toggleUnread(session.conversationId, session.unread)
                                                    },
                                                    modifier = Modifier.animateItem(),
                                                ) {
                                                    SessionRowItem(
                                                        session = session,
                                                        onClick = { onOpenConversation(session.conversationId) },
                                                        onLongPress = {
                                                            menuTarget = RowMenuTarget.Session(
                                                                conversationId = session.conversationId,
                                                                title = session.title,
                                                                face = bot.face,
                                                                unread = session.unread,
                                                                archive = session.archive,
                                                                pin = session.pin,
                                                            )
                                                        },
                                                    )
                                                }
                                            }
                                        }
                                    }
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

    val activeMenu = menuTarget
    if (activeMenu != null) {
        RowMenuSheet(
            target = activeMenu,
            onDismiss = { menuTarget = null },
            onOpenConversation = onOpenConversation,
            onToggleUnread = { id, unread -> state.toggleUnread(id, unread) },
            onTogglePin = { botId -> state.togglePinBot(botId) },
            onSetSessionPinned = { id, pinned -> state.setSessionPinned(id, pinned) },
            onRename = { id, title -> renameTarget = id to title },
            onArchive = { id, title -> state.archiveConversation(id, title) },
            onNewSession = onOpenDraft,
        )
    }

    val activeRename = renameTarget
    if (activeRename != null) {
        RenameSessionDialog(
            conversationId = activeRename.first,
            initialTitle = activeRename.second,
            onDismiss = { renameTarget = null },
            onConfirm = { nextTitle ->
                renameTarget = null
                state.renameSession(activeRename.first, nextTitle)
            },
        )
    }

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
                if (count > 0) {
                    Text(
                        text = AttachmentPolicy.shareBannerLabel(count),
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

@Composable
private fun ProjectHeaderRow(
    botName: String,
    project: ProjectRow,
    projectKey: String,
    collapsed: Boolean,
    onToggleCollapse: () -> Unit,
    onNewSession: () -> Unit,
) {
    val chevronRotation by animateFloatAsState(
        targetValue = if (collapsed) 0f else 90f,
        animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
        label = "project_chevron_$projectKey",
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .testTag("project_row_$projectKey"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .height(48.dp)
                .clickable(role = Role.Button, onClick = onToggleCollapse)
                .padding(start = 54.dp, end = 4.dp)
                .semantics {
                    stateDescription = if (collapsed) "Collapsed" else "Expanded"
                }
                .testTag("project_toggle_$projectKey"),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            OrtziIcon(
                resId = R.drawable.ic_chevron_right,
                contentDescription = null,
                size = 14.dp,
                tint = OrtziColors.ChevronMuted,
                modifier = Modifier
                    .padding(end = 3.dp)
                    .rotate(chevronRotation),
            )
            Text(
                text = project.name,
                fontSize = 13.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = project.count.toString(),
                fontSize = 12.5.sp,
                fontWeight = OrtziWeights.Regular,
                color = OrtziColors.Ink3,
                maxLines = 1,
            )
            if (collapsed && project.mark != Mark.NONE) {
                Box(
                    modifier = Modifier.padding(start = 4.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    StatusMark(
                        mark = project.mark,
                        modifier = Modifier.testTag("project_mark_$projectKey"),
                    )
                }
            }
        }

        if (project.id != null) {
            OrtziIconButton(
                resId = R.drawable.ic_plus,
                contentDescription = "New session in $botName › ${project.name}",
                onClick = onNewSession,
                iconSize = 18.dp,
                tint = OrtziColors.Ink3,
                modifier = Modifier
                    .padding(end = 6.dp)
                    .testTag("project_plus_$projectKey"),
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun SessionRowItem(
    session: SessionRow,
    onClick: () -> Unit,
    onLongPress: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .combinedClickable(
                role = Role.Button,
                onClick = onClick,
                onLongClick = onLongPress,
            )
            .padding(start = 76.dp, end = 20.dp)
            .testTag("session_${session.conversationId}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            modifier = Modifier.weight(1f),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            SessionTitle(session = session, modifier = Modifier.weight(1f, fill = false))
            if (session.pin.pinned) {
                OrtziIcon(
                    resId = R.drawable.ic_pin,
                    contentDescription = "Pinned",
                    size = 13.dp,
                    tint = OrtziColors.Ink3,
                    modifier = Modifier.testTag("session_pin_${session.conversationId}"),
                )
            }
        }
        if (session.mark != Mark.NONE) {
            Box(
                modifier = Modifier.width(20.dp),
                contentAlignment = Alignment.Center,
            ) {
                StatusMark(
                    mark = session.mark,
                    modifier = Modifier.testTag("session_mark_${session.conversationId}"),
                )
            }
        }
    }
}

@Composable
private fun SessionTitle(session: SessionRow, modifier: Modifier = Modifier) {
    val parts = remember(session.title) { Formatting.splitSessionTitle(session.title) }
    val titleColor = if (session.mark != Mark.NONE) OrtziColors.Ink else OrtziColors.Ink2
    Text(
        text = buildAnnotatedString {
            if (parts.key != null) {
                withStyle(SpanStyle(color = OrtziColors.Ink3)) {
                    append(parts.key)
                    append("  ")
                }
            }
            withStyle(SpanStyle(color = titleColor)) {
                append(parts.title)
            }
        },
        fontSize = 15.sp,
        lineHeight = 20.sp,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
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
private fun ShowAllSessionsRow(
    total: UInt,
    showingAll: Boolean,
    onClick: () -> Unit,
) {
    val chevronRotation by animateFloatAsState(
        targetValue = if (showingAll) 180f else 0f,
        animationSpec = tween(durationMillis = 200, easing = FastOutSlowInEasing),
        label = "show_all_chevron",
    )
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(start = 76.dp, end = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            text = if (showingAll) "Show less" else "All $total",
            fontSize = 14.sp,
            color = OrtziColors.Ink3,
            maxLines = 1,
        )
        OrtziIcon(
            resId = R.drawable.ic_chevron_down,
            contentDescription = null,
            size = 14.dp,
            tint = OrtziColors.Ink3,
            modifier = Modifier.rotate(chevronRotation),
        )
    }
}

@Composable
private fun DotSeparator() {
    Canvas(modifier = Modifier.size(2.dp)) {
        drawCircle(color = OrtziColors.Ink3.copy(alpha = 0.7f))
    }
}
