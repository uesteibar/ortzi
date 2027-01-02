package com.uesteibar.ortzi.ui

import android.Manifest
import android.view.KeyEvent
import android.os.SystemClock
import androidx.annotation.DrawableRes
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.key
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.input.key.onPreInterceptKeyBeforeSoftKeyboard
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.TextUnit
import uniffi.ortzi_core.SlashList
import uniffi.ortzi_core.SlashRow
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.util.lerp
import androidx.compose.ui.zIndex
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.ComposerActionMode
import com.uesteibar.ortzi.ComposerPolicy
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.ModelSelector
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.PendingSend
import com.uesteibar.ortzi.PendingSendPayload
import com.uesteibar.ortzi.PendingSendStatus
import com.uesteibar.ortzi.PickedAttachment
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.SessionMode
import com.uesteibar.ortzi.TranscriptEmptyPolicy
import com.uesteibar.ortzi.TranscriptEmptyState
import com.uesteibar.ortzi.TranscriptScrollPolicy
import com.uesteibar.ortzi.TranscriptTimeDragMath
import com.uesteibar.ortzi.VoiceRecordingMath
import com.uesteibar.ortzi.VoiceRecordingPhase
import com.uesteibar.ortzi.VoiceRecordingUiState
import com.uesteibar.ortzi.VoiceTarget
import com.uesteibar.ortzi.theme.AlloChatFontFamily
import com.uesteibar.ortzi.theme.AlloFontFamily
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziRadii
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlin.math.abs
import uniffi.ortzi_core.Approvals
import uniffi.ortzi_core.ProviderSign
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationKind
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.Part
import uniffi.ortzi_core.Queue
import uniffi.ortzi_core.Request

