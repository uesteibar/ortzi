package com.uesteibar.ortzi.ui

import android.content.Context
import android.graphics.SurfaceTexture
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadataRetriever
import android.media.MediaPlayer
import android.view.Surface
import android.view.TextureView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.FileAct
import com.uesteibar.ortzi.FileOf
import com.uesteibar.ortzi.FileWork
import com.uesteibar.ortzi.PlayFailed
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziRadii
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ortzi_core.FileRef
import java.io.File
import java.io.IOException
import java.util.Locale
import kotlin.math.abs
import kotlin.math.sin

/** What plays in the chat. docs/design.md, "Files and pictures in a message". */
internal enum class Plays { VIDEO, SOUND }

/**
 * The endings that the phone's own player plays on every version that Ortzi runs on (Android 9 and
 * later): MP4, 3GP, WebM and Matroska video; MP3, AAC, WAV, FLAC, AMR and Ogg (Vorbis and Opus)
 * sound. QuickTime is left out: the platform does not promise it.
 */
private val videoEndings = setOf("mp4", "m4v", "3gp", "webm", "mkv")
private val soundEndings = setOf("mp3", "m4a", "aac", "wav", "ogg", "oga", "opus", "flac", "amr")

internal fun playsAs(file: FileRef): Plays? {
    if (file.gone != null) return null
    val ending = file.name.substringAfterLast('.', "").lowercase(Locale.ROOT)
    return when (ending) {
        in videoEndings -> Plays.VIDEO
        in soundEndings -> Plays.SOUND
        else -> null
    }
}

/** A video of at most this size that is in sight gets its first frame and its length at once. */
private const val AT_ONCE_BYTES = 20L * 1024 * 1024
private const val TICK_MS = 200L

/** One thing plays at a time, and nothing while Ortzi is not in front. */
internal object NowPlaying {
    private var current: MediaPlayer? = null

    fun began(player: MediaPlayer) {
        current?.takeIf { it !== player }?.let { if (it.isPlaying) it.pause() }
        current = player
    }

    fun stop() {
        current?.let { if (it.isPlaying) it.pause() }
    }

    fun released(player: MediaPlayer) {
        if (current === player) current = null
    }
}

/** `1:05`. */
internal fun clock(ms: Int): String {
    val whole = (ms / 1000).coerceAtLeast(0)
    val hours = whole / 3600
    val minutes = whole % 3600 / 60
    val rest = "%02d".format(whole % 60)
    return if (hours > 0) "$hours:${"%02d".format(minutes)}:$rest" else "$minutes:$rest"
}

/** Why the player stopped, in words. */
private fun whyNot(what: Int, extra: Int): String = when {
    what == MediaPlayer.MEDIA_ERROR_UNSUPPORTED || extra == MediaPlayer.MEDIA_ERROR_UNSUPPORTED ->
        "Its format does not play here"
    what == MediaPlayer.MEDIA_ERROR_MALFORMED || extra == MediaPlayer.MEDIA_ERROR_MALFORMED ->
        "It could not be decoded"
    else -> "It did not play"
}

/** A player of a file, with its time, made when he first presses play and released when it goes. */
private class Playing(context: Context, file: File, val onBroken: (String) -> Unit) {
    val player = MediaPlayer()
    var prepared = false
    var wantsPlay = true
    private val audio = context.getSystemService(AudioManager::class.java)
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                .build(),
        )
        // Another app's sound, a call: it stops, and he plays it again.
        .setOnAudioFocusChangeListener { change -> if (change < 0 && player.isPlaying) player.pause() }
        .build()

    init {
        player.setAudioAttributes(
            AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build(),
        )
        player.setOnErrorListener { _, what, extra ->
            onBroken(whyNot(what, extra))
            true
        }
        player.setOnPreparedListener {
            prepared = true
            if (wantsPlay) play()
        }
        try {
            player.setDataSource(file.path)
            player.prepareAsync()
        } catch (_: IOException) {
            onBroken("It did not load")
        } catch (_: IllegalStateException) {
            onBroken("It did not load")
        }
    }

    fun play() {
        wantsPlay = true
        if (!prepared) return
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return
        NowPlaying.began(player)
        player.start()
    }

    fun pause() {
        wantsPlay = false
        if (prepared && player.isPlaying) player.pause()
    }

    fun seek(ms: Int) {
        if (prepared) player.seekTo(ms)
    }

    val length get() = if (prepared) player.duration else 0
    val time get() = if (prepared) player.currentPosition else 0
    val isPlaying get() = prepared && player.isPlaying

    fun release() {
        NowPlaying.released(player)
        audio.abandonAudioFocusRequest(focus)
        player.release()
    }
}

