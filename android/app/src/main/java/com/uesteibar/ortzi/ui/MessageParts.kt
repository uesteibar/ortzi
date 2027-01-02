package com.uesteibar.ortzi.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.ChatFiles
import com.uesteibar.ortzi.FileAct
import com.uesteibar.ortzi.FileOf
import com.uesteibar.ortzi.FileWork
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.Reveal
import com.uesteibar.ortzi.Reveals
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziRadii
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.Part

/** What can be done with the files and the pictures of the messages of a chat. */
internal class MessageActs(
    val conversationId: String,
    val files: ChatFiles,
    /** Shows pictures over the whole window. */
    val show: (Viewed) -> Unit,
    /** Asks for a picture that is not here. */
    val load: (itemId: String, fileId: String) -> Unit,
    /** Something gets higher by so many pixels with the next layout. It says where it stands now. */
    val grow: (place: LayoutCoordinates?, by: Int) -> Unit,
    /** The replies that are coming in. */
    val reveals: Reveals = Reveals(),
    /** The item gets higher at its end with the next layout: what he reads over that stays. */
    val hold: (itemId: String) -> Unit = {},
    /** A message that did not go: it goes again, back into the composer, or away. */
    val sendAgain: (itemId: String) -> Unit = {},
    val edit: (itemId: String) -> Unit = {},
    val discard: (itemId: String) -> Unit = {},
    /** The widgets of the chats, and a page that a bot opened, over the whole window. */
    val widgets: Widgets = Widgets({ files }) { null },
    val showPage: (PageShown) -> Unit = {},
)

internal val LocalMessageActs = staticCompositionLocalOf<MessageActs> { error("Not in a chat") }

/** The height of a chip, when the font is not so large that its words take two lines. */
internal val CHIP_HEIGHT = 48.dp
private val CHIP_SHAPE = RoundedCornerShape(CHIP_HEIGHT / 2)

/** Several pictures stand in one row, that goes to both edges. */
private val ROW_HEIGHT = 190.dp
private val TALLEST = 360.dp
private val SMALLEST = 40.dp

/** The size of a picture whose size is not known yet: that of most screens. */
private val PLACE = ImageRef("", 1600u, 1000u)

private val GAP = 10.dp
private val GAP_OF_CHIPS = 6.dp

private fun ratio(image: ImageRef): Float =
    image.width.toFloat().coerceAtLeast(1f) / image.height.toFloat().coerceAtLeast(1f)

/** The box of a picture that stands alone. */
private fun alone(image: ImageRef?, room: Dp): DpSize {
    val of = image ?: PLACE
    val width = minOf(of.width.toFloat().dp, room, TALLEST * ratio(of)).coerceAtLeast(SMALLEST)
    return DpSize(width, (width / ratio(of)).coerceIn(SMALLEST, TALLEST))
}

private val Part.isChip get() = this is Part.File || this is Part.Unloaded

private fun gapOver(parts: List<Part>, at: Int): Dp = when {
    at == 0 -> 0.dp
    parts[at].isChip && parts[at - 1].isChip -> GAP_OF_CHIPS
    else -> GAP
}

/** The height of a part with the gap over it. Words have 0: theirs does not change by a file. */
private fun heightOf(parts: List<Part>, at: Int, room: Dp, widget: (FileRef) -> Dp): Dp = gapOver(parts, at) + when (val part = parts[at]) {
    is Part.Markdown -> 0.dp
    is Part.Pictures -> if (part.pictures.size > 1) ROW_HEIGHT else alone(part.pictures[0].image, room).height
    is Part.File -> playerHeight(part.file, room) ?: CHIP_HEIGHT
    is Part.Unloaded -> CHIP_HEIGHT
    is Part.Widget -> widget(part.file)
}

/** Where the parts of a message stand, for what he reads to stay when one gets another height. */
internal class Places {
    private val places = mutableMapOf<Int, LayoutCoordinates>()
    private var heights: ((room: Dp) -> List<Dp>)? = null