@Composable
fun ChatScreen(
    conversation: Conversation,
    state: OrtziState,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var openPeerIds by remember(conversation.id) { mutableStateOf(emptySet<String>()) }
    val onTogglePeer = remember(conversation.id) {
        { itemId: String ->
            openPeerIds = if (itemId in openPeerIds) {
                openPeerIds - itemId
            } else {
                openPeerIds + itemId
            }
        }
    }

    val liveStatus = remember(conversation.items, conversation.status) {
        conversation.status?.takeUnless { staysIn(conversation.items, it) }
    }
    // The status line of a turn that ends leaves in place; a chat that opens has none to leave.
    val shownStatus = rememberLeaving(liveStatus, conversation.id, OrtziMotion.CHANGE_MS)
    val status = shownStatus?.value
    val arrivals = remember(conversation.id) { Arrivals(conversation.items) }
    arrivals.see(conversation.items) { item ->
        when {
            state.settledItemIds.remove(item.id) -> Move.Settled
            item.id !in conversation.came -> null
            item.body is ItemBody.User -> Move.Sent
            item.body is ItemBody.Receipt -> Move.Receipt
            item.body is ItemBody.Worked || item.body is ItemBody.Failed -> Move.Worked
            else -> null
        }
    }
    val pendingSends = state.pendingSendsForConversation(conversation.id)
    val loadingOlder = state.loadingOlderConversationId == conversation.id
    val isGateway = state.sessionMode is SessionMode.Gateway
    val isOnline = !state.roster?.connection.isAway
    var settledEmpty by remember(conversation.id) { mutableStateOf(false) }

    LaunchedEffect(
        conversation.id,
        isGateway,
        isOnline,
        conversation.items.isEmpty(),
        pendingSends.isEmpty(),
        status == null,
    ) {
        if (isGateway &&
            !conversation.id.startsWith("chat:") &&
            isOnline &&
            conversation.items.isEmpty() &&
            pendingSends.isEmpty() &&
            status == null
        ) {
            delay(TranscriptEmptyPolicy.SETTLE_DELAY_MS)
            settledEmpty = true
        } else {
            settledEmpty = false
        }
    }

    val emptyState = TranscriptEmptyPolicy.resolve(
        itemCount = conversation.items.size + pendingSends.size,
        hasStatus = status != null,
        isGateway = isGateway,
        conversationId = conversation.id,
        settledEmpty = settledEmpty,
    )

    val density = LocalDensity.current
    val atBottomSlopPx = with(density) { TranscriptScrollPolicy.AT_BOTTOM_SLOP_DP.dp.roundToPx() }
    val dayClock = rememberDayClock()
    val dayStarts = remember(conversation.items, dayClock.zone) {
        Formatting.dayStarts(conversation.items.map { it.timeMs }, dayClock.zone)
    }
    // Whether what is being sent is the first thing of today.
    val pendingStartsDay = conversation.items.lastOrNull { it.timeMs > 0L }
        ?.let { Formatting.localDay(it.timeMs, dayClock.zone) != dayClock.today } ?: true
    val listState = rememberSaveable(conversation.id, saver = LazyListState.Saver) {
        LazyListState(0, 0)
    }
    val itemHeightsByKey = remember(conversation.id) { mutableMapOf<Any, Int>() }
    var pinnedToBottom by remember(conversation.id) { mutableStateOf(true) }
    var hasNewBelow by remember(conversation.id) { mutableStateOf(false) }
    var programmaticScroll by remember(conversation.id) { mutableStateOf(false) }
    var positionedForFirstNewId by remember(conversation.id) { mutableStateOf<String?>(null) }
    var initialPositioned by remember(conversation.id) {
        mutableStateOf(conversation.firstNewItemId == null)
    }
    val coroutineScope = rememberCoroutineScope()

    val prefixCount = pendingSends.size + if (status != null) 1 else 0
    val contentItemCount = if (emptyState != TranscriptEmptyState.NONE) {
        1
    } else {
        prefixCount + conversation.items.size
    }

    val latestItems by rememberUpdatedState(conversation.items)
    val latestPendingSends by rememberUpdatedState(pendingSends)
    val latestHasStatus by rememberUpdatedState(status != null)
    val latestEmptyState by rememberUpdatedState(emptyState)
    val latestHasOlder by rememberUpdatedState(conversation.hasOlder)
    val latestLoadingOlder by rememberUpdatedState(loadingOlder)
    val latestIsOnline by rememberUpdatedState(isOnline)
    val latestInitialPositioned by rememberUpdatedState(initialPositioned)

    // The groups and the rows of subagents that he has open. Kept here, as rows out of sight are not.
    var openSubagents by remember(conversation.id) { mutableStateOf(emptySet<String>()) }
    // The item that he tapped, until it has its new height.
    var tappedSubagents by remember(conversation.id) { mutableStateOf<String?>(null) }
    // The item whose top stays while its height changes.
    var heldSubagents by remember(conversation.id) { mutableStateOf<String?>(null) }
    // The list keeps the end of an item in its place when its height changes. Away from the bottom
    // he reads from its top, so that stays: when it is in the view, or when he opened something in it.
    // What a change begins with goes for all the frames of its movement.
    val onResizeSubagents = { itemId: String, begins: Boolean ->
        val info = listState.layoutInfo
        val shown = info.visibleItemsInfo.firstOrNull { it.key == itemId }
        val top = shown?.let { it.offset + it.size } ?: 0
        if (begins) {
            val tapped = tappedSubagents == itemId
            if (tapped) tappedSubagents = null
            val inView = top <= info.viewportEndOffset - info.afterContentPadding
            val held = tapped || (!pinnedToBottom && (inView || itemId in openSubagents))
            heldSubagents = itemId.takeIf { held }
        }
        if (heldSubagents == itemId && shown != null) {
            listState.keepTopOf(latestItems, itemId, latestPendingSends.size + if (latestHasStatus) 1 else 0, top)
        }
    }
    // A reply that comes in grows at its end. Away from the bottom he reads over that: it stays.
    val onHoldReply = { itemId: String ->
        val shown = listState.layoutInfo.visibleItemsInfo.firstOrNull { it.key == itemId }
        if (!pinnedToBottom && shown != null) {
            val prefix = latestPendingSends.size + if (latestHasStatus) 1 else 0
            listState.keepTopOf(latestItems, itemId, prefix, shown.offset + shown.size)
        }
    }
    val latestOnHoldReply by rememberUpdatedState(onHoldReply)
    val pinOnceOpen: () -> Unit = {
        coroutineScope.launch {
            // What he opened has its new height.
            delay(OrtziMotion.ROW_MS + 50L)
            pinnedToBottom = TranscriptScrollPolicy.isAtBottom(
                listState.firstVisibleItemIndex,
                listState.firstVisibleItemScrollOffset,
                atBottomSlopPx,
            )
        }
    }
    val onToggleSubagents = { item: Item, id: String ->
        // He reads what he opens: the view must not run to the end past it.
        if (id !in openSubagents) pinnedToBottom = false
        tappedSubagents = item.id
        openSubagents = toggledSubagents(openSubagents, item, id)
        pinOnceOpen()
    }
    val openSteps = remember(conversation.id, listState) { OpenSteps(listState) }
    val onHoldStep = {
        pinnedToBottom = false
        pinOnceOpen()
    }

    // A card that folds or opens changes the height of the list. At the end the list stays there by
    // itself. Further up, what he reads stays where it is.
    val foldHold = remember(conversation.id) { FoldHold() }
    val cardId = conversation.request?.id
    val cardFolded = conversation.requestFolded
    SideEffect {
        if (foldHold.see(cardId, cardFolded)) {
            coroutineScope.launch {
                delay(FoldHold.MS)
                pinnedToBottom = TranscriptScrollPolicy.isAtBottom(
                    listState.firstVisibleItemIndex,
                    listState.firstVisibleItemScrollOffset,
                    atBottomSlopPx,
                )
            }
        }
    }

    var listPlace by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val transcriptList = remember { { listPlace } }
    // A picture gets its size while he reads. The list keeps the lower end of an item, so what he
    // sees over the picture would go up: it stays. With the upper edge of the picture out of sight
    // he sees only what is under it, and at the end of the chat he looks at the end: both stay by
    // themselves.
    val onGrow = { place: LayoutCoordinates?, by: Int ->
        val list = listPlace?.takeIf { it.isAttached }
        val over = list != null && place?.isAttached == true &&
            list.localPositionOf(place, Offset.Zero).y < 0f
        val count = latestPendingSends.size + (if (latestHasStatus) 1 else 0) + latestItems.size
        // With another number of items the places of the last layout do not count. An older page
        // that is on its way has one of its own.
        val same = listState.layoutInfo.totalItemsCount - count in 0..1
        if (!pinnedToBottom && !over && same) {
            if (listState.isScrollInProgress) {
                listState.dispatchRawDelta(by.toFloat())
            } else {
                listState.requestScrollToItem(
                    listState.firstVisibleItemIndex,
                    listState.firstVisibleItemScrollOffset + by,
                )
            }
        }
    }
    val latestOnGrow by rememberUpdatedState(onGrow)
    val files = state.files
    val acts = remember(conversation.id, files) {
        MessageActs(
            conversationId = conversation.id,
            files = files,
            show = { state.viewed = it },
            load = { itemId, fileId -> state.showPicture(conversation.id, itemId, fileId) },
            grow = { place, by -> latestOnGrow(place, by) },
            reveals = state.reveals,
            hold = { latestOnHoldReply(it) },
            sendAgain = { state.sendAgain(conversation.id, it) },
            edit = { state.editUnsent(conversation.id, it) },
            discard = { state.discardUnsent(conversation.id, it) },
            widgets = state.widgets,
            showPage = { state.paged = it },
        )
    }

    val showGoToBottom by remember(conversation.id) {
        derivedStateOf {
            val info = listState.layoutInfo
            val visible = info.visibleItemsInfo
            for (v in visible) {
                itemHeightsByKey[v.key] = v.size
            }
            val viewportHeight = info.viewportEndOffset - info.viewportStartOffset
            val avgHeight = if (visible.isNotEmpty()) {
                visible.sumOf { it.size } / visible.size
            } else {
                0
            }
            val emp = latestEmptyState
            val pSends = latestPendingSends
            val hasSt = latestHasStatus
            val items = latestItems
            val count = if (emp != TranscriptEmptyState.NONE) {
                1
            } else {
                pSends.size + (if (hasSt) 1 else 0) + items.size
            }
            val distance = TranscriptScrollPolicy.distanceFromBottomPx(
                firstVisibleItemIndex = listState.firstVisibleItemIndex,
                firstVisibleItemScrollOffset = listState.firstVisibleItemScrollOffset,
                itemCount = count,
                keyAtLayoutIndex = { idx ->
                    transcriptKeyAtLayoutIndex(idx, emp, pSends, hasSt, items)
                },
                knownItemHeightsByKey = itemHeightsByKey,
                averageVisibleItemHeightPx = avgHeight,
            )
            TranscriptScrollPolicy.shouldShowGoToBottom(distance, viewportHeight)
        }
    }

    LaunchedEffect(conversation.id, conversation.firstNewItemId, conversation.items.isNotEmpty()) {
        val targetId = conversation.firstNewItemId
        if (targetId == null) {
            initialPositioned = true
            return@LaunchedEffect
        }
        if (positionedForFirstNewId == targetId) {
            initialPositioned = true
            return@LaunchedEffect
        }
        val items = conversation.items
        if (items.isEmpty()) return@LaunchedEffect

        val targetItemIndex = items.indexOfFirst { it.id == targetId }
        if (targetItemIndex < 0) {
            positionedForFirstNewId = targetId
            initialPositioned = true
            return@LaunchedEffect
        }

        initialPositioned = false
        programmaticScroll = true
        try {
            // Wait for the initial layout at (0, 0) so we can check if the unread reply already
            // fits in the last screen without scrolling.
            withFrameNanos { }
            val initialInfo = listState.layoutInfo
            val initialTopEdge = initialInfo.viewportEndOffset - initialInfo.afterContentPadding
            val alreadyVisible = initialInfo.visibleItemsInfo.firstOrNull { it.key == targetId }
            if (alreadyVisible != null && alreadyVisible.offset + alreadyVisible.size <= initialTopEdge) {
                pinnedToBottom = true
                hasNewBelow = false
                positionedForFirstNewId = targetId
                return@LaunchedEffect
            }

            val currentPrefix = latestPendingSends.size + if (latestHasStatus) 1 else 0
            val targetLayoutIndex = currentPrefix + (items.lastIndex - targetItemIndex)
            listState.scrollToItem(targetLayoutIndex, 0)
            withFrameNanos { }

            repeat(3) {
                val info = listState.layoutInfo
                val topEdge = info.viewportEndOffset - info.afterContentPadding
                val visibleTarget = info.visibleItemsInfo.firstOrNull { it.key == targetId }
                    ?: return@repeat
                val delta = TranscriptScrollPolicy.firstUnreadScrollDeltaPx(
                    targetItemOffsetPx = visibleTarget.offset,
                    targetItemSizePx = visibleTarget.size,
                    viewportTopEdgePx = topEdge,
                )
                if (abs(delta) <= 2f) return@repeat
                val consumed = listState.scrollBy(delta)
                withFrameNanos { }
                if (abs(consumed) < 1f) return@repeat
            }

            pinnedToBottom = TranscriptScrollPolicy.isAtBottom(
                listState.firstVisibleItemIndex,
                listState.firstVisibleItemScrollOffset,
                atBottomSlopPx,
            )
            hasNewBelow = false
            positionedForFirstNewId = targetId
        } finally {
            programmaticScroll = false
            initialPositioned = true
        }
    }

    // The message that a result of the search opened this chat for.
    val sought = state.sought?.takeIf { it.conversationId == conversation.id }
    val saidMarks = remember(sought?.words) {
        sought?.let { SaidMarks { text -> state.marksOf(text, it.words) } }
    }
    LaunchedEffect(conversation.id, sought?.itemId) {
        val itemId = sought?.itemId
        if (itemId == null || sought.shown) return@LaunchedEffect
        // The answer can be here before the row is.
        snapshotFlow { latestInitialPositioned && latestItems.any { it.id == itemId } }.first { it }
        val at = latestItems.indexOfFirst { it.id == itemId }
        if (latestItems[at].body is ItemBody.Peer) openPeerIds = openPeerIds + itemId
        programmaticScroll = true
        pinnedToBottom = false
        try {
            if (listState.layoutInfo.visibleItemsInfo.none { it.key == itemId }) {
                val prefix = latestPendingSends.size + if (latestHasStatus) 1 else 0
                listState.scrollToItem(prefix + latestItems.lastIndex - at)
            }
            withFrameNanos { }
            saidMarks?.show(listState.layoutInfo.viewportSize.height)
        } finally {
            programmaticScroll = false
            pinnedToBottom = TranscriptScrollPolicy.isAtBottom(
                listState.firstVisibleItemIndex,
                listState.firstVisibleItemScrollOffset,
                atBottomSlopPx,
            )
            state.soughtShown(itemId)
        }
    }

    LaunchedEffect(conversation.id, listState) {
        var wasScrolling = false
        snapshotFlow {
            Triple(
                listState.isScrollInProgress,
                listState.firstVisibleItemIndex,
                listState.firstVisibleItemScrollOffset,
            )
        }.collect { (scrolling, index, offset) ->
            if (programmaticScroll) return@collect
            val atBottom = TranscriptScrollPolicy.isAtBottom(index, offset, atBottomSlopPx)
            if (scrolling) {
                wasScrolling = true
                pinnedToBottom = atBottom
                if (atBottom) {
                    hasNewBelow = false
                }
            } else if (wasScrolling) {
                wasScrolling = false
                pinnedToBottom = atBottom
                if (atBottom) {
                    hasNewBelow = false
                }
            }
        }
    }

    LaunchedEffect(conversation.id, listState) {
        snapshotFlow {
            if (!latestInitialPositioned || latestEmptyState != TranscriptEmptyState.NONE) {
                return@snapshotFlow false
            }
            if (!latestHasOlder || latestLoadingOlder || !latestIsOnline) {
                return@snapshotFlow false
            }
            val info = listState.layoutInfo
            val visible = info.visibleItemsInfo
            if (visible.isEmpty()) return@snapshotFlow false
            for (v in visible) {
                itemHeightsByKey[v.key] = v.size
            }
            val viewportHeight = info.viewportEndOffset - info.viewportStartOffset
            val avgHeight = visible.sumOf { it.size } / visible.size
            val pSends = latestPendingSends
            val hasSt = latestHasStatus
            val items = latestItems
            val lastContentIndex = pSends.size + (if (hasSt) 1 else 0) + items.size - 1
            val lastContentVisible = visible.lastOrNull { it.key != "loading_older" }
                ?: return@snapshotFlow false
            val distanceFromTop = TranscriptScrollPolicy.distanceFromTopPx(
                lastVisibleItemIndex = lastContentVisible.index,
                lastVisibleItemOffset = lastContentVisible.offset,
                lastVisibleItemSize = lastContentVisible.size,
                viewportEndOffset = info.viewportEndOffset,
                lastContentItemIndex = lastContentIndex,
                keyAtLayoutIndex = { idx ->
                    transcriptKeyAtLayoutIndex(idx, TranscriptEmptyState.NONE, pSends, hasSt, items)
                },
                knownItemHeightsByKey = itemHeightsByKey,
                averageVisibleItemHeightPx = avgHeight,
            )
            TranscriptScrollPolicy.shouldLoadOlder(
                hasOlder = latestHasOlder,
                isLoadingOlder = latestLoadingOlder,
                distanceFromTopPx = distanceFromTop,
                viewportHeightPx = viewportHeight,
            )
        }.collect { shouldLoad ->
            if (shouldLoad) {
                state.loadOlder(conversation.id)
            }
        }
    }

    var lastHandledSendNonce by remember(conversation.id) { mutableLongStateOf(state.scrollToBottomNonce) }
    LaunchedEffect(conversation.id, state.scrollToBottomNonce) {
        if (state.scrollToBottomNonce != lastHandledSendNonce) {
            lastHandledSendNonce = state.scrollToBottomNonce
            pinnedToBottom = true
            hasNewBelow = false
            if (contentItemCount > 0) {
                listState.scrollToItem(0, 0)
            }
        }
    }

    val tailItemId = conversation.items.lastOrNull()?.id
    val tailTextLength = when (val tailBody = conversation.items.lastOrNull()?.body) {
        is ItemBody.Reply -> tailBody.markdown.length
        is ItemBody.User -> tailBody.text.length
        is ItemBody.Receipt -> tailBody.text.length
        is ItemBody.Peer -> tailBody.markdown.length
        is ItemBody.Ran -> tailBody.markdown.length
        is ItemBody.Subagents, is ItemBody.Worked, is ItemBody.Failed, is ItemBody.Page, null -> 0
    }
    var lastObservedTailId by remember(conversation.id) { mutableStateOf(tailItemId) }
    var lastObservedTailLength by remember(conversation.id) { mutableIntStateOf(tailTextLength) }

    LaunchedEffect(conversation.id, tailItemId, tailTextLength, pendingSends.size, status != null) {
        val grewAtTail = (tailItemId != null && tailItemId != lastObservedTailId) ||
            (tailItemId != null && tailItemId == lastObservedTailId && tailTextLength > lastObservedTailLength)
        lastObservedTailId = tailItemId
        lastObservedTailLength = tailTextLength

        if (!initialPositioned || programmaticScroll) return@LaunchedEffect

        if (pinnedToBottom) {
            if (contentItemCount > 0) {
                listState.scrollToItem(0, 0)
            }
        } else if (grewAtTail) {
            hasNewBelow = true
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(OrtziColors.Bg)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .testTag("chat_screen"),
    ) {
        ChatTopBar(
            conversation = conversation,
            connection = state.roster?.connection,
            onBack = onBack,
            tasks = {
                TasksControl(
                    conversationId = conversation.id,
                    tasks = conversation.tasks,
                    isStopping = { taskId -> state.isTaskStopping(conversation.id, taskId) },
                    stopError = { taskId -> state.taskStopError(conversation.id, taskId) },
                    onStopTask = { taskId -> state.stopTask(conversation.id, taskId) },
                )
            },
        )
        ConnectionBanner(connection = state.roster?.connection, onRetry = state::retryConnection)

        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .clipToBounds(),
        ) {
            LazyColumn(
                state = listState,
                reverseLayout = true,
                verticalArrangement = Arrangement.Top,
                modifier = Modifier
                    .fillMaxSize()
                    .keepsPlace(foldHold, listState) { !pinnedToBottom }
                    .onGloballyPositioned { listPlace = it }
                    .graphicsLayer { alpha = if (initialPositioned) 1f else 0f }
                    .testTag("transcript_list"),
                contentPadding = PaddingValues(top = 4.dp, bottom = 24.dp),
            ) {
                if (emptyState != TranscriptEmptyState.NONE) {
                    item(key = "empty", contentType = "empty") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(start = 16.dp, end = 16.dp, top = 96.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            val isLoading = emptyState == TranscriptEmptyState.LOADING
                            Text(
                                text = if (isLoading) "Loading messages…" else "No messages yet",
                                fontSize = 13.5.sp,
                                color = OrtziColors.Ink3,
                                modifier = Modifier.testTag(if (isLoading) "chat_loading" else "chat_empty"),
                            )
                        }
                    }
                } else {
                    items(
                        count = pendingSends.size,
                        key = { idx -> "pending_send_${pendingSends[pendingSends.lastIndex - idx].id}" },
                        contentType = { idx ->
                            when (pendingSends[pendingSends.lastIndex - idx].payload) {
                                is PendingSendPayload.Voice -> "pending_voice"
                                is PendingSendPayload.Files -> "pending_files"
                            }
                        },
                    ) { idx ->
                        val item = pendingSends[pendingSends.lastIndex - idx]
                        Column(modifier = Modifier.inColumn(TRANSCRIPT_MARGIN)) {
                            // What is being sent has no time of its own: it is today's.
                            if (idx == pendingSends.lastIndex && pendingStartsDay) {
                                DaySeparator("Today", Modifier.testTag("day_${item.id}"))
                            }
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = TRANSCRIPT_MARGIN),
                            ) {
                                PendingSendRow(
                                    item = item,
                                    onRetry = { state.retryPendingSend(item.id) },
                                    onDiscard = { state.discardPendingSend(item.id) },
                                    onEdit = { state.editPendingSend(item.id) },
                                )
                            }
                        }
                    }

                    if (status != null) {
                        item(key = STATUS_KEY, contentType = STATUS_KEY) {
                            val gone = shownStatus?.gone
                            StatusSteps(
                                status = status,
                                open = openSteps,
                                onHold = onHoldStep,
                                modifier = if (gone == null) {
                                    STEPS_MODIFIER
                                } else {
                                    Modifier.moving(Move.StatusOut, { gone.value }, leaving = true)
                                        .then(STEPS_MODIFIER)
                                },
                            )
                        }
                    }

                    items(
                        count = conversation.items.size,
                        key = { idx -> conversation.items[conversation.items.lastIndex - idx].id },
                        contentType = { idx ->
                            when (val b = conversation.items[conversation.items.lastIndex - idx].body) {
                                is ItemBody.User -> if (b.voiceSeconds != null) "voice" else "user"
                                is ItemBody.Reply -> "reply"
                                is ItemBody.Receipt -> "receipt"
                                is ItemBody.Peer -> "peer"
                                is ItemBody.Ran -> "ran"
                                is ItemBody.Subagents -> "subagents"
                                is ItemBody.Worked -> "worked"
                                is ItemBody.Failed -> "failed"
                                is ItemBody.Page -> "page"
                            }
                        },
                    ) { idx ->
                        val index = conversation.items.lastIndex - idx
                        val item = conversation.items[index]
                        val move = remember(item.id) { arrivals.take(item.id) }
                        Column(modifier = Modifier.comesIn(move).fillMaxWidth()) {
                            if (index in dayStarts) {
                                DaySeparator(
                                    Formatting.formatDay(item.timeMs, dayClock.today, dayClock.zone),
                                    Modifier.testTag("day_${item.id}"),
                                )
                            }
                            CompositionLocalProvider(
                                LocalSaidMarks provides saidMarks.takeIf { item.id == sought?.itemId },
                                LocalMessageActs provides acts,
                                LocalTranscriptList provides transcriptList,
                            ) {
                                TranscriptRow(
                                    item = item,
                                    peerOpen = item.id in openPeerIds,
                                    onTogglePeer = onTogglePeer,
                                    openSubagents = openSubagents,
                                    onToggleSubagents = onToggleSubagents,
                                    onResizeSubagents = onResizeSubagents,
                                    openSteps = openSteps,
                                    onHoldStep = onHoldStep,
                                )
                            }
                        }
                    }

                    if (loadingOlder) {
                        item(key = "loading_older", contentType = "loading_older") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 14.dp)
                                    .testTag("loading_older"),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = "Loading earlier messages…",
                                    fontSize = 13.5.sp,
                                    color = OrtziColors.Ink3,
                                )
                            }
                        }
                    }
                }
            }

            key(conversation.id) { SubagentNews(conversation.items) }

            // At the column's edge. The box takes no touches: the list under it does.
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .inColumn(TRANSCRIPT_MARGIN),
            ) {
                GoToBottomButton(
                    visible = initialPositioned && showGoToBottom,
                    hasNewBelow = hasNewBelow,
                    onClick = {
                        pinnedToBottom = true
                        hasNewBelow = false
                        coroutineScope.launch {
                            if (contentItemCount > 0) {
                                programmaticScroll = true
                                try {
                                    listState.animateScrollToItem(0, 0)
                                } finally {
                                    programmaticScroll = false
                                    pinnedToBottom = true
                                    hasNewBelow = false
                                }
                            }
                        }
                    },
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 8.dp, bottom = 4.dp),
                )
            }
        }

        Column(
            modifier = Modifier
                .inColumn(FOOT_MARGIN)
                .padding(start = FOOT_MARGIN, end = FOOT_MARGIN, bottom = 6.dp),
        ) {
            // An archived session takes no input until it is restored.
            val archived = conversation.archive.archived
            val shownRequest = conversation.request.takeIf { !archived }
            val chatVoiceRecording = state.voiceRecording?.takeIf {
                it.target == VoiceTarget.Conversation(conversation.id)
            }
            val cursors = rememberChatCursors(
                conversationId = conversation.id,
                request = shownRequest,
                folded = conversation.requestFolded,
                composerHolds = chatVoiceRecording != null ||
                    state.draftFor(conversation.id).isNotBlank() ||
                    state.attachedFilesFor(conversation.id).isNotEmpty(),
                composerShown = chatVoiceRecording == null && !archived,
            )
            val hasQueue = conversation.queue.messages.isNotEmpty() && !archived
            // Measured after what is below it, so neither a tall card nor a tall list pushes the
            // composer out. The list takes its height first, and the card has the rest.
            val cards = remember(conversation.id) { CardArrivals(shownRequest?.id) }
            cards.see(shownRequest?.id)
            // An answered card leaves in place, folded or open as it was.
            val card = rememberLeaving(
                shownRequest?.let { it to conversation.requestFolded },
                conversation.id,
                OrtziMotion.CHANGE_MS,
            )
            Column(modifier = Modifier.weight(1f, fill = false)) {
                val (request, folded) = card?.value ?: (null to false)
                if (request != null) key(request.id) {
                    val move = remember { cards.take(request.id) }
                    val gone = card?.gone
                    Column(
                        modifier = Modifier
                            .weight(1f, fill = false)
                            .then(
                                if (gone == null) {
                                    Modifier.comesIn(move)
                                } else {
                                    Modifier.moving(Move.CardOut, { gone.value }, leaving = true).takesNoInput()
                                },
                            ),
                    ) {
                        OpensNoKeyboard(cursors.card) {
                            RequestCard(
                                state = state,
                                conversationId = conversation.id,
                                request = request,
                                folded = folded,
                                cursor = cursors.card,
                                modifier = Modifier.weight(1f, fill = false),
                            )
                        }
                        Spacer(modifier = Modifier.height(10.dp))
                    }
                }
            }

            FoldOf(conversation.queue.takeIf { hasQueue }) { queue ->
                QueueTray(
                    queue = queue,
                    onResume = { state.resumeQueue(conversation.id) },
                    onEdit = { id, text -> state.beginEditQueued(conversation.id, id, text) },
                    onRemove = { id -> state.removeQueued(conversation.id, id) },
                )
            }

            if (archived) {
                // The composer is gone, so nothing on screen could stop a recording.
                LaunchedEffect(Unit) { state.pauseVoiceRecording() }
                ArchivedFoot(onRestore = { state.restoreSession(conversation.id) })
            } else OpensNoKeyboard(cursors.composer) {
                val startVoiceRecording = rememberVoiceMicStarter(state = state) {
                    state.startVoiceRecordingForConversation(conversation.id)
                }
                ComposerBox(
                    botName = conversation.botName,
                    composer = conversation.composer,
                    modelOption = rememberModelOption(
                        state,
                        conversation.composer.modelId,
                        conversationId = conversation.id,
                    ),
                    modelRefusal = state.modelRefusal,
                    onUseModel = state::confirmModel,
                    request = conversation.request,
                    draft = state.draftFor(conversation.id),
                    isEditingQueued = state.editingQueuedId != null,
                    onDraftChange = { state.updateDraft(conversation.id, it) },
                    onSubmit = { state.submitComposer(conversation.id) },
                    onQueue = { state.queueComposer(conversation.id) },
                    onCancelEdit = { state.cancelEditQueued(conversation.id) },
                    onOpenControls = { state.openControls() },
                    controlsOpen = state.showControlsSheet || state.showModelSheet,
                    voiceRecording = chatVoiceRecording,
                    onMicClick = startVoiceRecording,
                    onVoiceDiscard = { state.discardVoiceRecording() },
                    onVoiceSend = { state.sendVoiceRecording() },
                    attachments = state.attachedFilesFor(conversation.id),
                    attachmentError = state.attachmentErrorFor(conversation.id),
                    attach = rememberAttachButton(conversation.id),
                    onRemoveAttachment = { id -> state.removeAttachedFile(conversation.id, id) },
                    cursor = cursors.composer,
                    slash = rememberSlash(
                        state,
                        state.draftFor(conversation.id),
                        conversationId = conversation.id,
                    ),
                    modifier = Modifier.zIndex(1f),
                )
            }
        }
    }
}

