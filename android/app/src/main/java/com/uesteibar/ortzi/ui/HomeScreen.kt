package com.uesteibar.ortzi.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.animateDpAsState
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
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.AlloChatFontFamily
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziRadii
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Retry
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.NeedsYouRow
import uniffi.ortzi_core.PinnedRow
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.QuotaBlock
import uniffi.ortzi_core.SessionGroup

/** Where the text under an open bot starts: under the name of the bot. */
private val SessionTextStart = 76.dp

private val BotAvatarSize = 44.dp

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
    var showNotificationsSheet by remember { mutableStateOf(false) }
    var showQuota by remember { mutableStateOf(false) }
    val notificationPermissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        state.onNotificationPermissionResult(granted)
    }
    val quota = roster?.quota.orEmpty()
    val nowMs = rememberNowMs()
    // After a sign-in the bots come in one after the other; a start with the last list stands still.
    val arrival = rememberBotsArrival(state.botsArrive && !roster?.bots.isNullOrEmpty()) {
        state.botsArrive = false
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
                quota = quota,
                onOpenQuota = { showQuota = true },
                onOpenSearch = onOpenSearch,
                onOpenNewDraft = onOpenNewDraft,
                onTitleLongPress = { showGatewaySheet = true },
            )
            ConnectionBanner(connection = roster?.connection, onRetry = state::retryConnection)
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
            val asked = remember(roster?.needsYou) {
                roster?.needsYou.orEmpty().associate { it.conversationId to it.asked }
            }

            LazyColumn(
                state = listState,
                modifier = Modifier
                    .fillMaxSize()
                    .navigationBarsPadding()
                    .testTag("home_list"),
                contentPadding = PaddingValues(bottom = 32.dp),
            ) {
                // A list at its top holds on to its first item. This one is always there, so that what
                // comes above the bots ("Needs you", "Pinned") comes in sight.
                item(key = "home_top") {
                    Spacer(modifier = Modifier.height(1.dp))
                }
                // The place of each row as the bots arrive.
                var order = 0

                if (state.showPushPermissionCard) {
                    item(key = "push_permission_card") {
                        PushPermissionCard(
                            onTurnOn = {
                                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                                    notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                                } else {
                                    state.onNotificationPermissionResult(true)
                                }
                            },
                            onNotNow = { state.dismissPushPermissionCard() },
                            modifier = homeRowMotion(),
                        )
                    }
                }

                if (roster != null && roster.needsYou.isNotEmpty()) {
                    val heading = order++
                    item(key = "sec_needs_you") {
                        SectionHeading("Needs you", modifier = homeRowMotion().arriving(arrival, heading))
                    }
                    val from = order
                    order += roster.needsYou.size
                    itemsIndexed(
                        items = roster.needsYou,
                        key = { _, row -> "need_${row.conversationId}" },
                    ) { index, row ->
                        NeedsYouItem(
                            row = row,
                            nowMs = nowMs,
                            first = index == 0,
                            last = index == roster.needsYou.lastIndex,
                            onClick = { onOpenConversation(row.conversationId) },
                            signs = arrival.signs,
                            modifier = homeRowMotion().arriving(arrival, from + index),
                        )
                    }
                }

                if (roster != null && roster.pinned.isNotEmpty()) {
                    val heading = order++
                    item(key = "sec_pinned") {
                        SectionHeading("Pinned", modifier = homeRowMotion().arriving(arrival, heading))
                    }
                    val from = order
                    order += roster.pinned.size
                    itemsIndexed(
                        items = roster.pinned,
                        key = { _, row -> "pin_${row.session.conversationId}" },
                    ) { index, row ->
                        val session = row.session
                        SwipeableSession(
                            rowKey = "pin_${session.conversationId}",
                            session = session,
                            state = state,
                            modifier = homeRowMotion().arriving(arrival, from + index),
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
                            // A press of "Retry" on a first start, before any list, is connecting too.
                            val connecting = roster.connection?.state == ConnectionState.CONNECTING ||
                                roster.connection?.retry == Retry.TRYING
                            val emptyText = if (connecting) {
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
                        val heading = order++
                        item(key = "sec_bots") {
                            SectionHeading("Bots", modifier = homeRowMotion().arriving(arrival, heading))
                        }
                    }

                    roster.bots.forEachIndexed { index, bot ->
                        val at = order++
                        val open = bot.id in state.openBots
                        // Also when closed, so that the row stays the same one when it opens.
                        // The header of the next bot releases it.
                        stickyHeader(key = "bot_${bot.id}") {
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
                                // A bot that moves up passes over the others, not under them.
                                modifier = homeRowMotion()
                                    .zIndex((roster.bots.size - index).toFloat())
                                    .arriving(arrival, at),
                            ) {
                                BotRowItem(
                                    bot = bot,
                                    asked = asked[bot.chat.conversationId],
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
                                    signs = arrival.signs,
                                )
                            }
                        }

                        if (open) {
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
                                        modifier = homeRowMotion(),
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
                                        modifier = homeRowMotion(),
                                    )
                                }
                            }

                            // Only when a session of the bot is not in the rows above.
                            if (bot.shortList.sumOf { it.sessions.size }.toUInt() < bot.sessions.total) {
                                item(key = "see_all_${bot.id}") {
                                    SeeAllRow(
                                        botId = bot.id,
                                        botName = bot.name,
                                        total = bot.sessions.total,
                                        onClick = { onOpenAllSessions(bot.id) },
                                        modifier = homeRowMotion(),
                                    )
                                }
                            }

                            item(key = "new_session_${bot.id}") {
                                NewSessionRow(
                                    botId = bot.id,
                                    botName = bot.name,
                                    onClick = { onOpenDraft(PlaceRef(botId = bot.id, projectId = null)) },
                                    modifier = homeRowMotion(),
                                )
                            }

                            item(key = "bot_pad_${bot.id}") {
                                Spacer(modifier = homeRowMotion().height(10.dp))
                            }
                        }
                        // Releases the row of the last bot, once what is under it has scrolled past.
                        if (index == roster.bots.lastIndex) {
                            stickyHeader(key = "bots_end") {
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
            notificationsOn = state.notificationsRowOn,
            lastRecordingLine = state.lastRecordingLine,
            manualCheckState = state.manualUpdateCheckState,
            onOpenNotifications = {
                showGatewaySheet = false
                showNotificationsSheet = true
            },
            onCheckForUpdates = { state.checkForUpdates(userInitiated = true) },
            onOpenWhatsNew = {
                showGatewaySheet = false
                state.openWhatsNewFromSettings()
            },
            onDismiss = { showGatewaySheet = false },
            onDisconnect = { state.disconnect() },
        )
    }
    if (showNotificationsSheet) {
        NotificationsSheet(
            state = state,
            onDismiss = { showNotificationsSheet = false },
        )
    }
    if (showQuota) QuotaSheet(quota, onOpen = state::refreshQuota, onDismiss = { showQuota = false })
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun HomeTopBar(
    connection: Connection?,
    quota: List<QuotaBlock>,
    onOpenQuota: () -> Unit,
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
                    fontFamily = AlloChatFontFamily,
                    fontWeight = OrtziWeights.Strong,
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
        if (quota.isNotEmpty()) QuotaMeter(quota, onOpenQuota)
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

/** How a row of the home comes, goes and moves to its new place. */
@Composable
private fun LazyItemScope.homeRowMotion(): Modifier = Modifier.animateItem(
    fadeInSpec = RowFade,
    placementSpec = RowMove,
    fadeOutSpec = RowFade,
)

private val RowFade = tween<Float>(OrtziMotion.ROW_MS, easing = OrtziMotion.Out)
private val RowMove = tween<IntOffset>(OrtziMotion.ROW_MS, easing = OrtziMotion.Out)

@Composable
private fun SectionHeading(title: String, modifier: Modifier = Modifier) {
    Text(
        text = title,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = OrtziWeights.Medium,
        color = OrtziColors.Ink3,
        modifier = modifier
            .fillMaxWidth()
            // It covers the tray when it slides over it.
            .background(OrtziColors.Bg)
            .padding(start = 20.dp, top = 10.dp, end = 20.dp, bottom = 4.dp),
    )
}

/** A request, on its part of the one grey tray: the first and the last row have the tray's corners. */
@Composable
private fun NeedsYouItem(
    row: NeedsYouRow,
    nowMs: Long,
    first: Boolean,
    last: Boolean,
    onClick: () -> Unit,
    signs: Boolean = true,
    modifier: Modifier = Modifier,
) {
    val corner = tween<Dp>(OrtziMotion.ROW_MS, easing = OrtziMotion.Out)
    val top by animateDpAsState(if (first) OrtziRadii.Tray else 0.dp, corner, label = "tray_top")
    val bottom by animateDpAsState(if (last) OrtziRadii.Tray else 0.dp, corner, label = "tray_bottom")
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(start = 12.dp, end = 12.dp, top = if (first) 2.dp else 0.dp, bottom = if (last) 8.dp else 0.dp)
            .background(
                OrtziColors.Sunk,
                RoundedCornerShape(topStart = top, topEnd = top, bottomEnd = bottom, bottomStart = bottom),
            )
            .padding(start = 4.dp, end = 4.dp, top = if (first) 4.dp else 0.dp, bottom = if (last) 4.dp else 0.dp)
            .clip(RoundedCornerShape(OrtziRadii.Tray - 4.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp)
            .testTag("need_${row.conversationId}"),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        BotFace(face = row.face, size = 30.dp, mark = if (signs) Mark.NEEDS_YOU else Mark.NONE)
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = row.asked,
                fontSize = 15.5.sp,
                lineHeight = 21.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.height(2.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                PathInline(
                    path = row.place,
                    fontSize = 13.sp,
                    color = OrtziColors.Ink3,
                )
                DotSeparator()
                Text(
                    text = Formatting.formatWaiting(row.sinceMs, nowMs),
                    fontSize = 13.sp,
                    lineHeight = 17.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                )
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun BotRowItem(
    bot: BotRow,
    asked: String?,
    open: Boolean,
    nowMs: Long,
    onOpenChat: () -> Unit,
    onLongPress: () -> Unit,
    onToggleOpen: () -> Unit,
    /** False while the bots arrive: the sign waits in its corner. */
    signs: Boolean = true,
) {
    val chat = bot.chat
    val strong = chat.mark == Mark.NEEDS_YOU || chat.mark == Mark.UNREAD
    val preview = asked?.takeIf { chat.mark == Mark.NEEDS_YOU } ?: chat.preview

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(70.dp)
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
                .padding(start = 20.dp, end = 6.dp)
                .testTag("bot_hit_${bot.id}"),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BotFace(face = bot.face, size = BotAvatarSize, mark = if (signs) chat.mark else Mark.NONE)
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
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
                            lineHeight = 23.sp,
                            fontWeight = if (strong) OrtziWeights.Strong else OrtziWeights.Medium,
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
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                        color = OrtziColors.Ink3,
                        maxLines = 1,
                    )
                }
                Text(
                    text = preview.ifBlank { "No messages yet" },
                    fontSize = 14.5.sp,
                    lineHeight = 20.sp,
                    color = if (strong && preview.isNotBlank()) OrtziColors.Ink else OrtziColors.Ink3,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        SessionsToggle(bot = bot, open = open, onToggleOpen = onToggleOpen)
    }
}

/** Opens the bot in place. While it is closed, the number of its sessions stands over the chevron. */
@Composable
private fun SessionsToggle(
    bot: BotRow,
    open: Boolean,
    onToggleOpen: () -> Unit,
) {
    val number = SessionNumber.of(bot.sessions)
    // The number that goes is still to be seen while it goes.
    var lastNumber by remember { mutableStateOf(number) }
    if (number != null && number != lastNumber) lastNumber = number
    val change = tween<Float>(OrtziMotion.CHANGE_MS, easing = OrtziMotion.Out)
    val turn = animateFloatAsState(if (open) 180f else 0f, change, label = "bot_chevron")
    val wanted = number != null && !open
    val numberShown = animateFloatAsState(if (wanted) 1f else 0f, change, label = "bot_number")
    // Gone once it cannot be seen: the dots of work would go on asking for frames.
    val stillSeen by remember { derivedStateOf { numberShown.value > 0f } }

    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .padding(end = 8.dp)
            .size(48.dp)
            .clip(CircleShape)
            .clickable(role = Role.Button, onClick = onToggleOpen)
            .semantics {
                contentDescription = SessionNumber.spoken(bot.name, bot.sessions)
                stateDescription = if (open) "Expanded" else "Collapsed"
            }
            .testTag("bot_toggle_${bot.id}"),
    ) {
        OrtziIcon(
            resId = R.drawable.ic_chevron_down,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink4,
            modifier = Modifier.graphicsLayer {
                rotationZ = turn.value
                alpha = 1f - numberShown.value
            },
        )
        lastNumber?.takeIf { wanted || stillSeen }?.let {
            SessionMark(
                number = it,
                modifier = Modifier
                    // The target says the number, and more.
                    .clearAndSetSemantics {}
                    .graphicsLayer {
                        alpha = numberShown.value
                        val size = 0.7f + 0.3f * numberShown.value
                        scaleX = size
                        scaleY = size
                    },
            )
        }
    }
}

@Composable
private fun NewSessionRow(
    botId: String,
    botName: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(start = 53.dp, end = 24.dp)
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
            .padding(start = SessionTextStart, end = if (group.projectId == null) 24.dp else 0.dp)
            .testTag("project_row_$projectKey"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = group.name,
            fontSize = 13.sp,
            fontWeight = OrtziWeights.Medium,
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
            .padding(start = SessionTextStart, end = 24.dp)
            .semantics { contentDescription = "See all sessions of $botName" }
            .testTag("see_all_$botId"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(
            text = "See all",
            fontSize = 15.sp,
            color = OrtziColors.Ink3,
            maxLines = 1,
        )
        Text(
            text = total.toString(),
            fontSize = 13.sp,
            color = OrtziColors.Ink3,
            maxLines = 1,
        )
        Spacer(modifier = Modifier.weight(1f))
        OrtziIcon(
            resId = R.drawable.ic_chevron_right,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink4,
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
            .padding(start = 20.dp, end = 24.dp)
            .testTag("pin_${session.conversationId}"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier.width(BotAvatarSize),
            contentAlignment = Alignment.Center,
        ) {
            BotFace(face = row.face, size = 22.dp)
        }
        Spacer(modifier = Modifier.width(12.dp))
        SessionTitle(session = session, modifier = Modifier.weight(1f))
        SignMark(mark = session.mark, startGap = 12.dp)
    }
}

@Composable
private fun DotSeparator() {
    Canvas(modifier = Modifier.size(2.dp)) {
        drawCircle(color = OrtziColors.Ink3.copy(alpha = 0.7f))
    }
}
