package com.uesteibar.ortzi.ui

import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.round
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.toSize
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.ChatFiles
import com.uesteibar.ortzi.FileAct
import com.uesteibar.ortzi.FileOf
import com.uesteibar.ortzi.FileWork
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.ImageRef
import kotlin.math.abs
import kotlin.math.roundToInt

/** The pictures of one message, over the whole window. [at] is the one that he pressed. */
internal data class Viewed(
    val conversationId: String,
    val itemId: String,
    val pictures: List<FileRef>,
    val at: Int,
)

private const val NOT_LOADED = "It did not load"

/** With more pictures the line over them says enough. */
private const val MOST_DOTS = 12

/** A drag down closes it from here on, or at this speed. */
private val LET_GO = 120.dp
private val LET_GO_SPEED = 900.dp

/** The fingers rest so long before a part of the picture is read again. */
private const val SETTLED_MS = 80L

private val PICTURE_CORNER = 10.dp
private val PICTURE_LINE = OrtziColors.Ink.copy(alpha = .07f)

/**
 * Two fingers make a picture larger, two taps too. A swipe goes to the next one of the message. A
 * drag down and Back close it. [there] is false while it goes away.
 */
@Composable
internal fun PictureViewer(viewed: Viewed, files: ChatFiles, there: Boolean, onClose: () -> Unit) {
    BackHandler(enabled = there, onBack = onClose)
    val focus = LocalFocusManager.current
    // The keyboard would stand over the pictures.
    LaunchedEffect(Unit) { focus.clearFocus() }

    val pictures = viewed.pictures
    val pager = rememberPagerState(viewed.at) { pictures.size }
    var large by remember { mutableStateOf(false) }
    /** How far he has dragged it down. */
    var pulled by remember { mutableFloatStateOf(0f) }
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current
    val letGo = with(density) { LET_GO.toPx() }
    val letGoSpeed = with(density) { LET_GO_SPEED.toPx() }
    val close by rememberUpdatedState(onClose)
    val release: (Float) -> Unit = { speed ->
        if (pulled > letGo || speed > letGoSpeed) {
            close()
        } else {
            scope.launch {
                animate(pulled, 0f, animationSpec = tween(OrtziMotion.CHANGE_MS, easing = OrtziMotion.Out)) { at, _ ->
                    pulled = at
                }
            }
        }
    }
    val shown = { (1f - pulled / (letGo * 3)).coerceIn(0f, 1f) }
    Box(modifier = Modifier.fillMaxSize().testTag("viewer")) {
        Box(Modifier.fillMaxSize().graphicsLayer { alpha = shown() }.background(OrtziColors.Tray))
        Column(modifier = Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
            val file = pictures[pager.currentPage]
            Head(file, pager.currentPage, pictures.size, close, Modifier.graphicsLayer { alpha = shown() })
            HorizontalPager(
                state = pager,
                // A large picture moves under the finger.
                userScrollEnabled = !large && pulled == 0f,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .graphicsLayer { translationY = pulled }
                    .testTag("viewer_pager"),
            ) { page ->
                Stage(
                    file = pictures[page],
                    current = page == pager.settledPage,
                    onLarge = { large = it },
                    onPull = { by -> pulled = (pulled + by).coerceAtLeast(0f) },
                    onRelease = release,
                )
            }
            Foot(
                of = FileOf(viewed.conversationId, viewed.itemId, file),
                at = pager.currentPage,
                count = pictures.size,
                files = files,
                modifier = Modifier.graphicsLayer { alpha = shown() },
            )
        }
    }
}

@Composable
private fun Head(file: FileRef, at: Int, count: Int, onClose: () -> Unit, modifier: Modifier) {
    val place = if (count > 1) "${at + 1} of $count" else null
    val size = file.sizeBytes?.let { AttachmentPolicy.formatFileSize(it.toLong()) }
    Row(
        modifier = modifier.fillMaxWidth().padding(start = 4.dp, end = 16.dp, top = 5.dp, bottom = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrtziIconButton(
            resId = R.drawable.ic_x,
            contentDescription = "Close",
            onClick = onClose,
            tint = OrtziColors.Ink2,
            modifier = Modifier.testTag("viewer_close"),
        )
        Column(
            modifier = Modifier
                .padding(start = 4.dp)
                .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }
                .testTag("viewer_name"),
        ) {
            Text(
                text = file.name,
                fontSize = 16.sp,
                lineHeight = 21.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink,
                maxLines = 1,
                overflow = TextOverflow.MiddleEllipsis,
            )
            Text(
                text = listOfNotNull(size, place).joinToString(" · "),
                fontSize = 13.sp,
                lineHeight = 17.sp,
                color = OrtziColors.Ink3,
            )
        }
    }
}