/**
 * The time after a press on a card's title in which the list keeps its place: the card moves, and
 * the keyboard of one of its fields closes.
 */
private class FoldHold {
    private var card: String? = null
    private var folded = false
    private var until = 0L
    var height = 0

    /** True when the card that is there folded or opened. */
    fun see(id: String?, isFolded: Boolean): Boolean {
        val changed = id != null && id == card && isFolded != folded
        card = id
        folded = isFolded
        if (changed) until = SystemClock.uptimeMillis() + MS
        return changed
    }

    val holds: Boolean get() = SystemClock.uptimeMillis() < until

    companion object {
        const val MS = 600L
    }
}

/**
 * While [hold] holds and [reading] is true, the upper edge of the list keeps what it shows: a list
 * with a reversed layout keeps its lower edge by itself.
 */
private fun Modifier.keepsPlace(hold: FoldHold, list: LazyListState, reading: () -> Boolean): Modifier =
    layout { measurable, constraints ->
        val by = constraints.maxHeight - hold.height
        hold.height = constraints.maxHeight
        if (by != 0 && hold.holds && reading()) {
            Snapshot.withoutReadObservation {
                list.requestScrollToItem(list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset - by)
            }
        }
        val placed = measurable.measure(constraints)
        layout(placed.width, placed.height) { placed.place(0, 0) }
    }

