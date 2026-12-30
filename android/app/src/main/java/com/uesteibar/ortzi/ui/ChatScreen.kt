package com.uesteibar.ortzi.ui

import android.Manifest
import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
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
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import kotlin.math.roundToInt
import androidx.compose.ui.layout.layout
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.relocation.BringIntoViewRequester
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.key
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import androidx.compose.ui.unit.sp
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
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationKind
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import java.util.Base64
import java.util.Locale
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.Queue
import uniffi.ortzi_core.Request
import uniffi.ortzi_core.StatusLine
import uniffi.ortzi_core.Task
import uniffi.ortzi_core.TaskKind

@Composable
fun ChatScreen(
    conversation: Conversation,
    state: OrtziState,
    onBack: () -> Unit,
    onNewSessionHere: (PlaceRef) -> Unit,
    onOpenModelSheet: () -> Unit = {},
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

    val status = conversation.status
    val pendingSends = state.pendingSendsForConversation(conversation.id)
    val loadingOlder = state.loadingOlderConversationId == conversation.id
    val isGateway = state.sessionMode is SessionMode.Gateway
    val isOnline = state.roster?.connection?.state == null ||
        state.roster?.connection?.state == ConnectionState.ONLINE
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
    val maxTimeRevealPx = with(density) { TranscriptTimeDragMath.MAX_REVEAL_DP.dp.toPx() }
    val timeEdgeGuardPx = with(density) { TranscriptTimeDragMath.EDGE_GUARD_DP.dp.toPx() }
    val timeSlopPx = with(density) { TranscriptTimeDragMath.DRAG_SLOP_DP.dp.toPx() }
    val timeDragOffsetPx = remember(conversation.id) { Animatable(0f) }
    val showTimeGutter by remember(conversation.id) {
        derivedStateOf { timeDragOffsetPx.value < -1f }
    }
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
    val latestInitialPositioned by rememberUpdatedState(initialPositioned)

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
            if (!latestHasOlder || latestLoadingOlder) {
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
        null -> 0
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
            onBack = onBack,
            onNewSessionHere = {
                onNewSessionHere(
                    PlaceRef(botId = conversation.botId, projectId = conversation.projectId),
                )
            },
        )
        ConnectionBanner(connection = state.roster?.connection)

        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .clipToBounds()
                .pointerInput(conversation.id) {
                    val effectiveSlop = maxOf(timeSlopPx, viewConfiguration.touchSlop)
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        if (TranscriptTimeDragMath.isInLeftEdgeGuard(down.position.x, timeEdgeGuardPx)) {
                            return@awaitEachGesture
                        }
                        val downPos = down.position
                        val pointerId = down.id
                        var dragging = false

                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Main)
                            val change = event.changes.firstOrNull { it.id == pointerId } ?: break

                            if (!change.pressed) {
                                if (dragging) {
                                    change.consume()
                                }
                                break
                            }

                            if (!dragging) {
                                if (change.isConsumed) {
                                    break
                                }
                                val dx = change.position.x - downPos.x
                                val dy = change.position.y - downPos.y
                                if (TranscriptTimeDragMath.shouldYieldToVerticalScroll(dx, dy, effectiveSlop)) {
                                    break
                                }
                                if (dx > effectiveSlop && abs(dx) > abs(dy)) {
                                    break
                                }
                                if (TranscriptTimeDragMath.shouldStartLeftDrag(dx, dy, effectiveSlop)) {
                                    dragging = true
                                    change.consume()
                                    val tx = TranscriptTimeDragMath.computeTranslationX(dx, maxTimeRevealPx)
                                    coroutineScope.launch { timeDragOffsetPx.snapTo(tx) }
                                }
                            } else {
                                change.consume()
                                val dx = change.position.x - downPos.x
                                val tx = TranscriptTimeDragMath.computeTranslationX(dx, maxTimeRevealPx)
                                coroutineScope.launch { timeDragOffsetPx.snapTo(tx) }
                            }
                        }

                        if (dragging || timeDragOffsetPx.value != 0f) {
                            coroutineScope.launch {
                                timeDragOffsetPx.animateTo(
                                    targetValue = 0f,
                                    animationSpec = tween(
                                        durationMillis = TranscriptTimeDragMath.RELEASE_ANIM_MS,
                                        easing = FastOutSlowInEasing,
                                    ),
                                )
                            }
                        }
                    }
                },
        ) {
            LazyColumn(
                state = listState,
                reverseLayout = true,
                verticalArrangement = Arrangement.Top,
                modifier = Modifier
                    .fillMaxSize()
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
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .graphicsLayer { translationX = timeDragOffsetPx.value }
                                .padding(horizontal = 16.dp),
                        ) {
                            PendingSendRow(
                                item = item,
                                onRetry = { state.retryPendingSend(item.id) },
                                onDiscard = { state.discardPendingSend(item.id) },
                            )
                        }
                    }

                    if (status != null) {
                        item(key = "status_line", contentType = "status_line") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .graphicsLayer { translationX = timeDragOffsetPx.value }
                                    .padding(horizontal = 16.dp),
                            ) {
                                StatusLineRow(status = status)
                            }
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
                            }
                        },
                    ) { idx ->
                        val item = conversation.items[conversation.items.lastIndex - idx]
                        TranscriptRow(
                            item = item,
                            revealOffsetPx = { timeDragOffsetPx.value },
                            maxRevealPx = maxTimeRevealPx,
                            showTimeGutter = showTimeGutter,
                            peerOpen = item.id in openPeerIds,
                            onTogglePeer = onTogglePeer,
                        )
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

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 12.dp, bottom = 6.dp),
        ) {
            // An archived session takes no input until it is restored.
            val archived = conversation.archive.archived
            val request = conversation.request
            if (request != null && !archived) {
                RequestCard(
                    request = request,
                    onApprovalDecision = { decision ->
                        state.answerApproval(conversation.id, request.idOrEmpty(), decision)
                    },
                    onQuestionAnswer = { answer ->
                        state.answerQuestion(conversation.id, request.idOrEmpty(), answer)
                    },
                )
                Spacer(modifier = Modifier.height(10.dp))
            }

            val hasQueue = conversation.queue.messages.isNotEmpty() && !archived
            if (conversation.tasks.isNotEmpty()) {
                TasksTray(
                    conversationId = conversation.id,
                    tasks = conversation.tasks,
                    dockedToComposer = !hasQueue && !archived,
                    isStopping = { taskId -> state.isTaskStopping(conversation.id, taskId) },
                    stopError = { taskId -> state.taskStopError(conversation.id, taskId) },
                    onStopTask = { taskId -> state.stopTask(conversation.id, taskId) },
                    // Measured after what is below it, so a tall list never pushes the composer out.
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .then(
                            if (hasQueue || archived) {
                                Modifier.padding(bottom = 6.dp)
                            } else {
                                Modifier.offset(y = 1.dp)
                            },
                        ),
                )
            }

            if (hasQueue) {
                QueueTray(
                    queue = conversation.queue,
                    onResume = { state.resumeQueue(conversation.id) },
                    onEdit = { id, text -> state.beginEditQueued(conversation.id, id, text) },
                    onRemove = { id -> state.removeQueued(conversation.id, id) },
                    modifier = Modifier.offset(y = 1.dp),
                )
            }

            if (archived) {
                // The composer is gone, so nothing on screen could stop a recording.
                LaunchedEffect(Unit) { state.pauseVoiceRecording() }
                ArchivedFoot(onRestore = { state.restoreSession(conversation.id) })
            } else {
                val chatVoiceRecording = state.voiceRecording?.takeIf {
                    it.target == VoiceTarget.Conversation(conversation.id)
                }
                val startVoiceRecording = rememberVoiceMicStarter(state = state) {
                    state.startVoiceRecordingForConversation(conversation.id)
                }
                val pickFiles = rememberFilePickerLauncher(state = state) { uris ->
                    state.attachUrisForConversation(conversation.id, uris)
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
                    onOpenModelSheet = onOpenModelSheet,
                    onOpenEffortSheet = { state.openEffortSheet() },
                    voiceRecording = chatVoiceRecording,
                    onMicClick = startVoiceRecording,
                    onVoiceDiscard = { state.discardVoiceRecording() },
                    onVoiceSend = { state.sendVoiceRecording() },
                    attachments = state.attachedFilesFor(conversation.id),
                    attachmentError = state.attachmentErrorFor(conversation.id),
                    onAttachClick = pickFiles,
                    onRemoveAttachment = { id -> state.removeAttachedFile(conversation.id, id) },
                    modifier = Modifier.zIndex(1f),
                )
            }
        }
    }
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
        if (cursor == 0) return "status_line"
        cursor -= 1
    }
    val itemIdx = items.lastIndex - cursor
    return if (itemIdx in items.indices) items[itemIdx].id else null
}