@Composable
private fun Foot(of: FileOf, at: Int, count: Int, files: ChatFiles, modifier: Modifier) {
    Column(
        modifier = modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (count in 2..MOST_DOTS) {
            // The line under the name says it in words.
            Row(modifier = Modifier.padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(17.dp)) {
                repeat(count) {
                    val color = if (it == at) OrtziColors.Ink else OrtziColors.Ink4
                    Box(Modifier.size(7.dp).background(color, CircleShape))
                }
            }
        }
        val work = files.workOn(of)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally)) {
            ViewerButton(of, FileAct.SAVE, "Save", R.drawable.ic_arrow_down_to_line, work, files, "viewer_save")
            ViewerButton(of, FileAct.SHARE, "Share", R.drawable.ic_share, work, files, "viewer_share")
        }
    }
}

@Composable
private fun ViewerButton(
    of: FileOf,
    act: FileAct,
    label: String,
    @DrawableRes icon: Int,
    work: FileWork?,
    files: ChatFiles,
    tag: String,
) {
    val busy = work is FileWork.Getting && work.act == act
    val mine = when (work) {
        is FileWork.Saved -> act == FileAct.SAVE
        is FileWork.Failed -> work.act == act
        is FileWork.Getting, null -> false
    }
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(24.dp))
            .clickable(onClickLabel = if (busy) "Stop" else label, role = Role.Button) {
                if (busy) files.stop(of) else files.start(act, of)
            }
            .semantics { if (mine) liveRegion = LiveRegionMode.Polite }
            .heightIn(min = 48.dp)
            .padding(horizontal = 16.dp)
            .testTag(tag),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(modifier = Modifier.size(20.dp), contentAlignment = Alignment.Center) {
            if (busy) {
                WorkingSpinner(size = 16.dp, indicatorColor = OrtziColors.Ink2, label = null)
            } else {
                val done = mine && work is FileWork.Saved
                OrtziIcon(
                    resId = if (done) R.drawable.ic_check else icon,
                    contentDescription = null,
                    size = 20.dp,
                    tint = OrtziColors.Ink2,
                )
            }
        }
        Text(
            text = wordsOf(work).takeIf { mine } ?: label,
            fontSize = 15.sp,
            lineHeight = 20.sp,
            color = OrtziColors.Ink2,
        )
    }
}

/** One picture, in the room between the lines over and under it. */
@Composable
private fun Stage(
    file: FileRef,
    current: Boolean,
    onLarge: (Boolean) -> Unit,
    onPull: (Float) -> Unit,
    onRelease: (speed: Float) -> Unit,
) {
    val image = file.image ?: return
    val source = LocalPictureSource.current
    val density = LocalDensity.current
    val own = with(density) { Size(image.width.toInt().dp.toPx(), image.height.toInt().dp.toPx()) }
    val margin = with(density) { 12.dp.toPx() }
    val zoom = remember(image.id) { PictureZoom(Size(image.width.toFloat(), image.height.toFloat())) }
    val scope = rememberCoroutineScope()
    var whole by remember(image.id) { mutableStateOf<ImageBitmap?>(null) }
    var failed by remember(image.id) { mutableStateOf(false) }
    var piece by remember(image.id) { mutableStateOf<Piece?>(null) }

    LaunchedEffect(current) {
        if (current) snapshotFlow { zoom.isLarge }.collect(onLarge)
    }
    LaunchedEffect(image.id, source) {
        if (source == null) return@LaunchedEffect
        snapshotFlow { zoom.room }.collectLatest { room ->
            if (room.isEmpty()) return@collectLatest
            val read = loadChatPicture(source, pictureKey(image, room.width.roundToInt(), room.height.roundToInt()))
            whole = read ?: whole
            failed = whole == null
        }
    }
    LaunchedEffect(image.id, source) {
        if (source != null) readPieces(image, source, zoom) { piece = it }
    }

    val pull by rememberUpdatedState(onPull)
    val release by rememberUpdatedState(onRelease)
    Box(contentAlignment = Alignment.Center, modifier = Modifier.fillMaxSize()) {
        Canvas(
            modifier = Modifier
                .fillMaxSize()
                .clipToBounds()
                .onSizeChanged {
                    // At the sides there is room while it is whole. Large, it goes to the edges.
                    val room = it.toSize()
                    val most = Size(room.width - margin * 2, room.height)
                    zoom.fit(room, own * minOf(1f, most.width / own.width, most.height / own.height))
                }
                .pointerInput(zoom) {
                    detectTapGestures(onDoubleTap = { at -> scope.launch { zoom.toggle(at) } })
                }
                .pointerInput(zoom) { moves(zoom, { pull(it) }, { release(it) }) }
                .semantics {
                    role = Role.Image
                    contentDescription = file.name
                    onClick(label = if (zoom.isLarge) "Show all of it" else "Make it large") {
                        scope.launch { zoom.toggle() }
                        true
                    }
                }
                .testTag("viewer_picture_${file.name}"),
        ) {
            val place = zoom.place
            val corner = CornerRadius(PICTURE_CORNER.toPx())
            clipPath(Path().apply { addRoundRect(RoundRect(place, corner)) }) {
                val bitmap = whole
                if (bitmap == null) drawRect(OrtziColors.Sunk2, place.topLeft, place.size) else draw(bitmap, place)
                // Where it is one drawn pixel to one of its own, the whole is as sharp.
                piece?.takeIf { zoom.isLarge }?.let {
                    val scale = place.width / image.width.toFloat()
                    draw(it.bitmap, Rect(place.topLeft + it.of.topLeft * scale, it.of.size * scale))
                }
            }
            drawRoundRect(PICTURE_LINE, place.topLeft, place.size, corner, Stroke(1.dp.toPx()))
        }
        if (failed) Text(text = NOT_LOADED, fontSize = 15.sp, color = OrtziColors.Ink2)
    }
}