/// What stands in the composer's place in an archived session.
@Composable
private fun ArchivedFoot(onRestore: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 8.dp)
            .testTag("chat_archived"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = "Archived",
            fontSize = 14.sp,
            lineHeight = 20.sp,
            color = OrtziColors.Ink3,
            modifier = Modifier.weight(1f),
        )
        SecondaryButton(
            label = "Restore",
            onClick = onRestore,
            modifier = Modifier.testTag("chat_restore"),
        )
    }
}

private fun transcriptKeyAtLayoutIndex(
    idx: Int,
    emptyState: TranscriptEmptyState,
    pendingSends: List<PendingSend>,
    hasStatus: Boolean,
    items: List<Item>,
): Any? {
    if (emptyState != TranscriptEmptyState.NONE) {
        return if (idx == 0) "empty" else null
    }
    val pCount = pendingSends.size
    if (idx < pCount) {
        return "pending_send_${pendingSends[pCount - 1 - idx].id}"
    }
    var cursor = idx - pCount
    if (hasStatus) {
        if (cursor == 0) return STATUS_KEY
        cursor -= 1
    }
    val itemIdx = items.lastIndex - cursor
    return if (itemIdx in items.indices) items[itemIdx].id else null
}

/**
 * The upper edge of an item stays [top] from the bottom with the next layout, and it grows downward:
 * the list anchors on the item above it, by its lower edge. [prefix]: rows under the items.
 */
private fun LazyListState.keepTopOf(items: List<Item>, itemId: String, prefix: Int, top: Int) {
    val at = items.indexOfFirst { it.id == itemId }
    if (at > 0 && !isScrollInProgress) requestScrollToItem(prefix + items.lastIndex - at + 1, -top)
}

@Composable
private fun ChatTopBar(
    conversation: Conversation,
    connection: Connection?,
    onBack: () -> Unit,
    /** At the right end of the bar. */
    tasks: @Composable () -> Unit,
) {
    val isBotChat = conversation.kind == ConversationKind.BOT_CHAT
    val title = if (isBotChat) conversation.botName else conversation.title

    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(64.dp)
                .padding(start = 4.dp, end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            OrtziIconButton(
                resId = R.drawable.ic_arrow_left,
                contentDescription = "Back",
                onClick = onBack,
                iconSize = 24.dp,
                tint = OrtziColors.Ink,
                modifier = Modifier.testTag("chat_up"),
            )
            Box(
                modifier = Modifier.padding(end = 6.dp).testTag("chat_face"),
                contentAlignment = Alignment.Center,
            ) {
                BotFace(face = conversation.face, size = 30.dp)
            }
            Box(modifier = Modifier.weight(1f)) {
                Column(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        text = title,
                        fontSize = 16.5.sp,
                        lineHeight = 21.sp,
                        fontWeight = OrtziWeights.SemiBold,
                        color = OrtziColors.Ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (isBotChat) {
                        Text(
                            text = "Bot chat",
                            fontSize = 13.sp,
                            lineHeight = 17.sp,
                            color = OrtziColors.Ink3,
                            maxLines = 1,
                        )
                    } else {
                        PathInline(
                            path = conversation.path,
                            fontSize = 13.sp,
                            color = OrtziColors.Ink3,
                        )
                    }
                }
                ReturnSign(connection, Modifier.align(Alignment.BottomEnd))
            }
            tasks()
        }
    }
}

@Composable
private fun TranscriptRow(
    item: Item,
    peerOpen: Boolean,
    onTogglePeer: (String) -> Unit,
    openSubagents: Set<String>,
    onToggleSubagents: (Item, String) -> Unit,
    onResizeSubagents: (String, Boolean) -> Unit,
    openSteps: OpenSteps,
    onHoldStep: () -> Unit,
) {
    when (val body = item.body) {
        is ItemBody.Worked -> WorkedSteps(item.id, body, openSteps, onHoldStep, STEPS_MODIFIER)

        is ItemBody.Failed -> FailedItem(
            item.id, body, peerOpen, onTogglePeer,
            onResize = { begins -> onResizeSubagents(item.id, begins) },
        )

        is ItemBody.Subagents -> SubagentsItem(
            itemId = item.id,
            body = body,
            open = (body.subagents.map { it.id } + item.id).filterTo(mutableSetOf()) { it in openSubagents },
            onToggle = { id -> onToggleSubagents(item, id) },
            onResize = { begins -> onResizeSubagents(item.id, begins) },
            modifier = Modifier
                .inColumn(TRANSCRIPT_MARGIN)
                .padding(start = TRANSCRIPT_MARGIN - SUBAGENT_PADDING, end = TRANSCRIPT_MARGIN, top = 20.dp),
        )

        is ItemBody.Page -> Box(
            modifier = Modifier
                .inColumn(TRANSCRIPT_MARGIN)
                .padding(horizontal = TRANSCRIPT_MARGIN)
                .padding(top = 20.dp)
                .testTag("msg_${item.id}"),
        ) {
            PageCard(item.id, body.page)
        }

        is ItemBody.Receipt -> {
            Box(
                modifier = Modifier
                    .inColumn(TRANSCRIPT_MARGIN)
                    .padding(horizontal = TRANSCRIPT_MARGIN),
            ) {
                Text(
                    text = "${body.text} · ${Formatting.formatClock(item.timeMs)}",
                    fontSize = 12.5.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    textAlign = TextAlign.Center,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 18.dp)
                        .testTag("receipt_${item.id}"),
                )
            }
        }

        is ItemBody.User -> {
            val acts = LocalMessageActs.current
            val clockText = remember(item.timeMs) { Formatting.formatClock(item.timeMs) }
            val drag = rememberTimeDrag(item.id)
            val timePlace = remember { TimePlace() }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 20.dp)
                    .then(drag.modifier)
                    // Inside the drag, so that it starts beside the column too.
                    .inColumn(TRANSCRIPT_MARGIN)
                    .heightIn(min = 48.dp)
                    .onGloballyPositioned { timePlace.message = it }
                    .semantics { stateDescription = clockText }
                    .testTag("msg_${item.id}"),
                contentAlignment = Alignment.CenterEnd,
            ) {
                BoxWithConstraints(
                    modifier = Modifier
                        .fillMaxWidth()
                        .graphicsLayer { translationX = drag.offsetPx() }
                        .padding(horizontal = TRANSCRIPT_MARGIN),
                ) {
                    val bubbleMaxWidth = maxWidth * BUBBLE_SHARE
                    val voiceSeconds = body.voiceSeconds
                    val hasFiles = body.files.isNotEmpty()
                    val showTextBubble = voiceSeconds != null || body.text.isNotEmpty() || !hasFiles
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.End,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        if (body.steer) {
                            Row(
                                modifier = Modifier.testTag("steer_tag_${item.id}"),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                OrtziIcon(
                                    resId = R.drawable.ic_corner_down_right,
                                    contentDescription = null,
                                    size = 13.dp,
                                    tint = OrtziColors.Ink3,
                                )
                                Text(
                                    text = "Steer",
                                    fontSize = 12.sp,
                                    lineHeight = 16.sp,
                                    color = OrtziColors.Ink3,
                                )
                            }
                        }
                        if (hasFiles) {
                            TranscriptUserFiles(
                                itemId = item.id,
                                files = body.files,
                                maxWidth = bubbleMaxWidth,
                            )
                        }
                        if (showTextBubble) {
                            OwnBubble(
                                maxWidth = bubbleMaxWidth,
                                tag = if (voiceSeconds != null) {
                                    "voice_bubble_${item.id}"
                                } else {
                                    "user_bubble_${item.id}"
                                },
                            ) {
                                if (voiceSeconds != null) {
                                    CopyableMessage(body.text) {
                                        VoiceBubbleContent(
                                            itemId = item.id,
                                            seconds = voiceSeconds.toInt(),
                                            transcript = body.text,
                                            selectable = true,
                                        )
                                    }
                                } else {
                                    val formatted = remember(body.text) { cachedInlineMarkdown(body.text) }
                                    val marked = rememberMarked(formatted, onInk = true)
                                    CopyableMessage(body.text) {
                                        SelectionContainer {
                                            Text(
                                                text = marked.text,
                                                fontFamily = AlloChatFontFamily,
                                                fontSize = 16.sp,
                                                lineHeight = 24.sp,
                                                color = OrtziColors.Bg,
                                                onTextLayout = marked.onLayout,
                                                modifier = marked.modifier.offersCopyMessage(),
                                            )
                                        }
                                    }
                                }
                            }
                        }
                        body.notSent?.let { notSent ->
                            NotSent(
                                id = item.id,
                                reason = notSent.reason,
                                onSendAgain = { acts.sendAgain(item.id) },
                                onEdit = { acts.edit(item.id) }.takeIf { hasFiles },
                                onDiscard = { acts.discard(item.id) },
                            )
                        }
                    }
                }
                if (drag.showsTime) {
                    MessageGutterTime(
                        itemId = item.id,
                        clockText = clockText,
                        revealOffsetPx = drag.offsetPx,
                        maxRevealPx = drag.maxRevealPx,
                        place = timePlace,
                        modifier = Modifier.align(Alignment.CenterEnd),
                    )
                }
            }
        }

        is ItemBody.Reply -> {
            val clockText = remember(item.timeMs) { Formatting.formatClock(item.timeMs) }
            val drag = rememberTimeDrag(item.id)
            val timePlace = remember { TimePlace() }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    // No minimum height: under a one-line message it would widen the gap.
                    // The drag takes the gap above, so a short message is still easy to catch.
                    .then(drag.modifier)
                    .inColumn(TRANSCRIPT_MARGIN)
                    .padding(top = 20.dp)
                    .onGloballyPositioned { timePlace.message = it }
                    .semantics { stateDescription = clockText }
                    .testTag("msg_${item.id}"),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .graphicsLayer { translationX = drag.offsetPx() }
                        .padding(horizontal = TRANSCRIPT_MARGIN),
                ) {
                    val replyTo = body.to?.takeIf { it.isNotBlank() }
                    if (replyTo != null) {
                        Text(
                            text = "Replied to $replyTo",
                            fontSize = 12.5.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink3,
                            modifier = Modifier
                                .padding(bottom = 4.dp)
                                .testTag("reply_to_${item.id}"),
                        )
                    }
                    CopyableMessage(body.markdown) { PacedSaid(item, body, margin = TRANSCRIPT_MARGIN) }
                }
                if (drag.showsTime) {
                    MessageGutterTime(
                        itemId = item.id,
                        clockText = clockText,
                        revealOffsetPx = drag.offsetPx,
                        maxRevealPx = drag.maxRevealPx,
                        place = timePlace,
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(top = 4.dp),
                    )
                }
            }
        }

        is ItemBody.Peer -> QuietLine(
            tag = "peer",
            item = item,
            open = peerOpen,
            onToggle = onTogglePeer,
            label = AnnotatedString("Message from ${body.from}"),
            fontSize = 12.5.sp,
            markdown = body.markdown,
            parts = body.parts,
            onResize = { begins -> onResizeSubagents(item.id, begins) },
        )

        // A command that the gateway answered itself: what he typed and the first line of it.
        is ItemBody.Ran -> QuietLine(
            tag = "ran",
            item = item,
            open = peerOpen,
            onToggle = onTogglePeer,
            label = buildAnnotatedString {
                withStyle(SpanStyle(color = OrtziColors.Ink, fontWeight = OrtziWeights.MediumStrong)) {
                    append(body.command)
                }
                append(" ")
                append(body.line)
            },
            fontSize = 14.sp,
            markdown = body.markdown,
            parts = body.parts,
            onResize = { begins -> onResizeSubagents(item.id, begins) },
        )
    }
}

