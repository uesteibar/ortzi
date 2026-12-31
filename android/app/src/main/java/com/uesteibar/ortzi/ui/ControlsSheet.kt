package com.uesteibar.ortzi.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.progressSemantics
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.ModelSelector
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Approvals
import uniffi.ortzi_core.Confirm
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelOption
import kotlin.math.roundToInt

/** How many of the models that he keeps stand in the sheet; the others are behind "All models". */
private const val SHEET_MODELS = 3

/** The room at the left of a model's name, where the check of the one in use stands. */
private val CHECK_SIZE = 18.dp
private val CHECK_GAP = 12.dp

/** The one sheet behind the composer's name: model, effort and approvals. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ControlsSheet(
    state: OrtziState,
    modelId: String,
    effort: Effort,
    /** Null while the gateway has not said; then the sheet offers nothing to choose. */
    approvals: Approvals?,
    confirm: Confirm?,
    refusal: String?,
    botId: String? = null,
    conversationId: String? = null,
    onDismiss: () -> Unit,
    onSelectModel: (ModelOption) -> Unit,
    onAllModels: () -> Unit,
    onSelectEffort: (Effort) -> Unit,
    onSelectApproval: (uniffi.ortzi_core.Approval) -> Unit,
    onUseModel: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val every = remember(botId, conversationId, state.roster?.revision, state.modelRevision) {
        state.models("", botId, conversationId, all = true)
    }
    val option = ModelSelector.find(every, modelId)
    val listed = every.groups.flatMap { it.models }
    val first = listed.filter { it.kept }.take(SHEET_MODELS).map { it.id }
    // In the core's order, with the one in use also when it is not among the first.
    val shown = listed.filter { it.id in first || it.id == modelId }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = OrtziColors.Bg,
        scrimColor = Color(0x4D141414),
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        dragHandle = { SheetDragHandle() },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(start = 8.dp, end = 8.dp, bottom = 16.dp)
                .testTag("controls_sheet"),
        ) {
            SheetGroupLabel("Model")
            // The sheet covers the composer's grey lines: a refused choice is said here too.
            confirm?.let { ConfirmLine(it.text, onUseModel) }
            refusal?.let {
                Text(
                    text = it,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    modifier = Modifier
                        .padding(start = 14.dp, end = 14.dp, bottom = 4.dp)
                        .testTag("controls_refusal"),
                )
            }
            if (listed.isEmpty()) {
                Text(
                    text = "Loading models…",
                    fontSize = 16.sp,
                    color = OrtziColors.Ink3,
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                )
            }
            shown.forEach { model ->
                ModelRow(model, selected = model.id == modelId, onClick = { onSelectModel(model) })
            }
            AllModelsRow(onAllModels)

            val levels = option?.efforts
            if (levels == null || levels.isNotEmpty()) {
                SheetRule()
                EffortSection(effort, levels.orEmpty(), refusal, onSelectEffort)
            }

            SheetRule()
            ApprovalSection(approvals, onSelectApproval)
        }
    }
}

@Composable
private fun SheetRule() {
    Box(
        modifier = Modifier
            .padding(horizontal = 14.dp, vertical = 8.dp)
            .fillMaxWidth()
            .height(1.dp)
            .background(OrtziColors.Line2),
    )
}

@Composable
private fun ModelRow(model: ModelOption, selected: Boolean, onClick: () -> Unit) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 6.dp)
            .testTag("controls_model_${model.id}"),
    ) {
        Box(modifier = Modifier.padding(end = CHECK_GAP).size(CHECK_SIZE)) {
            if (selected) {
                OrtziIcon(resId = R.drawable.ic_check, contentDescription = null, size = CHECK_SIZE)
            }
        }
        Text(
            text = model.name,
            fontSize = 16.sp,
            lineHeight = 22.sp,
            fontWeight = if (selected) OrtziWeights.MediumStrong else OrtziWeights.Regular,
            color = OrtziColors.Ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun AllModelsRow(onClick: () -> Unit) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 6.dp)
            .testTag("controls_all_models"),
    ) {
        Text(
            text = "All models",
            fontSize = 16.sp,
            lineHeight = 22.sp,
            color = OrtziColors.Ink2,
            modifier = Modifier.padding(start = CHECK_SIZE + CHECK_GAP).weight(1f),
        )
        OrtziIcon(
            resId = R.drawable.ic_chevron_right,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink3,
        )
    }
}

/** The level in use and its slider. [levels] is empty while the models are not listed. */
@Composable
private fun EffortSection(current: Effort, levels: List<Effort>, refusal: String?, onSelect: (Effort) -> Unit) {
    // Where the finger is, or what it left until the core says what is in use.
    var held by remember(current, levels, refusal) { mutableStateOf<Int?>(null) }
    val label = Formatting.effortLabel(held?.let(levels::getOrNull) ?: current)

    Row(
        verticalAlignment = Alignment.Bottom,
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 14.dp, top = 10.dp, end = 14.dp, bottom = 4.dp),
    ) {
        Text(
            text = "Effort",
            fontSize = 13.sp,
            lineHeight = 18.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink3,
            modifier = Modifier.weight(1f).testTag("controls_effort_label"),
        )
        Text(
            text = label,
            fontSize = 15.sp,
            lineHeight = 20.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink,
            modifier = Modifier.testTag("controls_effort_value"),
        )
    }
    if (levels.size > 1) {
        EffortSlider(
            index = held ?: levels.indexOf(current),
            count = levels.size,
            label = label,
            onHold = { held = it },
            onTake = { index ->
                if (levels[index] == current) {
                    held = null
                } else {
                    held = index
                    onSelect(levels[index])
                }
            },
            onLeave = { held = null },
        )
    }
}