/** Stops what plays when Ortzi goes to the background. */
@Composable
private fun StopInTheBackground() {
    val owner = LocalLifecycleOwner.current
    DisposableEffect(owner) {
        val observer = LifecycleEventObserver { _, event -> if (event == Lifecycle.Event.ON_STOP) NowPlaying.stop() }
        owner.lifecycle.addObserver(observer)
        onDispose { owner.lifecycle.removeObserver(observer) }
    }
}

/** The state of a file that plays: got when wanted, with a player after his first press. */
private class PlayState {
    var file by mutableStateOf<File?>(null)
    var getting by mutableStateOf(false)
    var failed by mutableStateOf<String?>(null)
    var broken by mutableStateOf<String?>(null)
    var playing by mutableStateOf<Playing?>(null)
    var time by mutableIntStateOf(0)
    var length by mutableIntStateOf(0)
    var isPlaying by mutableStateOf(false)
    var poster by mutableStateOf<ImageBitmap?>(null)
}

@Composable
private fun rememberPlayState(itemId: String, file: FileRef, video: Boolean): Pair<PlayState, () -> Unit> {
    val acts = LocalMessageActs.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val state = remember(itemId, file.id) { PlayState() }
    val of = FileOf(acts.conversationId, itemId, file)
    suspend fun load(): File? {
        state.file?.let { return it }
        state.getting = true
        state.failed = null
        return try {
            acts.files.toPlay(of).also { got ->
                if (video) {
                    withContext(Dispatchers.IO) { firstFrame(got) }?.let { (poster, length) ->
                        state.poster = poster
                        state.length = length
                    }
                }
                state.file = got
            }
        } catch (e: PlayFailed) {
            state.failed = e.reason
            null
        } finally {
            state.getting = false
        }
    }
    val press = {
        val now = state.playing
        when {
            now == null -> scope.launch {
                val got = load() ?: return@launch
                state.playing = Playing(context, got) { state.broken = it }
            }
            now.isPlaying -> now.pause()
            else -> now.play()
        }
        Unit
    }
    val small = file.sizeBytes?.let { it.toLong() <= AT_ONCE_BYTES } == true
    // In sight and small: its first frame and its length at once. A sound waits for a press.
    LaunchedEffect(file.id, small) { if (video && small) load() }
    LaunchedEffect(state.playing) {
        val now = state.playing ?: return@LaunchedEffect
        while (true) {
            state.time = now.time
            if (now.length > 0) state.length = now.length
            state.isPlaying = now.isPlaying
            delay(TICK_MS)
        }
    }
    // Off screen, or the chat left: it is released.
    DisposableEffect(state.playing) {
        val now = state.playing
        onDispose { now?.release() }
    }
    StopInTheBackground()
    return state to press
}

private fun firstFrame(file: File): Pair<ImageBitmap?, Int>? = try {
    MediaMetadataRetriever().run {
        try {
            setDataSource(file.path)
            val length = extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toIntOrNull() ?: 0
            getFrameAtTime(0)?.asImageBitmap() to length
        } finally {
            release()
        }
    }
} catch (_: RuntimeException) {
    null
}

/** A file that did not play: why, over the chip that opens it as any file. */
@Composable
private fun NotPlayed(itemId: String, file: FileRef, why: String, modifier: Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(why, fontSize = 13.sp, lineHeight = 18.sp, color = OrtziColors.Ink3)
        FileChip(itemId, file, plays = false)
    }
}

/** A bar to seek: a press or a drag moves to its place. */
private fun Modifier.seeking(length: Int, onSeek: (Int) -> Unit): Modifier = this
    .pointerInput(length) {
        detectTapGestures { onSeek((it.x / size.width * length).toInt().coerceIn(0, length)) }
    }
    .pointerInput(length) {
        detectHorizontalDragGestures { change, _ ->
            onSeek((change.position.x / size.width * length).toInt().coerceIn(0, length))
        }
    }
    .semantics {
        contentDescription = "Time"
        progressBarRangeInfo = ProgressBarRangeInfo(0f, 0f..length.toFloat().coerceAtLeast(1f))
        setProgress { onSeek(it.toInt()); true }
    }

@Composable
private fun SaveIcon(itemId: String, file: FileRef, tint: Color, modifier: Modifier = Modifier) {
    val acts = LocalMessageActs.current
    val of = FileOf(acts.conversationId, itemId, file)
    val work = acts.files.workOn(of)
    IconPlace(work is FileWork.Saved) { saved ->
        OrtziIconButton(
            resId = if (saved) R.drawable.ic_check else R.drawable.ic_arrow_down_to_line,
            contentDescription = "Save ${file.name}",
            onClick = { acts.files.start(FileAct.SAVE, of) },
            iconSize = 18.dp,
            tint = tint,
            enabled = work !is FileWork.Getting,
            modifier = modifier.testTag("save_${file.name}"),
        )
    }
}