/** One quiet line in the middle of the transcript, that opens to the whole of what it says. */
@Composable
private fun QuietLine(
    tag: String,
    item: Item,
    open: Boolean,
    onToggle: (String) -> Unit,
    label: AnnotatedString,
    fontSize: TextUnit,
    markdown: String,
    parts: List<Part>,
    onResize: (Boolean) -> Unit,
) {
    // Before the layout of the same frame: away from the end, what he reads stays.
    DisposableEffect(open) {
        onResize(true)
        onDispose {}
    }
    val chevronRotation by animateFloatAsState(
        targetValue = if (open) 90f else 0f,
        animationSpec = tween(durationMillis = 180, easing = OrtziMotion.Out),
        label = "${tag}_chevron_${item.id}",
    )
    Column(
        modifier = Modifier
            .inColumn(TRANSCRIPT_MARGIN)
            .padding(start = TRANSCRIPT_MARGIN, end = TRANSCRIPT_MARGIN, top = 18.dp)
            .testTag("${tag}_${item.id}"),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(
            modifier = Modifier
                .heightIn(min = 48.dp)
                .clip(RoundedCornerShape(10.dp))
                // A command with no answer yet has nothing to open.
                .clickable(
                    enabled = markdown.isNotEmpty(),
                    role = Role.Button,
                    onClick = { onToggle(item.id) },
                )
                .padding(horizontal = 10.dp)
                .semantics {
                    stateDescription = if (open) "Expanded" else "Collapsed"
                }
                .testTag("${tag}_toggle_${item.id}"),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp, Alignment.CenterHorizontally),
        ) {
            Text(
                text = label,
                fontSize = fontSize,
                lineHeight = 20.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            OrtziIcon(
                resId = R.drawable.ic_chevron_right,
                contentDescription = null,
                size = 14.dp,
                tint = OrtziColors.Ink3,
                modifier = Modifier.rotate(chevronRotation),
            )
        }
        Fold(open, onResize = { onResize(false) }, OrtziMotion.FOLD_MS) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(OrtziColors.Sunk)
                    .padding(horizontal = 14.dp, vertical = 12.dp)
                    .testTag("${tag}_body_${item.id}"),
            ) {
                Said(item.id, markdown, parts, margin = 14.dp, surface = OrtziColors.Sunk)
            }
        }
    }
}

/** At both sides of the messages. */
internal val TRANSCRIPT_MARGIN = 18.dp

/** At both sides of the composer and of what stands with it. */
internal val FOOT_MARGIN = 12.dp

/** What is read and typed in a chat keeps to this on a wide screen, as on the Mac. */
private val COLUMN_WIDTH = 760.dp

/**
 * In the middle of the room it gets, and no wider than the column with [margin] at each side.
 * In a narrower room it changes nothing. What comes before it in the chain keeps the whole width.
 */
internal fun Modifier.inColumn(margin: Dp = 0.dp): Modifier = fillMaxWidth()
    .wrapContentWidth(Alignment.CenterHorizontally)
    .widthIn(max = COLUMN_WIDTH + margin * 2)
    .fillMaxWidth()

/** The line of a turn and its steps: as the rows of subagents, their text stands under the messages. */
private val STEPS_MODIFIER = Modifier
    .inColumn(TRANSCRIPT_MARGIN)
    .padding(start = TRANSCRIPT_MARGIN - SUBAGENT_PADDING, end = TRANSCRIPT_MARGIN - SUBAGENT_PADDING, top = 8.dp)

/** How much of the width a message of his takes at most. */
private const val BUBBLE_SHARE = 0.8f

/** What is on its way is dimmed: white on it still has a contrast of 6 to 1. */
private const val PENDING_ALPHA = 0.65f

private val onInkSelection = TextSelectionColors(
    handleColor = OrtziColors.OnInkHandle,
    backgroundColor = OrtziColors.OnInkSelection,
)

/** The ink bubble of what he wrote or said. */
@Composable
private fun OwnBubble(
    maxWidth: Dp,
    tag: String,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Box(
        modifier = modifier
            .widthIn(max = maxWidth)
            .clip(RoundedCornerShape(OrtziRadii.Bubble))
            .background(OrtziColors.Ink)
            .padding(horizontal = 15.dp, vertical = 8.dp)
            .testTag(tag),
    ) {
        CompositionLocalProvider(LocalTextSelectionColors provides onInkSelection, content = content)
    }
}

@Composable
private fun MessageGutterTime(
    itemId: String,
    clockText: String,
    revealOffsetPx: () -> Float,
    maxRevealPx: Float,
    place: TimePlace,
    modifier: Modifier = Modifier,
) {
    val gutterSlidePx = with(LocalDensity.current) { 46.dp.toPx() }
    val gapPx = with(LocalDensity.current) { 8.dp.toPx() }
    val list = LocalTranscriptList.current
    Text(
        text = clockText,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        color = OrtziColors.Ink3,
        maxLines = 1,
        modifier = modifier
            .padding(end = 12.dp)
            // Its usual spot: the layer under this does not move what is asked here.
            .onGloballyPositioned { place.usual = it }
            .graphicsLayer {
                val off = revealOffsetPx()
                val revealed = (-off).coerceIn(0f, maxRevealPx)
                translationX = (gutterSlidePx - revealed).coerceAtLeast(0f)
                val down = place.shift(list(), gapPx)
                translationY = down ?: 0f
                alpha = if (down == null) 0f else TranscriptTimeDragMath.revealAlpha(off, maxRevealPx)
            }
            .testTag("msg_time_$itemId"),
    )
}

@Composable
private fun GoToBottomButton(
    visible: Boolean,
    hasNewBelow: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AnimatedVisibility(
        visible = visible,
        enter = fadeIn(animationSpec = tween(durationMillis = 160)),
        exit = fadeOut(animationSpec = tween(durationMillis = 160)),
        modifier = modifier,
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(48.dp)
                .clip(CircleShape)
                .clickable(role = Role.Button, onClick = onClick)
                .semantics { contentDescription = "Go to bottom" }
                .testTag("go_to_bottom"),
        ) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(32.dp)
                    .then(rememberCover()),
            ) {
                Surface(
                    modifier = Modifier.size(32.dp),
                    shape = CircleShape,
                    color = OrtziColors.Bg,
                    border = BorderStroke(1.dp, OrtziColors.Line),
                    shadowElevation = 2.dp,
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        OrtziIcon(
                            resId = R.drawable.ic_chevron_down,
                            contentDescription = null,
                            size = 16.dp,
                            tint = OrtziColors.Ink2,
                        )
                    }
                }
                if (hasNewBelow) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .offset(x = 1.dp, y = (-1).dp)
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(OrtziColors.Bg)
                            .padding(1.5.dp)
                            .clip(CircleShape)
                            .background(OrtziColors.Ink)
                            .testTag("go_to_bottom_dot"),
                    )
                }
            }
        }
    }
}

/** How far the tray of the queue goes under the composer, so that nothing shows between them. */
private val QUEUE_UNDER = 14.dp

/** It takes [depth] less room than it has, and what is below it covers that part. */
private fun Modifier.goesUnder(depth: Dp): Modifier = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    layout(placeable.width, (placeable.height - depth.roundToPx()).coerceAtLeast(0)) { placeable.place(0, 0) }
}

@Composable
private fun QueueTray(
    queue: Queue,
    onResume: () -> Unit,
    onEdit: (String, String) -> Unit,
    onRemove: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .goesUnder(QUEUE_UNDER)
            .padding(horizontal = 12.dp)
            .testTag("queue_tray"),
        shape = RoundedCornerShape(topStart = OrtziRadii.R4, topEnd = OrtziRadii.R4),
        color = OrtziColors.Tray,
    ) {
        Column(modifier = Modifier.padding(start = 16.dp, end = 4.dp, bottom = QUEUE_UNDER)) {
            // A message that is queued or taken out folds in its place.
            rememberStaying(queue.messages, { it.id }, OrtziMotion.CHANGE_MS).forEachIndexed { index, row ->
                val msg = row.item
                key(row.id) {
                Fold(!row.leaving, onResize = {}, OrtziMotion.CHANGE_MS, opens = row.came) {
                Column(modifier = if (row.leaving) Modifier.takesNoInput() else Modifier) {
                if (index > 0) {
                    HorizontalDivider(
                        thickness = 1.dp,
                        color = OrtziColors.Line,
                        modifier = Modifier.padding(end = 12.dp),
                    )
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .testTag("queue_item_${msg.id}"),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (index == 0) {
                        Text(
                            text = if (queue.held) "Queue held" else "Queued",
                            fontSize = 13.sp,
                            fontWeight = OrtziWeights.MediumStrong,
                            color = OrtziColors.Ink3,
                            modifier = Modifier.padding(end = 8.dp),
                        )
                    }
                    Text(
                        text = msg.text,
                        fontSize = 14.5.sp,
                        color = OrtziColors.Ink2,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    if (index == 0 && queue.held) {
                        SecondaryButton(
                            label = "Resume",
                            onClick = onResume,
                            horizontalPadding = 12.dp,
                            modifier = Modifier
                                .padding(horizontal = 4.dp)
                                .testTag("resume_queue_button"),
                        )
                    }
                    OrtziIconButton(
                        resId = R.drawable.ic_pencil,
                        contentDescription = "Edit queued message",
                        onClick = { onEdit(msg.id, msg.text) },
                        iconSize = 15.dp,
                        tint = OrtziColors.Ink3,
                        modifier = Modifier.testTag("queue_edit_${msg.id}"),
                    )
                    OrtziIconButton(
                        resId = R.drawable.ic_x,
                        contentDescription = "Remove queued message",
                        onClick = { onRemove(msg.id) },
                        iconSize = 15.dp,
                        tint = OrtziColors.Ink3,
                        modifier = Modifier.testTag("queue_remove_${msg.id}"),
                    )
                }
                }
                }
                }
            }
        }
    }
}

