package com.uesteibar.ortzi.ui

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.DrawableRes
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import com.uesteibar.ortzi.Captures
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.PickSource
import com.uesteibar.ortzi.PictureRules
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import java.io.File
import kotlin.math.roundToInt

private const val PAPERCLIP_TAG = "composer_attach"
private const val NO_CAMERA = "No camera app on this phone"
private const val COME_IN_MS = 160
private const val COME_IN_FROM = 0.94f
/** A menu that closes goes toward its paperclip, to this size. */
private const val GO_TO = 0.98f

/** Which paperclip has its menu open: one at most. */
@Stable
internal class AttachMenu {
    var open: AttachButton? by mutableStateOf(null)
}

/** The paperclip of one composer: where it stands, and what a press of it does. */
@Stable
internal class AttachButton(
    private val menu: AttachMenu,
    val targetKey: String,
    private val view: View,
) {
    var bounds by mutableStateOf(Rect.Zero)

    fun press() {
        if (menu.open === this) close() else menu.open = this
    }

    /** What he closed gives the focus of TalkBack back to where he opened it. */
    fun close() {
        if (menu.open !== this) return
        menu.open = null
        view.post { view.focusForAccessibility(PAPERCLIP_TAG) }
    }

    /** The composer is gone, and its menu with it. */
    fun leave() {
        if (menu.open === this) menu.open = null
    }
}

private val LocalAttachMenu = staticCompositionLocalOf { AttachMenu() }

@Composable
internal fun rememberAttachButton(targetKey: String): AttachButton {
    val menu = LocalAttachMenu.current
    val view = LocalView.current
    val button = remember(menu, targetKey) { AttachButton(menu, targetKey, view) }
    DisposableEffect(button) { onDispose { button.leave() } }
    return button
}

internal fun Modifier.attachAnchor(button: AttachButton?): Modifier =
    if (button == null) this else onGloballyPositioned { button.bounds = it.boundsInRoot() }

/** Compose has no way to move the focus of TalkBack to a node: the view under it has. */
private fun View.focusForAccessibility(tag: String) {
    val node = (this as? RootForTest)?.semanticsOwner
        ?.getAllSemanticsNodes(mergingEnabled = true)
        ?.firstOrNull { it.config.getOrNull(SemanticsProperties.TestTag) == tag }
        ?: return
    accessibilityNodeProvider?.performAction(node.id, AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null)
}

/** The system's photo picker, for as many pictures as the message still takes. */
private class PickPictures : ActivityResultContract<Int, List<Uri>>() {
    override fun createIntent(context: Context, input: Int): Intent {
        val request = PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
        return if (input == 1) {
            ActivityResultContracts.PickVisualMedia().createIntent(context, request)
        } else {
            ActivityResultContracts.PickMultipleVisualMedia(input).createIntent(context, request)
        }
    }

    override fun parseResult(resultCode: Int, intent: Intent?): List<Uri> =
        ActivityResultContracts.PickMultipleVisualMedia().parseResult(resultCode, intent)
}

/**
 * The menu and what its rows open. It stands at the root, over every screen and under no keyboard
 * of its own. What the picker or the camera brings back finds it also when the activity was made
 * again in between, which is why the message it is for is saved with it.
 */
@Composable
fun AttachHost(state: OrtziState, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val menu = remember { AttachMenu() }
    var wanted by rememberSaveable { mutableStateOf<String?>(null) }
    var shot by rememberSaveable { mutableStateOf<String?>(null) }

    fun bring(uris: List<Uri>, source: PickSource) {
        wanted?.let { state.attachUris(it, uris.map(Uri::toString), source) }
    }

    val pictures = rememberLauncherForActivityResult(PickPictures()) { bring(it, PickSource.PHOTOS) }
    val files = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) {
        bring(it, PickSource.FILES)
    }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { taken ->
        val photo = shot?.let { File(File(context.cacheDir, Captures.DIRECTORY), it) }
        shot = null
        if (photo != null) {
            if (taken && photo.length() > 0L) {
                bring(listOf(context.uriOf(photo)), PickSource.CAMERA)
            } else {
                photo.delete()
            }
        }
    }

    fun takePhoto(targetKey: String) {
        val directory = File(context.cacheDir, Captures.DIRECTORY).apply { mkdirs() }
        val photo = Captures.newFile(directory, System.currentTimeMillis())
        shot = photo.name
        try {
            camera.launch(context.uriOf(photo))
        } catch (_: ActivityNotFoundException) {
            shot = null
            state.sayAtComposer(targetKey, NO_CAMERA)
        }
    }

    fun choose(targetKey: String, row: AttachRow) {
        val room = PictureRules.roomLeft(state.attachedFilesFor(targetKey).size)
        if (room == 0) {
            state.sayAtComposer(targetKey, PictureRules.TOO_MANY_FILES)
            return
        }
        wanted = targetKey
        when (row) {
            AttachRow.PHOTOS -> pictures.launch(room)
            AttachRow.CAMERA -> takePhoto(targetKey)
            AttachRow.FILES -> state.filePickerOverrideForTest
                ?.let { bring(it().map(Uri::parse), PickSource.FILES) }
                ?: files.launch(arrayOf("*/*"))
        }
    }

    CompositionLocalProvider(LocalAttachMenu provides menu) {
        Box(Modifier.fillMaxSize()) {
            content()
            // A menu that closes leaves where it opened.
            rememberLeaving(menu.open, Unit, OrtziMotion.QUICK_MS)?.let { shown ->
                val button = shown.value
                AttachLayer(button, shown.gone) { row ->
                    button.close()
                    choose(button.targetKey, row)
                }
            }
        }
    }
}