/** The surface that a video draws on. */
@Composable
private fun VideoSurface(playing: Playing, modifier: Modifier) {
    AndroidView(
        modifier = modifier,
        factory = { context ->
            TextureView(context).apply {
                surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                    override fun onSurfaceTextureAvailable(texture: SurfaceTexture, width: Int, height: Int) {
                        playing.player.setSurface(Surface(texture))
                    }

                    override fun onSurfaceTextureSizeChanged(texture: SurfaceTexture, width: Int, height: Int) {}

                    override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean {
                        runCatching { playing.player.setSurface(null) }
                        return true
                    }

                    override fun onSurfaceTextureUpdated(texture: SurfaceTexture) {}
                }
            }
        },
    )
}

private val scrim = Color(0xB80F0F0F)

/**
 * A video: a rounded box with a hairline, always 16 by 9, so that nothing moves when its size comes.
 * A press plays it in place, with pause, time, a bar to seek and full screen.
 */
@Composable
internal fun VideoPart(itemId: String, file: FileRef, modifier: Modifier = Modifier) {
    val (state, press) = rememberPlayState(itemId, file, video = true)
    state.broken?.let {
        NotPlayed(itemId, file, "The video did not play. $it.", modifier)
        return
    }
    var full by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(OrtziRadii.R3)
    val playing = state.playing
    val box: @Composable (Modifier, Boolean) -> Unit = { boxModifier, inFull ->
        Box(boxModifier) {
            if (playing != null && (inFull == full)) {
                VideoSurface(playing, Modifier.fillMaxSize())
            } else {
                state.poster?.let {
                    Image(it, contentDescription = null, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize())
                }
            }
            if (state.poster == null && playing == null) {
                Row(Modifier.fillMaxWidth().padding(14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(file.name, fontSize = 14.sp, color = OrtziColors.Ink2, maxLines = 1,
                        overflow = TextOverflow.MiddleEllipsis, modifier = Modifier.weight(1f, fill = false))
                    file.sizeBytes?.let {
                        Text(AttachmentPolicy.formatFileSize(it.toLong()), fontSize = 13.sp, color = OrtziColors.Ink3)
                    }
                }
            }
            if (!state.isPlaying) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(56.dp)
                        .clip(CircleShape)
                        .background(scrim)
                        .clickable(onClickLabel = "Play", role = Role.Button, onClick = press)
                        .semantics { contentDescription = "Play ${file.name}" },
                ) {
                    if (state.getting) {
                        WorkingSpinner(size = 20.dp, indicatorColor = Color.White, label = null)
                    } else {
                        OrtziIcon(resId = R.drawable.ic_play, contentDescription = null, size = 20.dp, tint = Color.White)
                    }
                }
            }
            if (playing == null && state.length > 0) {
                Text(
                    clock(state.length),
                    fontSize = 12.sp,
                    color = Color.White,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(8.dp)
                        .clip(RoundedCornerShape(9.dp))
                        .background(scrim)
                        .padding(horizontal = 7.dp, vertical = 1.dp),
                )
            }
            state.failed?.let {
                Text(it, fontSize = 13.sp, color = OrtziColors.Bad,
                    modifier = Modifier.align(Alignment.BottomStart).padding(14.dp))
            }
            if (!inFull) {
                Box(Modifier.align(Alignment.TopEnd).padding(4.dp).clip(CircleShape).background(scrim.copy(alpha = .4f))) {
                    SaveIcon(itemId, file, Color.White)
                }
            }
            if (playing != null) {
                VideoControls(state, playing, press, inFull) { full = !full }
            }
        }
    }
    box(
        modifier
            .fillMaxWidth()
            .aspectRatio(16f / 9f)
            .clip(shape)
            .background(OrtziColors.Sunk)
            .border(1.dp, OrtziColors.Line, shape)
            .clickable(onClickLabel = if (state.isPlaying) "Pause" else "Play", onClick = press)
            .testTag("video_${file.name}"),
        false,
    )
    if (full) {
        Dialog(onDismissRequest = { full = false }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
            box(Modifier.fillMaxSize().background(Color.Black), true)
        }
    }
}