@Composable
private fun TranscriptUserFiles(
    itemId: String,
    files: List<FileRef>,
    maxWidth: Dp,
) {
    val imageMaxWidth = if (maxWidth < 240.dp) maxWidth else 240.dp
    val acts = LocalMessageActs.current
    fun pictureOf(file: FileRef) = file.image?.takeIf { file.kind == FileKind.IMAGE }
    val pictures = files.filter { pictureOf(it) != null }
    val places = remember { Places() }.apply { room = maxWidth }
    places.Hold {
        files.map { file ->
            pictureOf(file)?.let { heightOfChatPicture(it, imageMaxWidth) } ?: CHIP_HEIGHT
        }
    }
    Column(
        horizontalAlignment = Alignment.End,
        verticalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier.testTag("transcript_files_$itemId"),
    ) {
        files.forEachIndexed { index, file ->
            val chip = @Composable {
                FileChip(itemId, file, Modifier.testTag("transcript_file_chip_${itemId}_$index"))
            }
            val image = pictureOf(file)
            Box(modifier = places.at(index).widthIn(max = maxWidth)) {
                if (image == null) {
                    chip()
                    return@Box
                }
                ChatPicture(
                    image = image,
                    name = file.name,
                    maxWidth = imageMaxWidth,
                    modifier = Modifier
                        .testTag("transcript_file_image_${itemId}_$index")
                        .clip(RoundedCornerShape(OrtziRadii.Bubble))
                        .clickable(onClickLabel = "Open", role = Role.Button) {
                            acts.show(Viewed(acts.conversationId, itemId, pictures, pictures.indexOf(file)))
                        },
                    standIn = sentPictures[sentKey(file.name, file.sizeBytes?.toLong())],
                    unread = chip,
                )
            }
        }
    }
}

/** A file on its way to the gateway. Once it is there it is a [FileChip]. */
@Composable
private fun TranscriptFileChip(
    name: String,
    sizeBytes: Long?,
    isImage: Boolean,
    maxWidth: Dp,
    modifier: Modifier = Modifier,
) = Chip(
    icon = if (isImage) R.drawable.ic_image else R.drawable.ic_file,
    name = name,
    small = sizeBytes?.let(AttachmentPolicy::formatFileSize),
    modifier = modifier.widthIn(max = maxWidth),
)

@Composable
internal fun rememberVoiceMicStarter(
    state: OrtziState,
    onReady: () -> Boolean,
): () -> Unit {
    val view = LocalView.current
    // A tick tells that the microphone records.
    val start = { if (onReady()) view.tick() }
    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            start()
        } else {
            state.onVoicePermissionDenied()
        }
    }
    return {
        if (state.hasRecordAudioPermission()) {
            start()
        } else {
            permissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
        }
    }
}

/** Under a message of his that did not go: why, and what he can do with it. */
@Composable
private fun NotSent(
    id: String,
    reason: String?,
    onSendAgain: () -> Unit,
    onEdit: (() -> Unit)?,
    onDiscard: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), horizontalAlignment = Alignment.End) {
        Text(
            text = buildAnnotatedString {
                withStyle(SpanStyle(color = OrtziColors.Bad, fontWeight = OrtziWeights.Medium)) {
                    append("Not sent")
                }
                if (reason != null) append(" · $reason")
            },
            fontSize = 13.sp,
            lineHeight = 18.sp,
            color = OrtziColors.Ink3,
            textAlign = TextAlign.End,
            modifier = Modifier
                .padding(end = 6.dp)
                .testTag("not_sent_$id"),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            QuietButton(
                label = "Send again",
                onClick = onSendAgain,
                horizontalPadding = 12.dp,
                modifier = Modifier.testTag("unsent_retry_$id"),
            )
            if (onEdit != null) {
                QuietButton(
                    label = "Edit",
                    onClick = onEdit,
                    horizontalPadding = 12.dp,
                    modifier = Modifier.testTag("unsent_edit_$id"),
                )
            }
            QuietButton(
                label = "Discard",
                onClick = onDiscard,
                horizontalPadding = 12.dp,
                modifier = Modifier.testTag("unsent_discard_$id"),
            )
        }
    }
}