private fun Request.idOrEmpty(): String = when (this) {
    is Request.Approval -> id
    is Request.Question -> id
}

@Composable
private fun ChatTopBar(
    conversation: Conversation,
    onBack: () -> Unit,
    onNewSessionHere: () -> Unit,
) {
    val isBotChat = conversation.kind == ConversationKind.BOT_CHAT
    val title = if (isBotChat) conversation.botName else conversation.title

    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(64.dp)
                .padding(horizontal = 4.dp),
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
                modifier = Modifier.padding(start = 2.dp, end = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                BotFace(face = conversation.face, size = 24.dp)
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    fontSize = 17.sp,
                    lineHeight = 22.sp,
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
            OrtziIconButton(
                resId = R.drawable.ic_plus,
                contentDescription = "New session in ${conversation.path}",
                onClick = onNewSessionHere,
                iconSize = 22.dp,
                tint = OrtziColors.Ink,
                modifier = Modifier.testTag("chat_plus"),
            )
        }
        HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
    }
}

@Composable
private fun TranscriptRow(
    item: Item,
    revealOffsetPx: () -> Float,
    maxRevealPx: Float,
    showTimeGutter: Boolean,
    peerOpen: Boolean,
    onTogglePeer: (String) -> Unit,
) {
    when (val body = item.body) {
        is ItemBody.Receipt -> {
            val isNotSent = body.text.equals("Not sent", ignoreCase = true)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .graphicsLayer { translationX = revealOffsetPx() }
                    .padding(horizontal = 16.dp),
            ) {
                if (isNotSent) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 6.dp, end = 6.dp)
                            .testTag("receipt_${item.id}"),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp, Alignment.End),
                    ) {
                        Text(
                            text = body.text,
                            fontSize = 12.5.sp,
                            lineHeight = 18.sp,
                            fontWeight = OrtziWeights.Medium,
                            color = OrtziColors.Bad,
                        )
                    }
                } else {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 18.dp)
                            .testTag("receipt_${item.id}"),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        OrtziIcon(
                            resId = R.drawable.ic_check,
                            contentDescription = null,
                            size = 14.dp,
                            tint = OrtziColors.Ink3,
                        )
                        Text(
                            text = "${body.text} · ${Formatting.formatClock(item.timeMs)}",
                            fontSize = 12.5.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink3,
                        )
                    }
                }
            }
        }

        is ItemBody.User -> {
            val clockText = remember(item.timeMs) { Formatting.formatClock(item.timeMs) }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 20.dp)
                    .heightIn(min = 48.dp)
                    .semantics { stateDescription = clockText }
                    .testTag("msg_${item.id}"),
                contentAlignment = Alignment.CenterEnd,
            ) {
                BoxWithConstraints(
                    modifier = Modifier
                        .fillMaxWidth()
                        .graphicsLayer { translationX = revealOffsetPx() }
                        .padding(horizontal = 16.dp),
                ) {
                    val bubbleMaxWidth = maxWidth * 0.86f
                    val voiceSeconds = body.voiceSeconds
                    val hasFiles = body.files.isNotEmpty()
                    val showTextBubble = voiceSeconds != null || body.text.isNotEmpty() || !hasFiles
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.End,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        if (hasFiles) {
                            TranscriptUserFiles(
                                itemId = item.id,
                                files = body.files,
                                maxWidth = bubbleMaxWidth,
                            )
                        }
                        if (showTextBubble || body.steer) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.End,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                if (body.steer) {
                                    Row(
                                        modifier = Modifier
                                            .padding(end = 10.dp)
                                            .testTag("steer_tag_${item.id}"),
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
                                            fontSize = 11.5.sp,
                                            fontWeight = OrtziWeights.MediumStrong,
                                            color = OrtziColors.Ink3,
                                        )
                                    }
                                }
                                if (showTextBubble) {
                                    Box(
                                        modifier = Modifier
                                            .weight(1f, fill = false)
                                            .widthIn(max = bubbleMaxWidth)
                                            .clip(RoundedCornerShape(20.dp))
                                            .background(OrtziColors.Sunk)
                                            .padding(horizontal = 14.dp, vertical = 10.dp)
                                            .then(
                                                if (voiceSeconds != null) {
                                                    Modifier.testTag("voice_bubble_${item.id}")
                                                } else {
                                                    Modifier.testTag("user_bubble_${item.id}")
                                                },
                                            ),
                                    ) {
                                        if (voiceSeconds != null) {
                                            VoiceBubbleContent(
                                                itemId = item.id,
                                                seconds = voiceSeconds.toInt(),
                                                transcript = body.text,
                                            )
                                        } else {
                                            val formatted = remember(body.text) {
                                                cachedInlineMarkdown(body.text, OrtziColors.BubbleInlineCodeBg)
                                            }
                                            SelectionContainer {
                                                Text(
                                                    text = formatted,
                                                    fontFamily = AlloChatFontFamily,
                                                    fontSize = 16.sp,
                                                    lineHeight = 24.sp,
                                                    color = OrtziColors.Ink,
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if (showTimeGutter) {
                    MessageGutterTime(
                        itemId = item.id,
                        clockText = clockText,
                        revealOffsetPx = revealOffsetPx,
                        maxRevealPx = maxRevealPx,
                        modifier = Modifier.align(Alignment.CenterEnd),
                    )
                }
            }
        }

        is ItemBody.Reply -> {
            val clockText = remember(item.timeMs) { Formatting.formatClock(item.timeMs) }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 20.dp)
                    .heightIn(min = 48.dp)
                    .semantics { stateDescription = clockText }
                    .testTag("msg_${item.id}"),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .graphicsLayer { translationX = revealOffsetPx() }
                        .padding(horizontal = 16.dp),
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
                    MarkdownReply(markdown = body.markdown)
                }
                if (showTimeGutter) {
                    MessageGutterTime(
                        itemId = item.id,
                        clockText = clockText,
                        revealOffsetPx = revealOffsetPx,
                        maxRevealPx = maxRevealPx,
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(top = 4.dp),
                    )
                }
            }
        }

        is ItemBody.Peer -> {
            val chevronRotation by animateFloatAsState(
                targetValue = if (peerOpen) 90f else 0f,
                animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
                label = "peer_chevron_${item.id}",
            )
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .graphicsLayer { translationX = revealOffsetPx() }
                    .padding(start = 16.dp, end = 16.dp, top = 18.dp)
                    .testTag("peer_${item.id}"),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Row(
                    modifier = Modifier
                        .heightIn(min = 48.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .clickable(role = Role.Button, onClick = { onTogglePeer(item.id) })
                        .padding(horizontal = 10.dp)
                        .semantics {
                            stateDescription = if (peerOpen) "Expanded" else "Collapsed"
                        }
                        .testTag("peer_toggle_${item.id}"),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp, Alignment.CenterHorizontally),
                ) {
                    Text(
                        text = "Message from ${body.from}",
                        fontSize = 12.5.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                    )
                    OrtziIcon(
                        resId = R.drawable.ic_chevron_right,
                        contentDescription = null,
                        size = 14.dp,
                        tint = OrtziColors.Ink3,
                        modifier = Modifier.rotate(chevronRotation),
                    )
                }
                if (peerOpen) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(OrtziColors.Sunk)
                            .padding(horizontal = 14.dp, vertical = 12.dp)
                            .testTag("peer_body_${item.id}"),
                    ) {
                        MarkdownReply(markdown = body.markdown)
                    }
                }
            }
        }
    }
}