/**
 * One stop per level. The knob follows the finger through [onHold]; [onTake] is called once, when
 * it lifts. An [index] under zero is a level that the model does not list: no knob.
 */
@Composable
private fun EffortSlider(
    index: Int,
    count: Int,
    label: String,
    onHold: (Int) -> Unit,
    onTake: (Int) -> Unit,
    onLeave: () -> Unit,
) {
    val hold by rememberUpdatedState(onHold)
    val take by rememberUpdatedState(onTake)
    val leave by rememberUpdatedState(onLeave)
    val inset = 13.dp

    Canvas(
        modifier = Modifier
            .padding(horizontal = 14.dp)
            .fillMaxWidth()
            .height(48.dp)
            .progressSemantics(index.coerceAtLeast(0).toFloat(), 0f..(count - 1).toFloat(), count - 2)
            .semantics {
                contentDescription = "Effort"
                stateDescription = label
                setProgress { target ->
                    take(target.roundToInt().coerceIn(0, count - 1))
                    true
                }
            }
            .testTag("controls_effort_slider")
            .pointerInput(count) {
                detectTapGestures(onTap = { take(stopAt(it.x, size.width.toFloat(), inset.toPx(), count)) })
            }
            .pointerInput(count) {
                var under = 0
                fun follow(x: Float) {
                    under = stopAt(x, size.width.toFloat(), inset.toPx(), count)
                    hold(under)
                }
                detectHorizontalDragGestures(
                    onDragStart = { follow(it.x) },
                    onDragEnd = { take(under) },
                    onDragCancel = { leave() },
                ) { change, _ ->
                    change.consume()
                    follow(change.position.x)
                }
            },
    ) {
        val edge = inset.toPx()
        val step = (size.width - 2 * edge) / (count - 1)
        val middle = size.height / 2
        val track = 10.dp.toPx()
        val corner = CornerRadius(track / 2)
        drawRoundRect(OrtziColors.Sunk2, Offset(0f, middle - track / 2), Size(size.width, track), corner)
        val knob = if (index < 0) null else Offset(edge + index * step, middle)
        if (knob != null) {
            drawRoundRect(OrtziColors.Ink, Offset(0f, middle - track / 2), Size(knob.x, track), corner)
        }
        repeat(count) { drawCircle(OrtziColors.Ink4, 2.dp.toPx(), Offset(edge + it * step, middle)) }
        if (knob != null) {
            drawCircle(Color(0x1F141414), 14.dp.toPx(), knob + Offset(0f, 1.5.dp.toPx()))
            drawCircle(OrtziColors.Bg, edge, knob)
            drawCircle(OrtziColors.Line, edge, knob, style = Stroke(1.dp.toPx()))
        }
    }
}

private fun stopAt(x: Float, width: Float, inset: Float, count: Int): Int =
    ((x - inset) / ((width - 2 * inset) / (count - 1))).roundToInt().coerceIn(0, count - 1)

/** The core's words and rows. Until it has read them there is no control, so nothing reads as Ask. */
@Composable
private fun ApprovalSection(approvals: Approvals?, onSelect: (uniffi.ortzi_core.Approval) -> Unit) {
    SheetGroupLabel(
        approvals?.title ?: "Approvals",
        Modifier.testTag("controls_approval_title"),
    )
    if (approvals == null) {
        ApprovalLine("Not read yet", "controls_approval_unknown")
        return
    }
    Row(
        modifier = Modifier
            .padding(horizontal = 14.dp, vertical = 4.dp)
            .fillMaxWidth()
            .clip(RoundedCornerShape(13.dp))
            .background(OrtziColors.Sunk2)
            .padding(3.dp)
            .selectableGroup(),
    ) {
        approvals.rows.forEach { row ->
            val selected = row.choice == approvals.current
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 48.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(if (selected) OrtziColors.Bg else Color.Transparent)
                    .selectable(
                        selected = selected,
                        enabled = !row.disabled,
                        role = Role.RadioButton,
                        onClick = { onSelect(row.choice) },
                    )
                    .padding(horizontal = 4.dp)
                    .testTag("controls_approval_${row.choice.name.lowercase()}"),
            ) {
                Text(
                    text = row.label,
                    fontSize = 15.sp,
                    lineHeight = 20.sp,
                    fontWeight = if (selected) OrtziWeights.MediumStrong else OrtziWeights.Regular,
                    color = when {
                        row.disabled -> OrtziColors.Ink4
                        selected -> OrtziColors.Ink
                        else -> OrtziColors.Ink2
                    },
                    textAlign = TextAlign.Center,
                )
            }
        }
    }
    // A part that cannot be taken says why, so he reads where to change it.
    val explained = approvals.rows.firstOrNull { it.disabled }
        ?: approvals.rows.firstOrNull { it.choice == approvals.current }
    explained?.let { ApprovalLine(it.detail, "controls_approval_detail") }
}

@Composable
private fun ApprovalLine(text: String, tag: String) {
    Text(
        text = text,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        color = OrtziColors.Ink3,
        modifier = Modifier
            .padding(start = 14.dp, top = 4.dp, end = 14.dp, bottom = 4.dp)
            .testTag(tag),
    )
}