private fun Context.uriOf(file: File): Uri =
    FileProvider.getUriForFile(this, "$packageName.fileprovider", file)

private enum class AttachRow(val label: String, @DrawableRes val icon: Int, val tag: String) {
    PHOTOS("Photos", R.drawable.ic_image, "attach_photos"),
    CAMERA("Camera", R.drawable.ic_camera, "attach_camera"),
    FILES("Files", R.drawable.ic_file_text, "attach_files"),
}

/** The menu over the paperclip, and under it what takes a press outside, so that it does no more. */
@Composable
private fun AttachLayer(button: AttachButton, gone: Animatable<Float, *>?, onChoose: (AttachRow) -> Unit) {
    if (gone == null) BackClosesFirst(button::close)
    val shown = remember(button) { Animatable(0f) }
    LaunchedEffect(button) { shown.animateTo(1f, tween(COME_IN_MS, easing = OrtziMotion.Out)) }
    val shape = RoundedCornerShape(14.dp)

    if (gone == null) {
        Box(
            Modifier
                .fillMaxSize()
                .pointerInput(button) {
                    awaitEachGesture {
                        awaitFirstDown().consume()
                        button.close()
                    }
                },
        )
    }
    Box(
        Modifier.layout { measurable, constraints ->
            val menu = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
            // As the demo: 2 dp inside the composer, and 18 dp over the circle of the paperclip,
            // which is 10 dp over the closed composer.
            val left = button.bounds.left - 1.dp.toPx()
            val top = button.bounds.top - 14.dp.toPx() - menu.height
            layout(constraints.maxWidth, constraints.maxHeight) {
                menu.place(left.roundToInt(), top.roundToInt().coerceAtLeast(0))
            }
        },
    ) {
        Column(
            modifier = Modifier
                .then(if (gone == null) Modifier else Modifier.takesNoInput())
                .graphicsLayer {
                    val left = OrtziMotion.Out.transform(gone?.value ?: 0f)
                    val scale = (COME_IN_FROM + (1f - COME_IN_FROM) * shown.value) * (1f - (1f - GO_TO) * left)
                    scaleX = scale
                    scaleY = scale
                    alpha = shown.value * (1f - left)
                    transformOrigin = TransformOrigin(20.dp.toPx() / size.width, 1f)
                    // Else the shadow is cut while it comes in.
                    compositingStrategy = CompositingStrategy.ModulateAlpha
                }
                .testTag("attach_menu")
                .width(IntrinsicSize.Max)
                .widthIn(min = 196.dp)
                .dropShadow(
                    shape,
                    Shadow(radius = 28.dp, color = OrtziColors.PopShadow, offset = DpOffset(0.dp, 8.dp)),
                )
                .background(OrtziColors.Bg, shape)
                .border(0.5.dp, OrtziColors.PopShadow, shape)
                .pointerInput(Unit) {}
                .semantics {
                    paneTitle = "Attach"
                    isTraversalGroup = true
                }
                .padding(4.dp),
        ) {
            AttachRow.entries.forEach { row -> AttachMenuRow(row) { onChoose(row) } }
        }
    }
}

@Composable
private fun AttachMenuRow(row: AttachRow, onClick: () -> Unit) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        modifier = Modifier
            .testTag(row.tag)
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp),
    ) {
        OrtziIcon(row.icon, contentDescription = null, size = 20.dp, tint = OrtziColors.Ink2)
        Text(row.label, fontSize = 16.sp, color = OrtziColors.Ink, softWrap = false)
    }
}