    /** The width that they had last. The first layout finds it, after the first [Hold]. */
    var room = 0.dp

    fun at(index: Int) = Modifier.onGloballyPositioned { places[index] = it }

    /** Before the layout of the same frame. [coming]: the reply's own hold sees to its growth. */
    @Composable
    fun Hold(coming: Boolean = false, heightsIn: (room: Dp) -> List<Dp>) {
        val acts = LocalMessageActs.current
        val density = LocalDensity.current
        SideEffect {
            val before = heights?.invoke(room)
            heights = heightsIn
            val now = heightsIn(room)
            // Without a width he has not seen it yet.
            if (coming || before == null || before == now || room == 0.dp) return@SideEffect
            val at = now.indices.firstOrNull { now[it] != before.getOrNull(it) } ?: now.size
            val grown = now.sumOf { it.value.toDouble() } - before.sumOf { it.value.toDouble() }
            acts.grow(places[at], with(density) { grown.toFloat().dp.roundToPx() })
        }
    }
}

/** Where a part stands in the words of a reply, which run over its markdown alone. */
private class Span(val from: Int, val end: Int)

private fun spansOf(parts: List<Part>): List<Span> {
    var next = 0
    var end = 0
    return parts.map { part ->
        val from = next
        if (part is Part.Markdown) {
            end = from + part.text.length
            next = end + 2
        }
        Span(from, end)
    }
}

/** The words of a text that begins at [from], as far as [reveal] has come. */
@Composable
private fun Words(text: String, from: Int, reveal: Reveal?, surface: Color) {
    if (reveal == null) {
        MarkdownReply(markdown = text, surface = surface)
    } else {
        MarkdownReply(
            markdown = text.take(shownEnd(text, (reveal.shown - from).coerceIn(0, text.length))),
            surface = surface,
            coming = SoftEdge(reveal.shown - reveal.solid, (reveal.shown - from - text.length).coerceAtLeast(0)),
        )
    }
}

/**
 * What a bot says: its words, with its pictures and files where it put them. Without [parts] it is
 * all [markdown]. [margin] is the room at both sides, which a row of pictures takes too. While it
 * comes in, [reveal] says how far it shows.
 */
