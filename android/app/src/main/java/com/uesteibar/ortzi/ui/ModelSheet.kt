package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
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
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelGroup
import uniffi.ortzi_core.ModelOption

/** The model that a composer is on, as the core lists it; null until it is listed. */
@Composable
internal fun rememberModelOption(
    state: OrtziState,
    modelId: String,
    botId: String? = null,
    conversationId: String? = null,
): ModelOption? = remember(modelId, botId, conversationId, state.roster?.revision, state.modelRevision) {
    ModelSelector.find(state.models("", botId, conversationId, all = true), modelId)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ModelSheet(
    state: OrtziState,
    currentModelId: String,
    /** The level that a draft holds; null in a conversation. */
    draftEffort: Effort? = null,
    botId: String? = null,
    conversationId: String? = null,
    onDismiss: () -> Unit,
    onSelectModel: (ModelOption) -> Unit,
    onKeepModel: (modelId: String, kept: Boolean) -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by remember { mutableStateOf("") }
    var editing by remember { mutableStateOf(false) }
    val trimmed = query.trim()
    val revision = state.roster?.revision
    // Every model of the bot: what "Edit list" shows, and whether the list is there yet.
    val every = remember(botId, conversationId, revision, state.modelRevision) {
        state.models("", botId, conversationId, all = true)
    }
    val shown = remember(query, botId, conversationId, revision, state.modelRevision) {
        state.models(query, botId, conversationId)
    }
    val listState = rememberLazyListState()
    LaunchedEffect(editing, trimmed) { listState.scrollToItem(0) }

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
                .fillMaxHeight(0.70f)
                .navigationBarsPadding()
                .imePadding()
                .testTag("model_sheet"),
        ) {
            Row(modifier = Modifier.fillMaxWidth().padding(end = 8.dp)) {
                Box(modifier = Modifier.weight(1f)) {
                    SheetSearchField(
                        value = query,
                        onValueChange = { query = it },
                        placeholder = "Search models",
                        inputTestTag = "model_search_input",
                        clearTestTag = "model_search_clear",
                    )
                }
                QuietButton(
                    label = if (editing) "Done" else "Edit list",
                    onClick = {
                        editing = !editing
                        query = ""
                    },
                    horizontalPadding = 8.dp,
                    modifier = Modifier.testTag(if (editing) "model_edit_done" else "model_edit_list"),
                )
            }

            LazyColumn(
                state = listState,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp)
                    .testTag("model_list"),
                contentPadding = PaddingValues(bottom = 8.dp),
            ) {
                val row: @Composable (ModelOption, Boolean, Boolean) -> Unit = { model, showProvider, first ->
                    if (editing) {
                        EditRow(model, showProvider, onKeep = { kept -> onKeepModel(model.id, kept) })
                    } else {
                        ModelRow(
                            model = model,
                            showProvider = showProvider,
                            selected = model.id == currentModelId,
                            highlighted = first,
                            effort = ModelSelector.rowEffort(model, currentModelId, draftEffort),
                            testTag = if (showProvider) "model_match_${model.id}" else "model_opt_${model.id}",
                            onClick = { onSelectModel(model) },
                        )
                    }
                }
                when {
                    every.groups.isEmpty() -> item(key = "loading") {
                        QuietLine("Loading models…", "model_loading")
                    }
                    trimmed.isNotEmpty() && shown.matches.isEmpty() -> item(key = "no_match") {
                        QuietLine("No model matches “$trimmed”", "model_no_match")
                    }
                    trimmed.isNotEmpty() -> itemsIndexed(
                        items = shown.matches,
                        key = { _, model -> "match_${model.id}" },
                    ) { index, model -> row(model, true, index == 0 && !editing) }
                    editing -> modelGroups(every.groups) { row(it, false, false) }
                    else -> {
                        // The model of a conversation is listed even when he does not keep it.
                        if (shown.groups.none { group -> group.models.any { it.kept } }) {
                            item(key = "empty") { QuietLine("No model is on your list.", "model_empty") }
                        }
                        modelGroups(shown.groups) { row(it, false, false) }
                    }
                }
            }

            state.modelRefusal?.let { reason ->
                Text(
                    text = reason,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 22.dp, vertical = 6.dp)
                        .testTag("model_refusal"),
                )
            }
        }
    }
}

private fun LazyListScope.modelGroups(groups: List<ModelGroup>, row: @Composable (ModelOption) -> Unit) {
    groups.forEach { group ->
        item(key = "g_${group.id}") { SheetGroupLabel(group.provider) }
        items(items = group.models, key = { "opt_${it.id}" }) { row(it) }
    }
}

@Composable
private fun QuietLine(text: String, testTag: String) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 28.dp)
            .testTag(testTag),
        contentAlignment = Alignment.Center,
    ) {
        Text(text = text, fontSize = 15.sp, color = OrtziColors.Ink3, textAlign = TextAlign.Center)
    }
}

@Composable
private fun ModelRow(
    model: ModelOption,
    showProvider: Boolean,
    selected: Boolean,
    highlighted: Boolean,
    effort: Effort?,
    testTag: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(52.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (highlighted) OrtziColors.Sel else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp)
            .semantics { this.selected = selected }
            .testTag(testTag),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(modifier = Modifier.width(18.dp), contentAlignment = Alignment.Center) {
            if (selected) {
                OrtziIcon(
                    resId = R.drawable.ic_check,
                    contentDescription = "Selected",
                    size = 18.dp,
                    tint = OrtziColors.Ink,
                )
            }
        }
        Text(
            text = model.name,
            fontSize = 16.sp,
            color = OrtziColors.Ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        val trailing = if (showProvider) model.provider else effort?.let(Formatting::effortLabel)
        if (trailing != null) {
            Text(text = trailing, fontSize = 14.sp, color = OrtziColors.Ink3, maxLines = 1)
        }
    }
}

@Composable
private fun EditRow(model: ModelOption, showProvider: Boolean, onKeep: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(52.dp)
            .clip(RoundedCornerShape(12.dp))
            .toggleable(value = model.kept, role = Role.Checkbox, onValueChange = onKeep)
            .padding(horizontal = 14.dp)
            .testTag("model_edit_${model.id}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        val box = RoundedCornerShape(5.dp)
        Box(
            modifier = Modifier
                .size(18.dp)
                .clip(box)
                .background(if (model.kept) OrtziColors.Ink else OrtziColors.Bg)
                .border(1.5.dp, if (model.kept) OrtziColors.Ink else OrtziColors.Ink4, box),
            contentAlignment = Alignment.Center,
        ) {
            if (model.kept) {
                OrtziIcon(
                    resId = R.drawable.ic_check,
                    contentDescription = null,
                    size = 14.dp,
                    tint = OrtziColors.Bg,
                )
            }
        }
        Text(
            text = model.name,
            fontSize = 16.sp,
            color = if (model.kept) OrtziColors.Ink else OrtziColors.Ink3,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (showProvider) {
            Text(text = model.provider, fontSize = 14.sp, color = OrtziColors.Ink3, maxLines = 1)
        }
    }
}