@Composable
internal fun PendingSendRow(
    item: PendingSend,
    onRetry: () -> Unit,
    onDiscard: () -> Unit,
    onEdit: () -> Unit,
) {
    val failed = item.status as? PendingSendStatus.Failed
    val isInFlight = failed == null

    when (val payload = item.payload) {
        is PendingSendPayload.Voice -> {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 20.dp)
                    .testTag("pending_voice_${item.id}"),
                horizontalAlignment = Alignment.End,
            ) {
                BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
                    OwnBubble(
                        maxWidth = maxWidth * BUBBLE_SHARE,
                        tag = "pending_voice_bubble_${item.id}",
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .then(if (isInFlight) Modifier.alpha(PENDING_ALPHA) else Modifier),
                    ) {
                        VoiceBubbleContent(
                            itemId = item.id,
                            seconds = payload.seconds,
                            transcript = if (isInFlight) "Transcribing…" else "",
                            transcriptFontFamily = AlloFontFamily,
                        )
                    }
                }

                if (failed != null) {
                    Text(
                        text = failed.reason,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        textAlign = TextAlign.End,
                        modifier = Modifier
                            .padding(top = 6.dp, end = 6.dp)
                            .testTag("pending_voice_error_${item.id}"),
                    )
                    Row(
                        modifier = Modifier.padding(top = 2.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        QuietButton(
                            label = "Try again",
                            onClick = onRetry,
                            horizontalPadding = 12.dp,
                            modifier = Modifier.testTag("pending_voice_retry_${item.id}"),
                        )
                        QuietButton(
                            label = "Discard",
                            onClick = onDiscard,
                            horizontalPadding = 12.dp,
                            modifier = Modifier.testTag("pending_voice_discard_${item.id}"),
                        )
                    }
                }
            }
        }

        is PendingSendPayload.Files -> {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 20.dp)
                    .testTag("pending_files_${item.id}"),
                horizontalAlignment = Alignment.End,
            ) {
                BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
                    val bubbleMaxWidth = maxWidth * BUBBLE_SHARE
                    val imageMaxWidth = if (bubbleMaxWidth < 240.dp) bubbleMaxWidth else 240.dp
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .then(if (isInFlight) Modifier.alpha(PENDING_ALPHA) else Modifier)
                            .testTag("pending_files_bubble_${item.id}"),
                        horizontalAlignment = Alignment.End,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        payload.files.forEach { file ->
                            val thumb = file.thumbnail
                            if (file.isImage && thumb != null) {
                                val (drawW, drawH) = remember(thumb.width, thumb.height, imageMaxWidth) {
                                    fitTranscriptImageSize(
                                        pixelWidth = thumb.width,
                                        pixelHeight = thumb.height,
                                        maxWidth = imageMaxWidth,
                                    )
                                }
                                val shape = RoundedCornerShape(OrtziRadii.Bubble)
                                Image(
                                    bitmap = thumb,
                                    contentDescription = file.name,
                                    contentScale = ContentScale.Fit,
                                    modifier = Modifier
                                        .size(width = drawW, height = drawH)
                                        .clip(shape)
                                        .background(OrtziColors.Sunk)
                                        .border(1.dp, OrtziColors.Line, shape),
                                )
                            } else {
                                TranscriptFileChip(
                                    name = file.name,
                                    sizeBytes = file.sizeBytes,
                                    isImage = file.isImage,
                                    maxWidth = bubbleMaxWidth,
                                )
                            }
                        }

                        if (payload.text.isNotBlank()) {
                            OwnBubble(maxWidth = bubbleMaxWidth, tag = "pending_files_text_${item.id}") {
                                Text(
                                    text = payload.text,
                                    fontFamily = AlloChatFontFamily,
                                    fontSize = 16.sp,
                                    lineHeight = 24.sp,
                                    color = OrtziColors.Bg,
                                )
                            }
                        }
                    }
                }

                if (isInFlight) {
                    Text(
                        text = "Sending…",
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        textAlign = TextAlign.End,
                        modifier = Modifier
                            .padding(top = 5.dp, end = 6.dp)
                            .testTag("pending_files_status_${item.id}"),
                    )
                }

                if (failed != null) {
                    NotSent(
                        id = item.id,
                        reason = failed.reason,
                        onSendAgain = onRetry,
                        onEdit = onEdit,
                        onDiscard = onDiscard,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun VoiceBubbleContent(
    itemId: String,
    seconds: Int,
    transcript: String,
    transcriptFontFamily: FontFamily = AlloChatFontFamily,
    selectable: Boolean = false,
) {
    val durationLabel = VoiceRecordingMath.formatDuration(seconds)
    val bars = remember { VoiceRecordingMath.bubbleBarHeightsDp(22) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier.semantics { contentDescription = "Voice note, $durationLabel" }.offersCopyMessage(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            OrtziIcon(
                resId = R.drawable.ic_mic,
                contentDescription = null,
                size = 14.dp,
                tint = OrtziColors.OnInk2,
            )
            Canvas(
                modifier = Modifier
                    .width(86.dp)
                    .height(18.dp),
            ) {
                val barW = 2.dp.toPx()
                val gap = 2.dp.toPx()
                val radius = CornerRadius(1.dp.toPx(), 1.dp.toPx())
                bars.forEachIndexed { idx, hDp ->
                    val h = hDp.dp.toPx().coerceAtMost(size.height)
                    val x = idx * (barW + gap)
                    val y = (size.height - h) / 2f
                    drawRoundRect(
                        color = OrtziColors.OnInk2,
                        topLeft = Offset(x, y),
                        size = Size(barW, h),
                        cornerRadius = radius,
                    )
                }
            }
            Text(
                text = durationLabel,
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.OnInk2,
                maxLines = 1,
                modifier = Modifier.testTag("voice_duration_$itemId"),
            )
        }
        if (transcript.isNotBlank()) {
            val marked = rememberMarked(cachedInlineMarkdown(transcript), onInk = true)
            val words = @Composable {
                Text(
                    text = marked.text,
                    fontFamily = transcriptFontFamily,
                    fontSize = 16.sp,
                    lineHeight = 24.sp,
                    color = OrtziColors.Bg,
                    onTextLayout = marked.onLayout,
                    modifier = marked.modifier.offersCopyMessage(),
                )
            }
            if (selectable) SelectionContainer { words() } else words()
        }
    }
}

@Composable
internal fun ComposerBox(
    botName: String,
    composer: Composer,
    draft: String,
    isEditingQueued: Boolean,
    onDraftChange: (String) -> Unit,
    onSubmit: () -> Unit,
    onQueue: () -> Unit,
    onCancelEdit: () -> Unit,
    onOpenControls: () -> Unit = {},
    /** The sheet of the name is open: the composer stays open under it. */
    controlsOpen: Boolean = false,
    request: Request? = null,
    submitting: Boolean = false,
    focusRequester: FocusRequester? = null,
    voiceRecording: VoiceRecordingUiState? = null,
    onMicClick: () -> Unit = {},
    onVoiceDiscard: () -> Unit = {},
    onVoiceSend: () -> Unit = {},
    attachments: List<PickedAttachment> = emptyList(),
    attachmentError: String? = null,
    attach: AttachButton? = null,
    onRemoveAttachment: (String) -> Unit = {},
    modelOption: ModelOption? = null,
    modelRefusal: String? = null,
    onUseModel: () -> Unit = {},
    cursor: Cursor? = null,
    /** What the core says of the draft, for a "/" at its start. */
    slash: SlashList? = null,
    modifier: Modifier = Modifier,
) {
    if (voiceRecording != null) {
        VoiceRecordingBar(
            recording = voiceRecording,
            onDiscard = onVoiceDiscard,
            onSend = onVoiceSend,
            modifier = modifier,
        )
        return
    }

    var focused by remember { mutableStateOf(false) }
    val hasText = draft.trim().isNotEmpty()
    val hasAttachments = attachments.isNotEmpty()
    val ui = ComposerPolicy.resolve(
        botName = botName,
        turnRunning = composer.turnRunning,
        request = request,
        isEditingQueued = isEditingQueued,
        hasText = hasText,
        hasAttachments = hasAttachments,
        submitting = submitting,
        waits = slash?.waits == true || composer.waits,
    )

    // At rest it is one row. It opens for anything that he is doing with it.
    val open = focused || draft.isNotEmpty() || hasAttachments || isEditingQueued || controlsOpen

    // The field's caret is kept here, so that a completion can put it after what it wrote, and
    // with it what a keyboard is composing: a String knows neither.
    var held by remember { mutableStateOf(TextFieldValue(draft)) }
    val value = held.copy(text = draft)
    // The text that the owner of the draft heard last. It is ahead of [draft] until the screen follows.
    var reported by remember(draft) { mutableStateOf(draft) }
    SideEffect {
        if (value.selection != held.selection || value.composition != held.composition) held = value
    }

    // Once closed, the list stays closed until he starts a new "/".
    val asked = draft.trimStart().startsWith('/')
    var closed by remember(asked) { mutableStateOf(false) }
    val rows = if (focused && !closed && !isEditingQueued) slash?.rows.orEmpty() else emptyList()
    if (rows.isNotEmpty()) BackClosesFirst { closed = true }
    val complete = { row: SlashRow ->
        val completed = "/${row.name} "
        held = TextFieldValue(completed, TextRange(completed.length))
        onDraftChange(completed)
    }

    // An Enter that sent spends this frame. A second one in it would still see the words, and
    // would find nothing left to send, which stops a turn.
    var spent by remember { mutableStateOf(false) }
    LaunchedEffect(spent) {
        if (spent) {
            withFrameNanos {}
            spent = false
        }
    }

    /**
     * Enter does what the send button does. With nothing to send it does nothing: it is never Stop.
     * Under the list it first completes the first row, unless that name is typed whole.
     */
    fun onEnter() {
        if (spent || submitting || (reported.isBlank() && !hasAttachments)) return
        spent = true
        val row = rows.firstOrNull()
        if (row != null && "/${row.name}" != reported) complete(row) else onSubmit()
    }

    // The list pops up over the field, and closes toward it.
    val list = rows.takeIf { it.isNotEmpty() }
    ListOver(
        list = {
            InAndOut(list, POP_IN_MS, OrtziMotion.QUICK_MS, look = { come, gone -> popLook(come, gone) }) {
                SlashRows(it, complete)
            }
        },
        modifier = modifier,
    ) {
    ComposerSurface(Modifier.testTag("composer_box")) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(3.dp),
        ) {
            FoldOf(attachments.takeIf { hasAttachments }) { shown ->
                ComposerAttachmentStrip(
                    attachments = shown,
                    onRemove = onRemoveAttachment,
                )
            }

            FoldOf(attachmentError) { attachmentError ->
                Text(
                    text = attachmentError,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 16.dp, top = 8.dp)
                        .testTag("composer_attachment_error"),
                )
            }

            FoldOf(composer.confirm) { ConfirmLine(it.text, onUseModel) }

            FoldOf(ComposerPolicy.greyLine(modelRefusal, composer)) { line ->
                Text(
                    text = line,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    // Two lines: the reason is at the end of the sentence.
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 16.dp, top = 8.dp)
                        .testTag("composer_model_refusal"),
                )
            }

            val model = composer.modelName.ifBlank { "Model" }
            val effort = ModelSelector.nameEffort(composer.effort, modelOption)
            val spoken = composerSpoken(model, composer.provider, effort, composer.approvals)
            ComposerRows(
                open = open,
                lead = {
                    SunkCircleButton(
                        resId = R.drawable.ic_paperclip,
                        contentDescription = "Attach a file",
                        onClick = { if (!isEditingQueued) attach?.press() },
                        tint = if (isEditingQueued) OrtziColors.Ink4 else OrtziColors.Ink2,
                        modifier = Modifier.attachAnchor(attach).testTag("composer_attach"),
                    )
                    if (isEditingQueued) LaunchedEffect(attach) { attach?.close() }
                },
                field = {
                    BasicTextField(
                        value = value,
                        onValueChange = { next ->
                            held = next
                            // A move of the caret is not a change of the draft.
                            if (next.text != reported) {
                                reported = next.text
                                onDraftChange(next.text)
                            }
                        },
                        textStyle = OrtziBaseTextStyle.copy(
                            fontSize = 16.sp,
                            lineHeight = 24.sp,
                            color = OrtziColors.Ink,
                        ),
                        cursorBrush = SolidColor(OrtziColors.Ink),
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                        decorationBox = { innerTextField ->
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp, max = 168.dp)
                                    .padding(horizontal = 8.dp, vertical = 12.dp),
                                contentAlignment = Alignment.CenterStart,
                            ) {
                                if (draft.isEmpty()) {
                                    Text(
                                        text = ui.placeholder,
                                        fontSize = 16.sp,
                                        lineHeight = 24.sp,
                                        color = OrtziColors.Ink3,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                innerTextField()
                            }
                        },
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp, max = 168.dp)
                            .then(if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier)
                            .then(if (cursor != null) Modifier.takes(cursor).holds(cursor) else Modifier)
                            .onFocusChanged { focused = it.isFocused }
                            // Before the soft keyboard: it takes a hardware Enter for itself, as a line.
                            .onPreInterceptKeyBeforeSoftKeyboard {
                                val event = it.nativeKeyEvent
                                // While the keyboard composes, the press is its own: it takes a candidate.
                                if (!isSendKey(event) || held.composition != null) {
                                    return@onPreInterceptKeyBeforeSoftKeyboard false
                                }
                                // A held key sends once. Its repeats add no line either.
                                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) onEnter()
                                true
                            }
                            .testTag("composer_input"),
                    )
                },
                name = {
                    ComposerName(
                        model = model,
                        effort = effort,
                        provider = composer.provider,
                        spoken = spoken,
                        sheetOpen = controlsOpen,
                        onClick = onOpenControls,
                    )
                },
                trailing = {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (isEditingQueued) {
                            QuietButton(
                                label = "Cancel",
                                onClick = onCancelEdit,
                                horizontalPadding = 10.dp,
                            )
                        } else if (ui.showQueueButton) {
                            QuietButton(
                                label = "Queue",
                                onClick = onQueue,
                                horizontalPadding = 10.dp,
                                modifier = Modifier.testTag("queue_button"),
                            )
                        }
                        // Open, the mark stands before the name instead.
                        val provider = composer.provider
                        if (provider != null && !open) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier
                                    .size(48.dp)
                                    .clip(CircleShape)
                                    .clickable(role = Role.Button, onClick = onOpenControls)
                                    .semantics { contentDescription = spoken }
                                    .testTag("composer_mark"),
                            ) { ProviderMark(provider, 18.dp) }
                        }
                        if (ui.showMicButton && ui.showActionButton) {
                            // One ink button in the composer: beside Stop the microphone is quiet.
                            OrtziIconButton(
                                resId = R.drawable.ic_mic,
                                contentDescription = "Record a voice note",
                                onClick = onMicClick,
                                iconSize = 20.dp,
                                tint = OrtziColors.Ink2,
                                modifier = Modifier.testTag("composer_mic"),
                            )
                        }
                        // The microphone, Send and Stop share one place: one becomes the other.
                        val place = when {
                            ui.showActionButton -> ActionPlace(ui.mode, ui.actionEnabled, submitting)
                            ui.showMicButton -> null
                            else -> return@Row
                        }
                        IconPlace(place, key = { it?.icon }) { shown ->
                            if (shown == null) {
                                InkCircleButton(
                                    onClick = onMicClick,
                                    modifier = Modifier
                                        .semantics { contentDescription = "Record a voice note" }
                                        .testTag("composer_mic"),
                                ) { InkCircleIcon(R.drawable.ic_mic) }
                            } else {
                                ComposerActionButton(
                                    mode = shown.mode,
                                    enabled = shown.enabled,
                                    submitting = shown.submitting,
                                    onClick = onSubmit,
                                )
                            }
                        }
                    }
                },
            )
        }
    }
    }
}

/** Enter or the keypad's, without Shift, on a real keyboard. A soft keyboard's Enter is a line. */
private fun isSendKey(event: KeyEvent): Boolean =
    (event.keyCode == KeyEvent.KEYCODE_ENTER || event.keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER) &&
        !event.isShiftPressed &&
        event.flags and KeyEvent.FLAG_SOFT_KEYBOARD == 0

/** White, with one faint line and the softest shadow: the composer and the bar of a recording. */
@Composable
private fun ComposerSurface(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val shape = RoundedCornerShape(OrtziRadii.Composer)
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .dropShadow(
                shape,
                Shadow(radius = 8.dp, color = OrtziColors.FieldShadow, offset = DpOffset(0.dp, 2.dp)),
            ),
        shape = shape,
        color = OrtziColors.Bg,
        border = BorderStroke(1.dp, OrtziColors.FieldLine),
        content = content,
    )
}

/** What adds to a message, or throws a recording away: a sunk circle of 40 dp. */
@Composable
private fun SunkCircleButton(
    @DrawableRes resId: Int,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = OrtziColors.Ink2,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .size(48.dp)
            .clip(CircleShape)
            .clickable(role = Role.Button, onClick = onClick),
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier.size(40.dp).background(OrtziColors.Sunk, CircleShape),
        ) {
            OrtziIcon(resId = resId, contentDescription = contentDescription, size = 20.dp, tint = tint)
        }
    }
}

@Composable
private fun InkCircleIcon(@DrawableRes resId: Int, size: Dp = 20.dp, tint: Color = OrtziColors.Bg) =
    OrtziIcon(resId = resId, contentDescription = null, size = size, tint = tint)

private const val COMPOSER_OPEN_MILLIS = 200

/**
 * The field and the buttons in one row, or, when [open], the field above one row of buttons. Every
 * part keeps its place in the composition, so the field keeps its focus, its text and its caret.
 * The system's animator scale applies: with reduced motion there is no movement.
 */
