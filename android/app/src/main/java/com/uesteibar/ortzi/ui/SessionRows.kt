package com.uesteibar.ortzi.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import kotlinx.coroutines.delay
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.SessionRow

/** The time that the ages in a list are counted from. */
@Composable
internal fun rememberNowMs(): Long {
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    return nowMs
}

/** The swipes that every row of a session has: to the left archives, to the right moves the mark. */
@Composable
internal fun SwipeableSession(
    rowKey: String,
    session: SessionRow,
    state: OrtziState,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    SwipeableHomeRow(
        rowKey = rowKey,
        canArchive = session.archive.allowed,
        unread = session.unread,
        onArchiveCommit = { onResult ->
            state.archiveConversation(session.conversationId, session.title, onResult)
        },
        onArchiveRefused = { state.archiveConversation(session.conversationId, session.title) },
        onToggleUnread = { state.toggleUnread(session.conversationId, session.unread) },
        modifier = modifier,
        content = content,
    )
}

internal fun sessionMenu(session: SessionRow, face: Face) = RowMenuTarget.Session(
    conversationId = session.conversationId,
    title = session.title,
    face = face,
    unread = session.unread,
    archive = session.archive,
    pin = session.pin,
)

/** A session under its project, on the home and in "See all". */
@Composable
internal fun SessionListRow(
    session: SessionRow,
    state: OrtziState,
    textStart: Dp,
    onClick: () -> Unit,
    onLongPress: () -> Unit,
    modifier: Modifier = Modifier,
    time: String? = null,
) {
    SwipeableSession(
        rowKey = "ses_${session.conversationId}",
        session = session,
        state = state,
        modifier = modifier,
    ) {
        SessionRowItem(
            session = session,
            textStart = textStart,
            time = time,
            onClick = onClick,
            onLongPress = onLongPress,
        )
    }
}

/** The sheet of the row that he held, and the dialog that its "Rename" opens. */
@Composable
internal fun RowMenu(
    target: RowMenuTarget?,
    state: OrtziState,
    onDismiss: () -> Unit,
    onOpenConversation: (String) -> Unit,
    onOpenDraft: (PlaceRef) -> Unit,
) {
    var renameTarget by remember { mutableStateOf<Pair<String, String>?>(null) }
    if (target != null) {
        RowMenuSheet(
            target = target,
            onDismiss = onDismiss,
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
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun SessionRowItem(
    session: SessionRow,
    textStart: Dp,
    time: String?,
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
            .padding(start = textStart, end = 20.dp)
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
        } else if (time != null) {
            Text(
                text = time,
                fontSize = 12.5.sp,
                lineHeight = 16.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
                modifier = Modifier.testTag("session_time_${session.conversationId}"),
            )
        }
    }
}

@Composable
internal fun SessionTitle(session: SessionRow, modifier: Modifier = Modifier) {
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