@Composable
private fun MessageGutterTime(
    itemId: String,
    clockText: String,
    revealOffsetPx: () -> Float,
    maxRevealPx: Float,
    modifier: Modifier = Modifier,
) {
    val gutterSlidePx = with(LocalDensity.current) { 46.dp.toPx() }
    Text(
        text = clockText,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        color = OrtziColors.Ink3,
        maxLines = 1,
        modifier = modifier
            .padding(end = 12.dp)
            .graphicsLayer {
                val off = revealOffsetPx()
                val revealed = (-off).coerceIn(0f, maxRevealPx)
                translationX = (gutterSlidePx - revealed).coerceAtLeast(0f)
                alpha = TranscriptTimeDragMath.revealAlpha(off, maxRevealPx)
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
                modifier = Modifier.size(32.dp),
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

@Composable
private fun StatusLineRow(
    status: StatusLine,
) {
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(status.startedAtMs) {
        while (true) {
            delay(1_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    Row(
        modifier = Modifier
            .padding(top = 14.dp)
            .heightIn(min = 32.dp)
            .testTag("status_line"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        WorkingSpinner()
        Text(
            text = status.text,
            fontSize = 15.sp,
            lineHeight = 20.sp,
            color = OrtziColors.Ink2,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        Text(
            text = Formatting.formatElapsed(status.startedAtMs, nowMs),
            fontSize = 15.sp,
            lineHeight = 20.sp,
            color = OrtziColors.Ink3,
            maxLines = 1,
        )
    }
}

@Composable
private fun RequestCard(
    request: Request,
    onApprovalDecision: (ApprovalDecision) -> Unit,
    onQuestionAnswer: (String) -> Boolean,
) {
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(request) {
        while (true) {
            delay(30_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    val title = when (request) {
        is Request.Approval -> request.title
        is Request.Question -> request.title
    }
    val sinceMs = when (request) {
        is Request.Approval -> request.sinceMs
        is Request.Question -> request.sinceMs
    }

    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .testTag("request_card"),
        shape = RoundedCornerShape(14.dp),
        color = OrtziColors.Bg,
        border = BorderStroke(1.dp, OrtziColors.AttLine),
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(9.dp),
            ) {
                StatusMark(mark = Mark.NEEDS_YOU)
                Text(
                    text = title,
                    fontSize = 16.sp,
                    lineHeight = 22.sp,
                    fontWeight = OrtziWeights.SemiBold,
                    color = OrtziColors.Ink,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = Formatting.formatWaiting(sinceMs, nowMs),
                    fontSize = 12.sp,
                    color = OrtziColors.Ink3,
                )
            }

            when (request) {
                is Request.Approval -> {
                    Box(
                        modifier = Modifier
                            .padding(top = 10.dp)
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(OrtziColors.Sunk)
                            .padding(horizontal = 12.dp, vertical = 9.dp),
                    ) {
                        Text(
                            text = request.command,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 13.sp,
                            lineHeight = 20.sp,
                            color = OrtziColors.Ink,
                        )
                    }
                    if (request.reason.isNotBlank()) {
                        Text(
                            text = request.reason,
                            fontSize = 15.sp,
                            lineHeight = 22.sp,
                            color = OrtziColors.Ink2,
                            modifier = Modifier.padding(top = 10.dp),
                        )
                    }
                    Spacer(modifier = Modifier.height(12.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        QuietButton(
                            label = "Deny",
                            onClick = { onApprovalDecision(ApprovalDecision.DENY) },
                        )
                        SecondaryButton(
                            label = "Always in this session",
                            onClick = { onApprovalDecision(ApprovalDecision.ALLOW_SESSION) },
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    PrimaryButton(
                        label = "Allow once",
                        onClick = { onApprovalDecision(ApprovalDecision.ALLOW_ONCE) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                is Request.Question -> {
                    var freeAnswer by remember(request.id) { mutableStateOf("") }
                    if (request.choices.isNotEmpty()) {
                        Spacer(modifier = Modifier.height(12.dp))
                        FlexWrapButtons(
                            horizontalGap = 8.dp,
                            verticalGap = 8.dp,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            request.choices.forEach { choice ->
                                SecondaryButton(
                                    label = choice,
                                    onClick = {
                                        onQuestionAnswer(choice).let {}
                                    },
                                )
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(8.dp))
                    var inputFocused by remember { mutableStateOf(false) }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(50.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .border(
                                width = 1.dp,
                                color = if (inputFocused) OrtziColors.Ink4 else OrtziColors.Line,
                                shape = RoundedCornerShape(12.dp),
                            )
                            .padding(start = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        BasicTextField(
                            value = freeAnswer,
                            onValueChange = { freeAnswer = it },
                            singleLine = true,
                            textStyle = OrtziBaseTextStyle.copy(
                                fontSize = 16.sp,
                                color = OrtziColors.Ink,
                            ),
                            cursorBrush = SolidColor(OrtziColors.Ink),
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                            keyboardActions = KeyboardActions(
                                onSend = {
                                    if (freeAnswer.isNotBlank()) {
                                        val text = freeAnswer
                                        if (onQuestionAnswer(text)) {
                                            freeAnswer = ""
                                        }
                                    }
                                },
                            ),
                            decorationBox = { innerTextField ->
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 48.dp),
                                    contentAlignment = Alignment.CenterStart,
                                ) {
                                    if (freeAnswer.isEmpty()) {
                                        Text(
                                            text = "Another answer",
                                            fontSize = 16.sp,
                                            color = OrtziColors.Ink3,
                                        )
                                    }
                                    innerTextField()
                                }
                            },
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 48.dp)
                                .onFocusChanged { inputFocused = it.isFocused }
                                .testTag("question_input"),
                        )
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .size(48.dp)
                                .clip(CircleShape)
                                .clickable(
                                    role = Role.Button,
                                    onClick = {
                                        if (freeAnswer.isNotBlank()) {
                                            val text = freeAnswer
                                            if (onQuestionAnswer(text)) {
                                                freeAnswer = ""
                                            }
                                        }
                                    },
                                )
                                .semantics { contentDescription = "Send the answer" },
                        ) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier
                                    .size(36.dp)
                                    .clip(CircleShape)
                                    .background(OrtziColors.Ink),
                            ) {
                                OrtziIcon(
                                    resId = R.drawable.ic_arrow_up,
                                    contentDescription = null,
                                    size = 15.dp,
                                    tint = OrtziColors.Bg,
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
internal fun TasksTray(
    conversationId: String,
    tasks: List<Task>,
    dockedToComposer: Boolean,
    isStopping: (String) -> Boolean,
    stopError: (String) -> String?,
    onStopTask: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by remember(conversationId) { mutableStateOf(false) }
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(tasks.isNotEmpty()) {
        while (true) {
            delay(1_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    val chevronRotation by animateFloatAsState(
        targetValue = if (expanded) 180f else 0f,
        animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
        label = "tasks_chevron_$conversationId",
    )
    val shape = if (dockedToComposer) {
        RoundedCornerShape(topStart = 12.dp, topEnd = 12.dp)
    } else {
        RoundedCornerShape(12.dp)
    }

    Surface(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp)
            .then(if (expanded) Modifier.leaveRoomAbove() else Modifier)
            .testTag("tasks_tray"),
        shape = shape,
        color = OrtziColors.Sunk,
        border = BorderStroke(1.dp, OrtziColors.Line),
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            if (expanded) {
                Column(
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .fillMaxWidth()
                        .heightIn(max = 360.dp)
                        .verticalScroll(rememberScrollState())
                        .padding(vertical = 4.dp)
                        .testTag("tasks_list"),
                ) {
                    tasks.forEachIndexed { index, task ->
                        // By task, so that a row stays open when one above it ends.
                        key(task.id) {
                            var open by remember { mutableStateOf(false) }
                            val inView = remember { BringIntoViewRequester() }
                            // Opened text comes into view. A row taller than the list starts at its line.
                            // With animations off on the device, the scroll does not glide.
                            LaunchedEffect(open) {
                                if (!open) return@LaunchedEffect
                                withFrameNanos {} // The text has its size after this frame.
                                inView.bringIntoView()
                            }
                            val full = when (task.kind) {
                                TaskKind.PROCESS -> "command"
                                TaskKind.SUBAGENT -> "goal"
                            }
                            val openRotation by animateFloatAsState(
                                targetValue = if (open) 90f else 0f,
                                animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
                                label = "task_chevron_${task.id}",
                            )
                            if (index > 0) {
                                HorizontalDivider(
                                    thickness = 1.dp,
                                    color = OrtziColors.Line2,
                                    modifier = Modifier.padding(horizontal = 14.dp),
                                )
                            }
                            val stopping = isStopping(task.id)
                            val error = stopError(task.id)
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .bringIntoViewRequester(inView)
                                    .testTag("task_row_${task.id}"),
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 48.dp)
                                        .clickable(
                                            role = Role.Button,
                                            onClickLabel = "${if (open) "Hide" else "Show"} full $full",
                                        ) { open = !open }
                                        .semantics {
                                            stateDescription = if (open) "Expanded" else "Collapsed"
                                        }
                                        .testTag("task_toggle_${task.id}")
                                        .padding(
                                            start = 14.dp,
                                            end = if (task.canStop && !stopping) 4.dp else 14.dp,
                                            top = 4.dp,
                                            bottom = if (error != null) 2.dp else 4.dp,
                                        ),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(9.dp),
                                ) {
                                    val iconRes = when (task.kind) {
                                        TaskKind.PROCESS -> R.drawable.ic_terminal
                                        TaskKind.SUBAGENT -> R.drawable.ic_bot
                                    }
                                    val kindLabel = when (task.kind) {
                                        TaskKind.PROCESS -> "Process"
                                        TaskKind.SUBAGENT -> "Subagent"
                                    }
                                    OrtziIcon(
                                        resId = iconRes,
                                        contentDescription = kindLabel,
                                        size = 15.dp,
                                        tint = OrtziColors.Ink3,
                                    )
                                    Row(
                                        modifier = Modifier.weight(1f),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        Text(
                                            text = task.title,
                                            fontSize = 13.5.sp,
                                            lineHeight = 18.sp,
                                            color = OrtziColors.Ink,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f, fill = false),
                                        )
                                        OrtziIcon(
                                            resId = R.drawable.ic_chevron_right,
                                            contentDescription = null,
                                            size = 14.dp,
                                            tint = OrtziColors.Ink3,
                                            modifier = Modifier.rotate(openRotation),
                                        )
                                    }
                                    Text(
                                        text = Formatting.formatElapsed(task.startedMs, nowMs),
                                        fontSize = 12.5.sp,
                                        lineHeight = 18.sp,
                                        color = OrtziColors.Ink3,
                                        maxLines = 1,
                                        modifier = Modifier.testTag("task_elapsed_${task.id}"),
                                    )
                                    if (task.canStop) {
                                        if (stopping) {
                                            Text(
                                                text = "Stopping…",
                                                fontSize = 13.sp,
                                                lineHeight = 18.sp,
                                                color = OrtziColors.Ink3,
                                                maxLines = 1,
                                                modifier = Modifier
                                                    .padding(start = 2.dp)
                                                    // Its own node, as the control it takes the place of.
                                                    .semantics(mergeDescendants = true) {}
                                                    .testTag("task_stopping_${task.id}"),
                                            )
                                        } else {
                                            Box(
                                                contentAlignment = Alignment.Center,
                                                modifier = Modifier
                                                    .height(48.dp)
                                                    .clip(RoundedCornerShape(10.dp))
                                                    .clickable(role = Role.Button) {
                                                        onStopTask(task.id)
                                                    }
                                                    .padding(horizontal = 10.dp)
                                                    .semantics {
                                                        contentDescription = "Stop ${task.title}"
                                                    }
                                                    .testTag("task_stop_${task.id}"),
                                            ) {
                                                Text(
                                                    text = "Stop",
                                                    fontSize = 13.5.sp,
                                                    lineHeight = 18.sp,
                                                    fontWeight = OrtziWeights.MediumStrong,
                                                    color = OrtziColors.Ink2,
                                                    maxLines = 1,
                                                )
                                            }
                                        }
                                    }
                                }
                                if (error != null) {
                                    Text(
                                        text = error,
                                        fontSize = 12.5.sp,
                                        lineHeight = 17.sp,
                                        color = OrtziColors.Ink3,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(start = 38.dp, end = 14.dp, bottom = 8.dp)
                                            .testTag("task_error_${task.id}"),
                                    )
                                }
                                if (open) {
                                    TaskDetail(task)
                                }
                            }
                        }
                    }
                }
                HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clickable(role = Role.Button, onClick = { expanded = !expanded })
                    .padding(horizontal = 14.dp)
                    .semantics {
                        stateDescription = if (expanded) "Expanded" else "Collapsed"
                    }
                    .testTag("tasks_toggle"),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(9.dp),
            ) {
                WorkingSpinner(size = 11.dp)
                Text(
                    text = Formatting.formatRunningTasksLabel(tasks.size),
                    fontSize = 13.5.sp,
                    lineHeight = 18.sp,
                    fontWeight = OrtziWeights.Medium,
                    color = OrtziColors.Ink2,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                OrtziIcon(
                    resId = R.drawable.ic_chevron_down,
                    contentDescription = null,
                    size = 15.dp,
                    tint = OrtziColors.Ink3,
                    modifier = Modifier.rotate(chevronRotation),
                )
            }
        }
    }
}

/**
 * At most 60 % of the room that is left between the header and what is under the tray, so that the
 * end of the transcript stays in sight. Never less than the line and one row.
 */
private fun Modifier.leaveRoomAbove(): Modifier = layout { measurable, constraints ->
    val max = if (constraints.hasBoundedHeight) {
        maxOf((constraints.maxHeight * 0.6f).roundToInt(), 104.dp.roundToPx())
            .coerceIn(constraints.minHeight, constraints.maxHeight)
    } else {
        constraints.maxHeight
    }
    val placeable = measurable.measure(constraints.copy(maxHeight = max))
    layout(placeable.width, placeable.height) { placeable.place(0, 0) }
}

/** The whole command of a process, or the whole goal of a sub-agent. */
@Composable
private fun TaskDetail(task: Task) {
    Column(modifier = Modifier.padding(start = 38.dp, end = 14.dp, bottom = 8.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(10.dp))
                .background(OrtziColors.Bg)
                .border(1.dp, OrtziColors.Line2, RoundedCornerShape(10.dp))
                .heightIn(max = 240.dp)
                .testTag("task_detail_${task.id}")
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
        ) {
            SelectionContainer {
                Text(
                    text = task.detail,
                    fontSize = if (task.kind == TaskKind.PROCESS) 12.5.sp else 13.5.sp,
                    lineHeight = 19.sp,
                    fontFamily = if (task.kind == TaskKind.PROCESS) FontFamily.Monospace else null,
                    color = OrtziColors.Ink,
                )
            }
        }
        if (task.detailCut) {
            Text(
                text = "The gateway sent only the start",
                fontSize = 12.5.sp,
                lineHeight = 17.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier
                    .padding(top = 4.dp)
                    .testTag("task_cut_${task.id}"),
            )
        }
    }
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
            .padding(horizontal = 14.dp)
            .testTag("queue_tray"),
        shape = RoundedCornerShape(topStart = 12.dp, topEnd = 12.dp),
        color = OrtziColors.Sunk,
        border = BorderStroke(1.dp, OrtziColors.Line),
    ) {
        Column(modifier = Modifier.padding(start = 14.dp)) {
            queue.messages.forEachIndexed { index, msg ->
                if (index > 0) {
                    HorizontalDivider(
                        thickness = 1.dp,
                        color = OrtziColors.Line2,
                        modifier = Modifier.padding(end = 14.dp),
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
                            fontSize = 14.5f,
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

private val transcriptImageCacheLock = Any()
private val transcriptImageCache = object : LinkedHashMap<String, ImageBitmap?>(32, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, ImageBitmap?>?): Boolean =
        size > 32
}

private fun decodeTranscriptImageBitmap(dataUrl: String): ImageBitmap? {
    synchronized(transcriptImageCacheLock) {
        if (transcriptImageCache.containsKey(dataUrl)) {
            return transcriptImageCache[dataUrl]
        }
    }
    val decoded = decodeAnyImageDataUrl(dataUrl)
    synchronized(transcriptImageCacheLock) {
        transcriptImageCache[dataUrl] = decoded
    }
    return decoded
}

private fun decodeAnyImageDataUrl(dataUrl: String): ImageBitmap? {
    if (!dataUrl.startsWith("data:", ignoreCase = true)) return null
    val comma = dataUrl.indexOf(',')
    if (comma <= 5 || comma == dataUrl.lastIndex) return null
    val header = dataUrl.substring(5, comma).lowercase(Locale.US)
    val parts = header.split(';')
    val mime = parts.firstOrNull()?.trim().orEmpty()
    if (!mime.startsWith("image/")) return null
    if (parts.none { it.trim() == "base64" }) return null
    val payload = dataUrl.substring(comma + 1)
    val bytes = try {
        Base64.getMimeDecoder().decode(payload)
    } catch (_: IllegalArgumentException) {
        return null
    }
    if (bytes.isEmpty()) return null
    return try {
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
    } catch (_: Throwable) {
        null
    }
}

private fun fitTranscriptImageSize(
    pixelWidth: Int,
    pixelHeight: Int,
    maxWidth: Dp,
    maxHeight: Dp = 320.dp,
    minWidth: Dp = 120.dp,
): Pair<Dp, Dp> {
    val wPx = pixelWidth.coerceAtLeast(1).toFloat()
    val hPx = pixelHeight.coerceAtLeast(1).toFloat()
    val aspect = wPx / hPx
    var width = wPx.dp.coerceAtLeast(minWidth).coerceAtMost(maxWidth)
    var height = width / aspect
    if (height > maxHeight) {
        height = maxHeight
        width = (height * aspect).coerceAtMost(maxWidth)
    }
    return width to height
}

@Composable
private fun TranscriptUserFiles(
    itemId: String,
    files: List<FileRef>,
    maxWidth: Dp,
) {
    val imageMaxWidth = if (maxWidth < 240.dp) maxWidth else 240.dp
    Column(
        horizontalAlignment = Alignment.End,
        verticalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier.testTag("transcript_files_$itemId"),
    ) {
        files.forEachIndexed { index, file ->
            val imageUrl = file.image
            val bitmap = if (file.kind == FileKind.IMAGE && !imageUrl.isNullOrBlank()) {
                remember(imageUrl) { decodeTranscriptImageBitmap(imageUrl) }
            } else {
                null
            }
            if (bitmap != null) {
                val (drawW, drawH) = remember(bitmap.width, bitmap.height, imageMaxWidth) {
                    fitTranscriptImageSize(
                        pixelWidth = bitmap.width,
                        pixelHeight = bitmap.height,
                        maxWidth = imageMaxWidth,
                    )
                }
                val shape = RoundedCornerShape(20.dp)
                Image(
                    bitmap = bitmap,
                    contentDescription = file.name,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier
                        .size(width = drawW, height = drawH)
                        .clip(shape)
                        .background(OrtziColors.Sunk)
                        .border(1.dp, OrtziColors.Line, shape)
                        .testTag("transcript_file_image_${itemId}_$index"),
                )
            } else {
                TranscriptFileChip(
                    name = file.name,
                    sizeBytes = file.sizeBytes?.toLong(),
                    isImage = file.kind == FileKind.IMAGE,
                    maxWidth = maxWidth,
                    modifier = Modifier.testTag("transcript_file_chip_${itemId}_$index"),
                )
            }
        }
    }
}

@Composable
private fun TranscriptFileChip(
    name: String,
    sizeBytes: Long?,
    isImage: Boolean,
    maxWidth: Dp,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
            .widthIn(max = maxWidth)
            .clip(shape)
            .background(OrtziColors.Sunk)
            .border(1.dp, OrtziColors.Line, shape)
            .padding(horizontal = 12.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        OrtziIcon(
            resId = if (isImage) R.drawable.ic_image else R.drawable.ic_file_text,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink2,
        )
        Column(modifier = Modifier.weight(1f, fill = false)) {
            Text(
                text = name,
                fontSize = 14.sp,
                lineHeight = 19.sp,
                fontWeight = OrtziWeights.Medium,
                color = OrtziColors.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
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
    }
}

@Composable
internal fun rememberVoiceMicStarter(
    state: OrtziState,
    onReady: () -> Unit,
): () -> Unit {
    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            onReady()
        } else {
            state.onVoicePermissionDenied()
        }
    }
    return {
        if (state.hasRecordAudioPermission()) {
            onReady()
        } else {
            permissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
        }
    }
}

@Composable
internal fun rememberFilePickerLauncher(
    state: OrtziState,
    onPicked: (List<String>) -> Unit,
): () -> Unit {
    val launcher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments(),
    ) { uris ->
        if (uris.isNotEmpty()) {
            onPicked(uris.map { it.toString() })
        }
    }
    return {
        val override = state.filePickerOverrideForTest
        if (override != null) {
            val picked = override()
            if (picked.isNotEmpty()) {
                onPicked(picked)
            }
        } else {
            launcher.launch(arrayOf("*/*"))
        }
    }
}

@Composable
internal fun PendingSendRow(
    item: PendingSend,
    onRetry: () -> Unit,
    onDiscard: () -> Unit,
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
                    val bubbleMaxWidth = maxWidth * 0.86f
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .weight(1f, fill = false)
                                .widthIn(max = bubbleMaxWidth)
                                .clip(RoundedCornerShape(20.dp))
                                .background(OrtziColors.Sunk)
                                .padding(horizontal = 14.dp, vertical = 10.dp)
                                .then(if (isInFlight) Modifier.alpha(0.55f) else Modifier)
                                .testTag("pending_voice_bubble_${item.id}"),
                        ) {
                            VoiceBubbleContent(
                                itemId = item.id,
                                seconds = payload.seconds,
                                transcript = if (isInFlight) "Transcribing…" else "",
                                transcriptColor = if (isInFlight) OrtziColors.Ink2 else OrtziColors.Ink,
                                transcriptFontFamily = AlloFontFamily,
                            )
                        }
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
                    val bubbleMaxWidth = maxWidth * 0.86f
                    val imageMaxWidth = if (bubbleMaxWidth < 240.dp) bubbleMaxWidth else 240.dp
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .then(if (isInFlight) Modifier.alpha(0.55f) else Modifier)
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
                                val shape = RoundedCornerShape(20.dp)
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
                            Box(
                                modifier = Modifier
                                    .widthIn(max = bubbleMaxWidth)
                                    .clip(RoundedCornerShape(20.dp))
                                    .background(OrtziColors.Sunk)
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                            ) {
                                Text(
                                    text = payload.text,
                                    fontFamily = AlloChatFontFamily,
                                    fontSize = 16.sp,
                                    lineHeight = 24.sp,
                                    color = OrtziColors.Ink,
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
                    Text(
                        text = failed.reason,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        textAlign = TextAlign.End,
                        modifier = Modifier
                            .padding(top = 6.dp, end = 6.dp)
                            .testTag("pending_files_error_${item.id}"),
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
                            modifier = Modifier.testTag("pending_files_retry_${item.id}"),
                        )
                        QuietButton(
                            label = "Discard",
                            onClick = onDiscard,
                            horizontalPadding = 12.dp,
                            modifier = Modifier.testTag("pending_files_discard_${item.id}"),
                        )
                    }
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
    transcriptColor: Color = OrtziColors.Ink,
    transcriptFontFamily: FontFamily = AlloChatFontFamily,
) {
    val durationLabel = VoiceRecordingMath.formatDuration(seconds)
    val bars = remember { VoiceRecordingMath.bubbleBarHeightsDp(22) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier.semantics { contentDescription = "Voice note, $durationLabel" },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            OrtziIcon(
                resId = R.drawable.ic_mic,
                contentDescription = null,
                size = 14.dp,
                tint = OrtziColors.Ink2,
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
                        color = OrtziColors.Ink2,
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
                color = OrtziColors.Ink2,
                maxLines = 1,
                modifier = Modifier.testTag("voice_duration_$itemId"),
            )
        }
        if (transcript.isNotBlank()) {
            Text(
                text = formatInlineMarkdown(transcript, OrtziColors.BubbleInlineCodeBg, markdownLinks = false),
                fontFamily = transcriptFontFamily,
                fontSize = 16.sp,
                lineHeight = 24.sp,
                color = transcriptColor,
            )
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
    onOpenModelSheet: () -> Unit = {},
    onOpenEffortSheet: () -> Unit = {},
    request: Request? = null,
    submitting: Boolean = false,
    focusRequester: FocusRequester? = null,
    voiceRecording: VoiceRecordingUiState? = null,
    onMicClick: () -> Unit = {},
    onVoiceDiscard: () -> Unit = {},
    onVoiceSend: () -> Unit = {},
    attachments: List<PickedAttachment> = emptyList(),
    attachmentError: String? = null,
    onAttachClick: () -> Unit = {},
    onRemoveAttachment: (String) -> Unit = {},
    modelOption: ModelOption? = null,
    modelRefusal: String? = null,
    onUseModel: () -> Unit = {},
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
    )

    Surface(
        modifier = modifier
            .fillMaxWidth()
            .testTag("composer_box"),
        shape = RoundedCornerShape(20.dp),
        color = OrtziColors.Bg,
        border = BorderStroke(1.dp, if (focused) OrtziColors.Ink4 else OrtziColors.Line),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 2.dp),
        ) {
            if (hasAttachments) {
                ComposerAttachmentStrip(
                    attachments = attachments,
                    onRemove = onRemoveAttachment,
                )
            }

            if (attachmentError != null) {
                Text(
                    text = attachmentError,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Bad,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 16.dp, top = 8.dp)
                        .testTag("composer_attachment_error"),
                )
            }

            composer.confirm?.let { ConfirmLine(it.text, onUseModel) }

            ComposerPolicy.greyLine(modelRefusal, composer)?.let { line ->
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

            BasicTextField(
                value = draft,
                onValueChange = onDraftChange,
                textStyle = OrtziBaseTextStyle.copy(
                    fontSize = 16.sp,
                    lineHeight = 24.sp,
                    color = OrtziColors.Ink,
                ),
                cursorBrush = SolidColor(OrtziColors.Ink),
                decorationBox = { innerTextField ->
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp, max = 168.dp)
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        if (draft.isEmpty()) {
                            Text(
                                text = ui.placeholder,
                                fontSize = 16.sp,
                                lineHeight = 24.sp,
                                color = OrtziColors.Ink3,
                            )
                        }
                        innerTextField()
                    }
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp, max = 168.dp)
                    .then(if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier)
                    .onFocusChanged { focused = it.isFocused }
                    .testTag("composer_input"),
            )

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 2.dp, end = 4.dp, bottom = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrtziIconButton(
                    resId = R.drawable.ic_paperclip,
                    contentDescription = "Attach a file",
                    onClick = { if (!isEditingQueued) onAttachClick() },
                    iconSize = 18.dp,
                    tint = if (isEditingQueued) OrtziColors.Ink4 else OrtziColors.Ink,
                    modifier = Modifier.testTag("composer_attach"),
                )

                BoxWithConstraints(
                    modifier = Modifier.weight(1f),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    // A long model name gives way to the effort chip, but never loses its own target.
                    val effortRoom = max(48.dp, maxWidth - 48.dp)
                    Row {
                        ComposerChip(
                            label = composer.modelName.ifBlank { "Model" },
                            name = "Model",
                            testTag = "model_chip",
                            onClick = onOpenModelSheet,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        ModelSelector.effortChipLabel(composer.effort, modelOption)?.let { effort ->
                            ComposerChip(
                                label = effort,
                                name = "Effort",
                                testTag = "effort_chip",
                                onClick = onOpenEffortSheet,
                                modifier = Modifier.widthIn(max = effortRoom),
                            )
                        }
                    }
                }

                if (isEditingQueued) {
                    QuietButton(
                        label = "Cancel",
                        onClick = onCancelEdit,
                        horizontalPadding = 12.dp,
                    )
                } else if (ui.showQueueButton) {
                    QuietButton(
                        label = "Queue",
                        onClick = onQueue,
                        horizontalPadding = 12.dp,
                        modifier = Modifier.testTag("queue_button"),
                    )
                } else if (ui.showMicButton) {
                    OrtziIconButton(
                        resId = R.drawable.ic_mic,
                        contentDescription = "Record a voice note",
                        onClick = onMicClick,
                        iconSize = 18.dp,
                        tint = OrtziColors.Ink,
                        modifier = Modifier.testTag("composer_mic"),
                    )
                }

                if (ui.showActionButton) {
                    ComposerActionButton(
                        mode = ui.mode,
                        enabled = ui.actionEnabled,
                        submitting = submitting,
                        onClick = onSubmit,
                    )
                }
            }
        }
    }
}

/** One of the composer's two quiet chips. [name] is what TalkBack says before the label. */
@Composable
private fun ComposerChip(
    label: String,
    name: String,
    testTag: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .height(48.dp)
            .widthIn(min = 48.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 6.dp)
            .semantics { contentDescription = "$name: $label" }
            .testTag(testTag),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Text(
            text = label,
            fontSize = 14.sp,
            fontWeight = OrtziWeights.Medium,
            color = OrtziColors.Ink2,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        OrtziIcon(
            resId = R.drawable.ic_chevron_down,
            contentDescription = null,
            size = 14.dp,
            tint = OrtziColors.Ink3,
        )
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
                    val thumbShape = RoundedCornerShape(10.dp)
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
                val chipShape = RoundedCornerShape(10.dp)
                Row(
                    modifier = Modifier
                        .height(56.dp)
                        .widthIn(min = 128.dp, max = 224.dp)
                        .clip(chipShape)
                        .background(OrtziColors.Sunk)
                        .border(1.dp, OrtziColors.Line, chipShape)
                        .padding(start = 10.dp)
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

    Surface(
        modifier = modifier
            .fillMaxWidth()
            .semantics { contentDescription = "Recording a voice note" }
            .testTag("voice_recording_bar"),
        shape = RoundedCornerShape(20.dp),
        color = OrtziColors.Bg,
        border = BorderStroke(1.dp, OrtziColors.Line),
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 2.dp, top = 4.dp, end = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrtziIconButton(
                    resId = R.drawable.ic_trash_2,
                    contentDescription = "Discard the voice note",
                    onClick = onDiscard,
                    iconSize = 18.dp,
                    tint = OrtziColors.Ink,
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

                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .clickable(role = Role.Button, onClick = onSend)
                        .semantics { contentDescription = "Send the voice note" }
                        .testTag("voice_send"),
                ) {
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(OrtziColors.Ink),
                    ) {
                        OrtziIcon(
                            resId = R.drawable.ic_arrow_up,
                            contentDescription = null,
                            size = 16.dp,
                            tint = OrtziColors.Bg,
                        )
                    }
                }
            }

            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 10.dp)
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
    val sizeModifier = when (mode) {
        ComposerActionMode.SEND, ComposerActionMode.STOP -> Modifier.size(48.dp)
        ComposerActionMode.STEER, ComposerActionMode.SAVE -> Modifier
            .height(48.dp)
            .widthIn(min = 48.dp)
    }
    Box(
        contentAlignment = Alignment.Center,
        modifier = sizeModifier
            .clip(RoundedCornerShape(24.dp))
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label }
            .testTag("composer_action"),
    ) {
        when (mode) {
            ComposerActionMode.STEER, ComposerActionMode.SAVE -> {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .height(40.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(OrtziColors.Ink)
                        .padding(horizontal = 16.dp),
                ) {
                    Text(
                        text = if (mode == ComposerActionMode.STEER) "Steer" else "Save",
                        fontSize = 15.sp,
                        fontWeight = OrtziWeights.MediumStrong,
                        color = OrtziColors.Bg,
                    )
                }
            }

            ComposerActionMode.STOP -> {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(OrtziColors.Ink),
                ) {
                    OrtziIcon(
                        resId = R.drawable.ic_square,
                        contentDescription = null,
                        size = 11.dp,
                        tint = OrtziColors.Bg,
                    )
                }
            }

            ComposerActionMode.SEND -> {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(if (enabled || submitting) OrtziColors.Ink else OrtziColors.Sunk2),
                ) {
                    if (submitting) {
                        WorkingSpinner(
                            modifier = Modifier.testTag("composer_sending_spinner"),
                            size = 14.dp,
                            trackColor = OrtziColors.Bg.copy(alpha = 0.28f),
                            indicatorColor = OrtziColors.Bg,
                        )
                    } else {
                        OrtziIcon(
                            resId = R.drawable.ic_arrow_up,
                            contentDescription = null,
                            size = 16.dp,
                            tint = if (enabled) OrtziColors.Bg else OrtziColors.Ink4,
                        )
                    }
                }
            }
        }
    }
}

@Composable
internal fun QuietButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    horizontalPadding: androidx.compose.ui.unit.Dp = 16.dp,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .height(48.dp)
            .widthIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = horizontalPadding),
    ) {
        Text(
            text = label,
            fontSize = 15.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink2,
            maxLines = 1,
        )
    }
}

@Composable
private fun SecondaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    fontSize: Float = 15f,
    horizontalPadding: androidx.compose.ui.unit.Dp = 16.dp,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .height(48.dp)
            .widthIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(OrtziColors.Bg)
            .border(1.dp, OrtziColors.Line, RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = horizontalPadding),
    ) {
        Text(
            text = label,
            fontSize = fontSize.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun FlexWrapButtons(
    horizontalGap: Dp,
    verticalGap: Dp,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Layout(content = content, modifier = modifier) { measurables, constraints ->
        val hGap = horizontalGap.roundToPx()
        val vGap = verticalGap.roundToPx()
        val maxWidth = constraints.maxWidth
        val naturalConstraints = constraints.copy(minWidth = 0, minHeight = 0)
        val naturalWidths = measurables.map { it.maxIntrinsicWidth(constraints.maxHeight).coerceAtMost(maxWidth) }

        val rows = mutableListOf<MutableList<Int>>()
        var currentRow = mutableListOf<Int>()
        var currentWidth = 0
        for (i in measurables.indices) {
            val w = naturalWidths[i]
            val needed = if (currentRow.isEmpty()) w else currentWidth + hGap + w
            if (currentRow.isNotEmpty() && needed > maxWidth) {
                rows.add(currentRow)
                currentRow = mutableListOf(i)
                currentWidth = w
            } else {
                currentRow.add(i)
                currentWidth = needed
            }
        }
        if (currentRow.isNotEmpty()) {
            rows.add(currentRow)
        }

        val placedRows = rows.map { rowIndices ->
            val totalGap = hGap * (rowIndices.size - 1)
            val baseSum = rowIndices.sumOf { naturalWidths[it] }
            val extra = (maxWidth - totalGap - baseSum).coerceAtLeast(0)
            val perItem = extra / rowIndices.size
            val remainder = extra % rowIndices.size
            rowIndices.mapIndexed { idx, i ->
                val targetWidth = (naturalWidths[i] + perItem + if (idx < remainder) 1 else 0)
                    .coerceAtMost(maxWidth)
                measurables[i].measure(
                    Constraints(
                        minWidth = targetWidth,
                        maxWidth = targetWidth,
                        minHeight = naturalConstraints.minHeight,
                        maxHeight = naturalConstraints.maxHeight,
                    ),
                )
            }
        }

        val rowHeights = placedRows.map { row -> row.maxOfOrNull(Placeable::height) ?: 0 }
        val totalHeight = rowHeights.sum() + vGap * (placedRows.size - 1).coerceAtLeast(0)

        layout(maxWidth, totalHeight) {
            var y = 0
            placedRows.forEachIndexed { rowIdx, row ->
                var x = 0
                row.forEach { placeable ->
                    placeable.placeRelative(x, y)
                    x += placeable.width + hGap
                }
                y += rowHeights[rowIdx] + vGap
            }
        }
    }
}

@Composable
private fun PrimaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .height(48.dp)
            .widthIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(OrtziColors.Ink)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
    ) {
        Text(
            text = label,
            fontSize = 15.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Bg,
            maxLines = 1,
        )
    }
}