@Composable
internal fun Said(
    itemId: String,
    markdown: String,
    parts: List<Part>,
    margin: Dp,
    surface: Color = OrtziColors.Bg,
    reveal: Reveal? = null,
) {
    if (parts.isEmpty()) {
        Words(markdown, 0, reveal, surface)
        return
    }
    val acts = LocalMessageActs.current
    val places = remember { Places() }
    // A widget that gets higher draws the reply again, so that what he reads over it stays.
    val widgetHeights = parts.filterIsInstance<Part.Widget>().associate {
        it.file.id to acts.widgets.heightOf("${acts.conversationId}\n${it.file.id}\n$itemId").dp
    }
    places.Hold(coming = reveal != null) { room ->
        parts.indices.map { at -> heightOf(parts, at, room) { widgetHeights[it.id] ?: LOWEST.dp } }
    }
    val spans = spansOf(parts)
    val pictures = parts.filterIsInstance<Part.Pictures>().flatMap { it.pictures }
    val show = { file: FileRef ->
        val seen = pictures.filter { it.image != null }
        acts.show(Viewed(acts.conversationId, itemId, seen, seen.indexOf(file)))
    }
    BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
        val room = maxWidth
        places.room = room
        Column {
            parts.forEachIndexed { at, part ->
                // A picture or a file shows when the reveal reaches it, and the words after it then.
                val span = spans[at]
                val reached = reveal == null || if (part is Part.Markdown) {
                    span.from == 0 || reveal.shown > span.from
                } else {
                    reveal.shown >= span.end
                }
                if (reached) key(at) {
                    Box(modifier = places.at(at).padding(top = gapOver(parts, at))) {
                        when (part) {
                            is Part.Markdown -> Words(part.text, span.from, reveal, surface)
                            is Part.Pictures -> if (part.pictures.size > 1) {
                                PictureRow(itemId, part.pictures, room, margin, show)
                            } else {
                                val file = part.pictures[0]
                                Picture(itemId, file, alone(file.image, room)) { show(file) }
                            }
                            is Part.File -> FileChip(itemId, part.file)
                            is Part.Unloaded -> UnloadedChip(part) { acts.load(itemId, part.id) }
                            is Part.Widget -> WidgetPart(itemId, part.file, part.reads)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PictureRow(
    itemId: String,
    pictures: List<FileRef>,
    room: Dp,
    margin: Dp,
    show: (FileRef) -> Unit,
) {
    LazyRow(
        contentPadding = PaddingValues(horizontal = margin),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier
            .layout { measurable, constraints ->
                val side = margin.roundToPx()
                val width = constraints.maxWidth + side * 2
                val placeable = measurable.measure(constraints.copy(minWidth = width, maxWidth = width))
                layout(constraints.maxWidth, placeable.height) { placeable.place(-side, 0) }
            }
            .height(ROW_HEIGHT)
            .testTag("pictures_$itemId"),
    ) {
        itemsIndexed(pictures) { _, file ->
            val width = (ROW_HEIGHT * ratio(file.image ?: PLACE)).coerceIn(SMALLEST, room)
            Picture(itemId, file, DpSize(width, ROW_HEIGHT)) { show(file) }
        }
    }
}

@Composable
private fun Picture(itemId: String, file: FileRef, size: DpSize, onShow: () -> Unit) {
    val image = file.image
    val shape = RoundedCornerShape(OrtziRadii.R3)
    val place = Modifier.size(size).testTag("picture_${file.name}")
    if (image == null) {
        Box(
            modifier = place
                .clip(shape)
                .background(OrtziColors.Sunk)
                .semantics { contentDescription = "${file.name}, loading" },
        )
        return
    }
    PictureIn(
        key = with(LocalDensity.current) { pictureKey(image, size.width.roundToPx(), size.height.roundToPx()) },
        name = file.name,
        shape = shape,
        modifier = place.clip(shape)
            .clickable(onClickLabel = "Open", role = Role.Button, onClick = onShow)
            .offersCopyMessage(),
        // It keeps its place, and the file can be had all the same.
        unread = {
            Box(place.clip(shape).background(OrtziColors.Sunk), contentAlignment = Alignment.Center) {
                FileChip(itemId, file)
            }
        },
    )
}

/** A picture that is not here: one of the web that he has not asked for, or one that did not come. */
@Composable
private fun UnloadedChip(part: Part.Unloaded, onShow: () -> Unit) = Chip(
    icon = R.drawable.ic_image,
    name = part.label,
    small = if (part.loads) null else part.reason ?: "Show",
    busy = part.loads,
    // He decides by the address in it.
    wraps = true,
    onClick = onShow.takeIf { !part.loads },
    clickLabel = "Show",
    modifier = Modifier.testTag("unloaded_${part.label}"),
)

/**
 * A file of a message, his or a bot's: a press opens it in an app of the phone, or saves one that
 * may not open. docs/design.md, "Files and pictures in a message".
 */
@Composable
internal fun FileChip(itemId: String, file: FileRef, modifier: Modifier = Modifier, plays: Boolean = true) {
    // A video or a sound plays in place; one that did not play is a chip again.
    when (playsAs(file).takeIf { plays }) {
        Plays.VIDEO -> return VideoPart(itemId, file, modifier)
        Plays.SOUND -> return SoundPart(itemId, file, modifier)
        null -> {}
    }
    val gone = file.gone
    val tagged = modifier.testTag("file_${file.name}")
    if (gone != null) {
        Chip(icon = R.drawable.ic_file_x, name = file.name, small = gone, gone = true, modifier = tagged)
        return
    }
    val acts = LocalMessageActs.current
    val of = FileOf(acts.conversationId, itemId, file)
    val work = acts.files.workOn(of)
    val busy = work is FileWork.Getting
    val act = if (file.opens) FileAct.OPEN else FileAct.SAVE
    Chip(
        icon = R.drawable.ic_file,
        name = file.name,
        small = wordsOf(work) ?: file.sizeBytes?.let { AttachmentPolicy.formatFileSize(it.toLong()) },
        busy = busy,
        told = work != null,
        onClick = {
            if (busy) acts.files.stop(of) else acts.files.start((work as? FileWork.Failed)?.act ?: act, of)
        },
        clickLabel = if (busy) "Stop" else if (file.opens) "Open" else "Save",
        modifier = tagged,
    ) {
        if (file.opens) {
            IconPlace(work is FileWork.Saved) { saved ->
                OrtziIconButton(
                    resId = if (saved) R.drawable.ic_check else R.drawable.ic_arrow_down_to_line,
                    contentDescription = "Save ${file.name}",
                    onClick = { acts.files.start(FileAct.SAVE, of) },
                    iconSize = 18.dp,
                    tint = if (busy) OrtziColors.Ink4 else OrtziColors.Ink3,
                    enabled = !busy,
                    modifier = Modifier.testTag("save_${file.name}"),
                )
            }
        }
    }
}

/** What came of it. */
internal fun wordsOf(work: FileWork?): String? = when (work) {
    is FileWork.Saved -> work.words
    is FileWork.Failed -> work.reason
    is FileWork.Getting, null -> null
}

/**
 * [small] goes under the name when there is no room beside it. [told]: a screen reader says it.
 * [wraps]: the name is never cut.
 */
@Composable
internal fun Chip(
    @DrawableRes icon: Int,
    name: String,
    small: String?,
    modifier: Modifier = Modifier,
    busy: Boolean = false,
    gone: Boolean = false,
    told: Boolean = false,
    wraps: Boolean = false,
    onClick: (() -> Unit)? = null,
    clickLabel: String? = null,
    end: (@Composable () -> Unit)? = null,
) {
    val ground = if (gone) {
        Modifier.border(1.dp, OrtziColors.Line, CHIP_SHAPE)
    } else {
        Modifier.background(OrtziColors.Sunk)
    }
    val press = if (onClick == null) {
        Modifier.semantics(mergeDescendants = true) {}
    } else {
        Modifier.clickable(onClickLabel = clickLabel, role = Role.Button, onClick = onClick)
    }.offersCopyMessage()
    Row(modifier = modifier.clip(CHIP_SHAPE).then(ground), verticalAlignment = Alignment.CenterVertically) {
        Row(
            modifier = Modifier
                .weight(1f, fill = false)
                .then(press)
                .semantics {
                    if (told) liveRegion = LiveRegionMode.Polite
                    if (busy) stateDescription = "Loading"
                }
                .heightIn(min = CHIP_HEIGHT)
                .padding(start = 16.dp, end = if (end == null) 16.dp else 8.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            Box(modifier = Modifier.size(18.dp), contentAlignment = Alignment.Center) {
                if (busy) {
                    WorkingSpinner(size = 16.dp, indicatorColor = OrtziColors.Ink2, label = null)
                } else {
                    OrtziIcon(resId = icon, contentDescription = null, size = 18.dp, tint = OrtziColors.Ink3)
                }
            }
            FlowRow(
                itemVerticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = name,
                    fontSize = 15.sp,
                    lineHeight = 20.sp,
                    fontWeight = OrtziWeights.Medium,
                    color = if (gone) OrtziColors.Ink3 else OrtziColors.Ink,
                    maxLines = if (wraps) Int.MAX_VALUE else 1,
                    // Its ending says what it is.
                    overflow = if (wraps) TextOverflow.Clip else TextOverflow.MiddleEllipsis,
                )
                if (small != null) {
                    Text(text = small, fontSize = 13.sp, lineHeight = 18.sp, color = OrtziColors.Ink3)
                }
            }
        }
        end?.invoke()
    }
}