@Composable
private fun androidx.compose.foundation.layout.BoxScope.VideoControls(
    state: PlayState,
    playing: Playing,
    press: () -> Unit,
    inFull: Boolean,
    toggleFull: () -> Unit,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier
            .align(Alignment.BottomCenter)
            .fillMaxWidth()
            .background(Brush.verticalGradient(listOf(Color.Transparent, scrim)))
            .padding(horizontal = 4.dp),
    ) {
        OrtziIconButton(
            resId = if (state.isPlaying) R.drawable.ic_pause else R.drawable.ic_play,
            contentDescription = if (state.isPlaying) "Pause" else "Play",
            onClick = press,
            iconSize = 16.dp,
            tint = Color.White,
        )
        Text(clock(state.time), fontSize = 12.sp, color = Color.White)
        val done = if (state.length > 0) state.time.toFloat() / state.length else 0f
        Canvas(
            Modifier
                .weight(1f)
                .height(48.dp)
                .seeking(state.length) { playing.seek(it); state.time = it }
                .testTag("video_seek"),
        ) {
            val y = size.height / 2
            val bar = 3.dp.toPx()
            drawRoundRect(Color.White.copy(alpha = .35f), Offset(0f, y - bar / 2), Size(size.width, bar), CornerRadius(bar))
            drawRoundRect(Color.White, Offset(0f, y - bar / 2), Size(size.width * done, bar), CornerRadius(bar))
        }
        Text(clock(state.length), fontSize = 12.sp, color = Color.White)
        OrtziIconButton(
            resId = R.drawable.ic_maximize,
            contentDescription = if (inFull) "Leave full screen" else "Full screen",
            onClick = toggleFull,
            iconSize = 16.dp,
            tint = Color.White,
        )
    }
}

/** The bars of a sound: one fixed shape. */
private val bars = List(34) { i -> 5f + abs(sin(i * 1.7f) * 15f) + (i % 3) * 2f }

/** A sound: one row with play, bars that fill as it plays, its time and save. */
@Composable
internal fun SoundPart(itemId: String, file: FileRef, modifier: Modifier = Modifier) {
    val (state, press) = rememberPlayState(itemId, file, video = false)
    state.broken?.let {
        NotPlayed(itemId, file, "The sound did not play. $it.", modifier)
        return
    }
    val done = if (state.length > 0) state.time.toFloat() / state.length else 0f
    val said = state.failed ?: when {
        state.length == 0 -> file.sizeBytes?.let { AttachmentPolicy.formatFileSize(it.toLong()) } ?: ""
        state.isPlaying || state.time > 0 -> clock(state.time)
        else -> clock(state.length)
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        modifier = modifier
            .widthIn(max = 400.dp)
            .fillMaxWidth()
            .heightIn(min = CHIP_HEIGHT)
            .clip(RoundedCornerShape(CHIP_HEIGHT / 2))
            .background(OrtziColors.Sunk)
            .padding(start = 8.dp)
            .testTag("sound_${file.name}"),
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(34.dp)
                .clip(CircleShape)
                .background(OrtziColors.Ink)
                .clickable(onClickLabel = if (state.isPlaying) "Pause" else "Play", role = Role.Button, onClick = press)
                .semantics {
                    contentDescription = "${if (state.isPlaying) "Pause" else "Play"} ${file.name}"
                    if (state.getting) stateDescription = "Loading"
                },
        ) {
            if (state.getting) {
                WorkingSpinner(size = 16.dp, indicatorColor = OrtziColors.Bg, label = null)
            } else {
                OrtziIcon(
                    resId = if (state.isPlaying) R.drawable.ic_pause else R.drawable.ic_play,
                    contentDescription = null,
                    size = 14.dp,
                    tint = OrtziColors.Bg,
                )
            }
        }
        var width by remember { mutableFloatStateOf(0f) }
        Canvas(
            Modifier
                .weight(1f)
                .height(CHIP_HEIGHT)
                .seeking(state.length) { ms -> state.playing?.seek(ms); state.time = ms }
                .testTag("sound_seek"),
        ) {
            width = size.width
            val gap = 2.dp.toPx()
            val each = (size.width - gap * (bars.size - 1)) / bars.size
            bars.forEachIndexed { i, height ->
                val h = height.dp.toPx()
                val on = (i + 0.5f) / bars.size <= done
                drawRoundRect(
                    if (on) OrtziColors.Ink else OrtziColors.Ink4,
                    Offset(i * (each + gap), (size.height - h) / 2),
                    Size(each, h),
                    CornerRadius(2.dp.toPx()),
                )
            }
        }
        Text(said, fontSize = 13.sp, color = if (state.failed != null) OrtziColors.Bad else OrtziColors.Ink3, maxLines = 1)
        SaveIcon(itemId, file, OrtziColors.Ink3)
    }
}

/** The height that a file of a message takes, with the font at its size. */
internal fun playerHeight(file: FileRef, room: androidx.compose.ui.unit.Dp): androidx.compose.ui.unit.Dp? =
    when (playsAs(file)) {
        Plays.VIDEO -> room * (9f / 16f)
        Plays.SOUND -> CHIP_HEIGHT
        null -> null
    }
