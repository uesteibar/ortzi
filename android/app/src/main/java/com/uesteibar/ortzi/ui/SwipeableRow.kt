package com.uesteibar.ortzi.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.SwipeMath
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.launch

@Composable
internal fun SwipeableHomeRow(
    rowKey: String,
    canArchive: Boolean,
    unread: Boolean,
    excludeRight: Dp = 0.dp,
    onArchiveCommit: (onResult: (Boolean) -> Unit) -> Unit,
    onArchiveRefused: () -> Unit,
    onToggleUnread: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()

    val offsetX = remember(rowKey) { Animatable(0f) }
    var activeSwipe by remember(rowKey) { mutableStateOf(false) }
    var armed by remember(rowKey) { mutableStateOf(false) }
    var swipingLeft by remember(rowKey) { mutableStateOf(true) }

    val latestCanArchive by rememberUpdatedState(canArchive)
    val latestOnArchiveCommit by rememberUpdatedState(onArchiveCommit)
    val latestOnArchiveRefused by rememberUpdatedState(onArchiveRefused)
    val latestOnToggleUnread by rememberUpdatedState(onToggleUnread)

    val edgePx = with(density) { SwipeMath.EDGE_GUARD_DP.dp.toPx() }
    val slopPx = with(density) { SwipeMath.DRAG_SLOP_DP.dp.toPx() }
    val maxRefusedPx = with(density) { SwipeMath.REFUSED_MAX_OFFSET_DP.dp.toPx() }
    val dampingPx = with(density) { SwipeMath.REFUSED_DAMPING_DP.dp.toPx() }
    val flickMinDistPx = with(density) { SwipeMath.FLICK_MIN_DISTANCE_DP.dp.toPx() }
    val flickMinVelPxPerMs = with(density) { SwipeMath.FLICK_MIN_VELOCITY_DP_PER_MS.dp.toPx() }
    val refusedMinDragPx = with(density) { SwipeMath.REFUSED_REASON_MIN_DRAG_DP.dp.toPx() }
    val excludeRightPx = with(density) { excludeRight.toPx() }
    val armBackPx = with(density) { SwipeMath.ARM_BACK_DP.dp.toPx() }
    val view = LocalView.current

    val bgColor by animateColorAsState(
        targetValue = if (armed) OrtziColors.Ink else OrtziColors.Sunk2,
        animationSpec = tween(durationMillis = 140, easing = FastOutSlowInEasing),
        label = "swipe_bg_$rowKey",
    )
    val fgColor by animateColorAsState(
        targetValue = if (armed) OrtziColors.Bg else OrtziColors.Ink2,
        animationSpec = tween(durationMillis = 140, easing = FastOutSlowInEasing),
        label = "swipe_fg_$rowKey",
    )

    Box(
        modifier = modifier
            .fillMaxWidth()
            .clipToBounds()
            .pointerInput(rowKey) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val rowWidth = size.width.toFloat()
                    if (rowWidth <= 0f) return@awaitEachGesture
                    if (SwipeMath.isInEdgeGuard(down.position.x, rowWidth, edgePx)) {
                        return@awaitEachGesture
                    }
                    if (excludeRightPx > 0f && down.position.x > rowWidth - excludeRightPx) {
                        return@awaitEachGesture
                    }

                    val downPos = down.position
                    val pointerId = down.id
                    var dragging = false
                    var dragStartMs = 0L
                    var lastUptimeMs = down.uptimeMillis
                    var lastDx = 0f
                    var cancelled = false
                    var pastArchivePoint = false

                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        val change = event.changes.firstOrNull { it.id == pointerId } ?: break
                        lastUptimeMs = change.uptimeMillis

                        if (!change.pressed) {
                            if (dragging) {
                                change.consume()
                            }
                            break
                        }

                        val dx = change.position.x - downPos.x
                        val dy = change.position.y - downPos.y

                        if (!dragging) {
                            if (SwipeMath.shouldYieldToVerticalScroll(dx, dy, slopPx)) {
                                cancelled = true
                                break
                            }
                            if (SwipeMath.shouldStartHorizontalSwipe(dx, dy, slopPx)) {
                                dragging = true
                                dragStartMs = change.uptimeMillis
                                activeSwipe = true
                                change.consume()
                            }
                        }

                        if (dragging) {
                            change.consume()
                            lastDx = dx
                            val canLeft = latestCanArchive
                            val tx = SwipeMath.computeOffsetX(
                                dx = dx,
                                rowWidth = rowWidth,
                                canSwipeLeft = canLeft,
                                maxRefusedPx = maxRefusedPx,
                                dampingPx = dampingPx,
                            )
                            swipingLeft = dx < 0f
                            armed = SwipeMath.isArmed(dx, rowWidth, canLeft)
                            val past = canLeft &&
                                SwipeMath.isPastArchivePoint(pastArchivePoint, dx, rowWidth, armBackPx)
                            if (past && !pastArchivePoint) view.tick()
                            pastArchivePoint = past
                            scope.launch { offsetX.snapTo(tx) }
                        }
                    }

                    if (!dragging) return@awaitEachGesture

                    val durationMs = (lastUptimeMs - dragStartMs).coerceAtLeast(1L)
                    val flick = SwipeMath.isFlick(
                        dx = lastDx,
                        durationMs = durationMs,
                        minDistancePx = flickMinDistPx,
                        minVelocityPxPerMs = flickMinVelPxPerMs,
                    )
                    val canLeft = latestCanArchive
                    val isCurrentlyArmed = SwipeMath.isArmed(lastDx, rowWidth, canLeft)

                    if (!cancelled && lastDx > 0f && (isCurrentlyArmed || flick)) {
                        latestOnToggleUnread()
                        scope.launch {
                            offsetX.animateTo(
                                targetValue = 0f,
                                animationSpec = tween(200, easing = FastOutSlowInEasing),
                            )
                            armed = false
                            activeSwipe = false
                        }
                    } else if (!cancelled && lastDx < 0f && canLeft && (isCurrentlyArmed || flick)) {
                        scope.launch {
                            offsetX.animateTo(
                                targetValue = -rowWidth,
                                animationSpec = tween(180, easing = FastOutSlowInEasing),
                            )
                            latestOnArchiveCommit { committed ->
                                scope.launch {
                                    if (!committed) {
                                        offsetX.animateTo(
                                            targetValue = 0f,
                                            animationSpec = tween(200, easing = FastOutSlowInEasing),
                                        )
                                    }
                                    armed = false
                                    activeSwipe = false
                                }
                            }
                        }
                    } else if (!cancelled && lastDx < 0f && !canLeft && -lastDx > refusedMinDragPx) {
                        scope.launch {
                            offsetX.animateTo(
                                targetValue = 0f,
                                animationSpec = tween(200, easing = FastOutSlowInEasing),
                            )
                            armed = false
                            activeSwipe = false
                            latestOnArchiveRefused()
                        }
                    } else {
                        scope.launch {
                            offsetX.animateTo(
                                targetValue = 0f,
                                animationSpec = tween(200, easing = FastOutSlowInEasing),
                            )
                            armed = false
                            activeSwipe = false
                        }
                    }
                }
            },
    ) {
        if (activeSwipe || offsetX.value != 0f) {
            val isLeft = swipingLeft
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .background(if (isLeft && !canArchive) OrtziColors.Sunk2 else bgColor),
                contentAlignment = if (isLeft) Alignment.CenterEnd else Alignment.CenterStart,
            ) {
                if (isLeft) {
                    if (canArchive) {
                        Row(
                            modifier = Modifier.padding(end = 20.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OrtziIcon(
                                resId = R.drawable.ic_archive,
                                contentDescription = null,
                                size = 18.dp,
                                tint = fgColor,
                            )
                            Text(
                                text = "Archive",
                                fontSize = 14.sp,
                                fontWeight = OrtziWeights.MediumStrong,
                                color = fgColor,
                                maxLines = 1,
                            )
                        }
                    } else {
                        Box(modifier = Modifier.padding(end = 19.dp)) {
                            OrtziIcon(
                                resId = R.drawable.ic_ban,
                                contentDescription = null,
                                size = 18.dp,
                                tint = OrtziColors.Ink3,
                            )
                        }
                    }
                } else {
                    Row(
                        modifier = Modifier.padding(start = 20.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OrtziIcon(
                            resId = if (unread) R.drawable.ic_eye else R.drawable.ic_circle_dot,
                            contentDescription = null,
                            size = 18.dp,
                            tint = fgColor,
                        )
                        Text(
                            text = if (unread) "Mark read" else "Mark unread",
                            fontSize = 14.sp,
                            fontWeight = OrtziWeights.MediumStrong,
                            color = fgColor,
                            maxLines = 1,
                        )
                    }
                }
            }
        }

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .graphicsLayer { translationX = offsetX.value }
                .background(OrtziColors.Bg),
        ) {
            content()
        }
    }
}