@Composable
private fun ComposerRows(
    open: Boolean,
    lead: @Composable () -> Unit,
    field: @Composable () -> Unit,
    name: @Composable () -> Unit,
    trailing: @Composable () -> Unit,
) {
    val openness by animateFloatAsState(
        targetValue = if (open) 1f else 0f,
        animationSpec = tween(COMPOSER_OPEN_MILLIS, easing = OrtziMotion.Out),
        label = "composer_open",
    )
    val named = open || openness > 0f
    Layout(
        contents = listOf(lead, field, { if (named) name() }, trailing),
        modifier = Modifier.fillMaxWidth(),
    ) { (leads, fields, names, trails), constraints ->
        val loose = constraints.copy(minWidth = 0, minHeight = 0)
        val width = constraints.maxWidth
        val side = 6.dp.roundToPx()
        val before = leads.single().measure(loose)
        val after = trails.single().measure(loose)
        val between = (width - before.width - after.width).coerceAtLeast(0)
        val fieldWidth = lerp(between, width - 2 * side, openness)
        val text = fields.single().measure(loose.copy(minWidth = fieldWidth, maxWidth = fieldWidth))
        val control = names.singleOrNull()?.measure(loose.copy(maxWidth = between))
        val buttons = maxOf(before.height, after.height, control?.height ?: 0)
        val height = lerp(maxOf(text.height, before.height, after.height), text.height + buttons, openness)
        layout(width, height) {
            text.place(lerp(before.width, side, openness), 0)
            before.place(0, height - before.height)
            after.place(width - after.width, height - after.height)
            control?.placeWithLayer(before.width, height - control.height) { alpha = openness }
        }
    }
}

/** What TalkBack reads of the composer's model. It says nothing about approvals that are not read. */
private fun composerSpoken(model: String, provider: ProviderSign?, effort: String?, approvals: Approvals?): String =
    listOfNotNull(
        "Model $model",
        provider?.let { "provider ${it.name}" },
        effort?.let { "effort $it" },
        approvals?.rows?.firstOrNull { it.choice == approvals.current }?.let { "approvals ${it.label}" },
    ).joinToString(", ")

/** The one quiet control of the provider's mark, the model and the effort. It opens the sheet. */
@Composable
private fun ComposerName(
    model: String,
    effort: String?,
    provider: ProviderSign?,
    spoken: String,
    sheetOpen: Boolean,
    onClick: () -> Unit,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier
            .heightIn(min = 48.dp)
            .widthIn(min = 48.dp)
            .clip(RoundedCornerShape(24.dp))
            .background(if (sheetOpen) OrtziColors.Sel else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = spoken }
            .testTag("composer_name")
            .padding(horizontal = 10.dp),
    ) {
        provider?.let { ProviderMark(it, 15.dp) }
        // A long name is cut; the effort beside it stays whole.
        Text(
            text = model,
            fontSize = 14.sp,
            fontWeight = OrtziWeights.Medium,
            color = OrtziColors.Ink2,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false).testTag("composer_name_model"),
        )
        if (effort != null) {
            Text(
                text = effort,
                fontSize = 14.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
                softWrap = false,
                modifier = Modifier.testTag("composer_name_effort"),
            )
        }
    }
}

@Composable
private fun ComposerAttachmentStrip(
    attachments: List<PickedAttachment>,
    onRemove: (String) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 2.dp)
            .testTag("composer_attachments"),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        attachments.forEach { file ->
            if (file.isImage) {
                Box(
                    modifier = Modifier
                        .size(68.dp)
                        .testTag("composer_attachment_${file.id}"),
                ) {
                    val thumbShape = RoundedCornerShape(OrtziRadii.R3)
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomStart)
                            .size(56.dp)
                            .clip(thumbShape)
                            .background(OrtziColors.Sunk)
                            .border(1.dp, OrtziColors.Line, thumbShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        val thumb = file.thumbnail
                        if (thumb != null) {
                            Image(
                                bitmap = thumb,
                                contentDescription = file.name,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize(),
                            )
                        } else {
                            OrtziIcon(
                                resId = R.drawable.ic_image,
                                contentDescription = file.name,
                                size = 20.dp,
                                tint = OrtziColors.Ink3,
                            )
                        }
                    }
                    Box(
                        contentAlignment = Alignment.TopEnd,
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .size(48.dp)
                            .clickable(role = Role.Button, onClick = { onRemove(file.id) })
                            .semantics { contentDescription = "Remove ${file.name}" }
                            .testTag("composer_attachment_remove_${file.id}"),
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .padding(top = 2.dp, end = 2.dp)
                                .size(20.dp)
                                .clip(CircleShape)
                                .background(OrtziColors.Ink)
                                .border(1.5.dp, OrtziColors.Bg, CircleShape),
                        ) {
                            OrtziIcon(
                                resId = R.drawable.ic_x,
                                contentDescription = null,
                                size = 11.dp,
                                tint = OrtziColors.Bg,
                            )
                        }
                    }
                }
            } else {
                Row(
                    modifier = Modifier
                        .height(56.dp)
                        .widthIn(min = 128.dp, max = 224.dp)
                        .clip(RoundedCornerShape(OrtziRadii.R3))
                        .background(OrtziColors.Sunk)
                        .padding(start = 12.dp)
                        .testTag("composer_attachment_${file.id}"),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OrtziIcon(
                        resId = R.drawable.ic_file_text,
                        contentDescription = null,
                        size = 18.dp,
                        tint = OrtziColors.Ink2,
                    )
                    Column(
                        modifier = Modifier
                            .weight(1f, fill = false)
                            .padding(start = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(1.dp),
                    ) {
                        Text(
                            text = file.name,
                            fontSize = 13.5.sp,
                            lineHeight = 18.sp,
                            fontWeight = OrtziWeights.Medium,
                            color = OrtziColors.Ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        val sizeBytes = file.sizeBytes
                        if (sizeBytes != null) {
                            Text(
                                text = AttachmentPolicy.formatFileSize(sizeBytes),
                                fontSize = 12.sp,
                                lineHeight = 16.sp,
                                color = OrtziColors.Ink3,
                                maxLines = 1,
                            )
                        }
                    }
                    OrtziIconButton(
                        resId = R.drawable.ic_x,
                        contentDescription = "Remove ${file.name}",
                        onClick = { onRemove(file.id) },
                        iconSize = 15.dp,
                        tint = OrtziColors.Ink3,
                        modifier = Modifier.testTag("composer_attachment_remove_${file.id}"),
                    )
                }
            }
        }
    }
}

@Composable
private fun VoiceRecordingBar(
    recording: VoiceRecordingUiState,
    onDiscard: () -> Unit,
    onSend: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val statusText = when (recording.phase) {
        VoiceRecordingPhase.RECORDING -> "Recording"
        VoiceRecordingPhase.STOPPED -> "Recorded"
    }
    val dotColor = if (recording.phase == VoiceRecordingPhase.RECORDING) {
        OrtziColors.Ink
    } else {
        OrtziColors.Ink3
    }

    ComposerSurface(
        modifier
            .semantics { contentDescription = "Recording a voice note" }
            .testTag("voice_recording_bar"),
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 3.dp, top = 3.dp, end = 3.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SunkCircleButton(
                    resId = R.drawable.ic_trash_2,
                    contentDescription = "Discard the voice note",
                    onClick = onDiscard,
                    modifier = Modifier.testTag("voice_discard"),
                )

                Spacer(modifier = Modifier.width(8.dp))

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Canvas(modifier = Modifier.size(7.dp)) {
                        drawCircle(color = dotColor)
                    }
                    Text(
                        text = statusText,
                        fontSize = 15.sp,
                        lineHeight = 20.sp,
                        color = OrtziColors.Ink2,
                        maxLines = 1,
                        modifier = Modifier.testTag("voice_status"),
                    )
                }

                Spacer(modifier = Modifier.width(8.dp))

                Text(
                    text = VoiceRecordingMath.formatDuration(recording.elapsedSeconds),
                    fontSize = 15.sp,
                    lineHeight = 20.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                    modifier = Modifier.testTag("voice_timer"),
                )

                Spacer(modifier = Modifier.weight(1f))

                InkCircleButton(
                    onClick = onSend,
                    modifier = Modifier
                        .semantics { contentDescription = "Send the voice note" }
                        .testTag("voice_send"),
                ) { InkCircleIcon(R.drawable.ic_arrow_up) }
            }

            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 14.dp)
                    .height(30.dp)
                    .testTag("voice_waveform"),
            ) {
                val levels = recording.levels
                if (levels.isEmpty()) return@Canvas
                val barW = 2.dp.toPx()
                val minH = 3.dp.toPx()
                val maxH = size.height.coerceAtLeast(minH)
                val radius = CornerRadius(1.dp.toPx(), 1.dp.toPx())
                val step = if (levels.size > 1) {
                    (size.width - barW) / (levels.size - 1).toFloat()
                } else {
                    0f
                }
                val fadeEnd = (levels.size * 0.35f).coerceAtLeast(1f)
                levels.forEachIndexed { idx, rawLevel ->
                    val level = rawLevel.coerceIn(0f, 1f)
                    val h = minH + (maxH - minH) * level
                    val x = idx * step
                    val y = (size.height - h) / 2f
                    val edgeFade = (idx / fadeEnd).coerceIn(0.32f, 1f)
                    val baseColor = if (level <= 0.01f) OrtziColors.Ink4 else OrtziColors.Ink2
                    drawRoundRect(
                        color = baseColor.copy(alpha = baseColor.alpha * edgeFade),
                        topLeft = Offset(x, y),
                        size = Size(barW, h),
                        cornerRadius = radius,
                    )
                }
            }
        }
    }
}

/** What the action button of the composer shows; `icon` tells one drawing from another. */
private data class ActionPlace(val mode: ComposerActionMode, val enabled: Boolean, val submitting: Boolean) {
    val icon: String get() = when {
        mode == ComposerActionMode.STOP -> "stop"
        submitting -> "sending"
        mode == ComposerActionMode.SAVE -> "save"
        else -> "send"
    }
}

@Composable
private fun ComposerActionButton(
    mode: ComposerActionMode,
    enabled: Boolean,
    submitting: Boolean = false,
    onClick: () -> Unit,
) {
    val label = when (mode) {
        ComposerActionMode.STOP -> "Stop the turn"
        ComposerActionMode.STEER -> "Send as a steer"
        ComposerActionMode.SAVE -> "Save queued message"
        ComposerActionMode.SEND -> "Send"
    }
    InkCircleButton(
        onClick = onClick,
        enabled = enabled,
        // On its way it keeps its ink: a stop is always on.
        inked = enabled || submitting,
        modifier = Modifier
            .semantics { contentDescription = label }
            .testTag("composer_action"),
    ) {
        when {
            mode == ComposerActionMode.STOP -> InkCircleIcon(R.drawable.ic_square, size = 11.dp)
            submitting -> WorkingSpinner(
                modifier = Modifier.testTag("composer_sending_spinner"),
                size = 14.dp,
                trackColor = OrtziColors.Bg.copy(alpha = 0.28f),
                indicatorColor = OrtziColors.Bg,
            )
            // A steer goes like a message: one round button, with its own words for TalkBack.
            else -> InkCircleIcon(
                resId = if (mode == ComposerActionMode.SAVE) R.drawable.ic_check else R.drawable.ic_arrow_up,
                tint = if (enabled) OrtziColors.Bg else OrtziColors.Ink4,
            )
        }
    }
}