private fun DrawScope.draw(bitmap: ImageBitmap, at: Rect) {
    val from = at.topLeft.round()
    val to = at.bottomRight.round()
    drawImage(
        image = bitmap,
        dstOffset = from,
        dstSize = IntSize(to.x - from.x, to.y - from.y),
        srcOffset = IntOffset.Zero,
    )
}

/** While a picture is large, reads what is in sight of it as sharp as it is drawn. */
private suspend fun readPieces(
    image: ImageRef,
    source: PictureSource,
    zoom: PictureZoom,
    show: (Piece?) -> Unit,
) {
    var reader: PieceReader? = null
    try {
        snapshotFlow { if (zoom.isLarge) zoom.inSight() else null }.collectLatest { sight ->
            if (sight == null) {
                show(null)
                return@collectLatest
            }
            delay(SETTLED_MS)
            val (seen, density) = sight
            val piece = withContext(pictureReads) {
                try {
                    val open = reader ?: PieceReader.of(source.picture(image.id).bytes).also { reader = it }
                    open.read(seen, density)
                } catch (_: Exception) {
                    // The whole stays, less sharp.
                    null
                }
            }
            if (piece != null) show(piece)
        }
    } finally {
        reader?.close()
    }
}

private enum class Way { PINCH, MOVE, PULL, NOT_OURS }

/**
 * What the fingers do with a picture. A drag to the side over a whole one is the pager's, which
 * sees it after this.
 */
private suspend fun PointerInputScope.moves(
    zoom: PictureZoom,
    onPull: (Float) -> Unit,
    onRelease: (speed: Float) -> Unit,
) = awaitEachGesture {
    awaitFirstDown(requireUnconsumed = false)
    val speed = VelocityTracker()
    var way: Way? = null
    var moved = Offset.Zero
    try {
        while (true) {
            val event = awaitPointerEvent()
            val fingers = event.changes.filter { it.pressed }
            if (fingers.isEmpty()) break
            val pan = event.calculatePan()
            if (fingers.size > 1 && way != Way.PULL) way = Way.PINCH
            if (way == null) {
                moved += pan
                if (moved.getDistance() <= viewConfiguration.touchSlop) continue
                way = when {
                    zoom.isLarge -> Way.MOVE
                    moved.y > abs(moved.x) -> Way.PULL
                    else -> Way.NOT_OURS
                }
            }
            when (way) {
                Way.PINCH, Way.MOVE -> {
                    val about = event.calculateCentroid(useCurrent = false)
                    val factor = if (way == Way.PINCH) event.calculateZoom() else 1f
                    if (about != Offset.Unspecified) zoom.change(factor, about, pan)
                }
                Way.PULL -> {
                    // The picture goes with the finger, so the finger does not move on it.
                    moved += pan
                    speed.addPosition(fingers[0].uptimeMillis, moved)
                    onPull(pan.y)
                }
                Way.NOT_OURS -> continue
            }
            event.changes.forEach { it.consume() }
        }
    } finally {
        if (way == Way.PULL) onRelease(speed.calculateVelocity().y)
    }
}
