package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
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
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.TextUnit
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

/** A `-` or `/` that does not end the name: a line of the name can break after it. */
private val BREAK_AFTER = Regex("[-/](?!$)")
private const val BREAK_MARK = "\u200B"

/**
 * A model's name, whole, on as many lines as it needs. Android keeps a hyphenated name together and
 * breaks it inside a word, so the drawn text holds zero-width break marks. Its semantics, which
 * TalkBack reads, hold the plain [name].
 */
@Composable
internal fun ModelName(
    name: String,
    color: Color,
    modifier: Modifier = Modifier,
    lineHeight: TextUnit = 21.sp,
    fontWeight: FontWeight? = null,
) {
    Text(
        text = name.replace(BREAK_AFTER, "$0$BREAK_MARK"),
        fontSize = 16.sp,
        lineHeight = lineHeight,
        fontWeight = fontWeight,
        color = color,
        modifier = modifier.semantics { text = AnnotatedString(name) },
    )
}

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

    OrtziSheet(onDismiss) {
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
                val searching = trimmed.isNotEmpty()
                // The first result, which the keyboard's search key would take.
                val first = shown.groups.firstOrNull()?.models?.firstOrNull()?.id
                val row: @Composable (ModelOption) -> Unit = { model ->
                    if (editing) {
                        EditRow(model, onKeep = { kept -> onKeepModel(model.id, kept) })
                    } else {
                        ModelRow(
                            model = model,
                            selected = model.id == currentModelId,
                            highlighted = searching && model.id == first,
                            effort = ModelSelector.rowEffort(model, currentModelId, draftEffort),
                            testTag = if (searching) "model_match_${model.id}" else "model_opt_${model.id}",
                            onClick = { onSelectModel(model) },
                        )
                    }
                }
                when {
                    every.groups.isEmpty() -> item(key = "loading") {
                        QuietLine("Loading models…", "model_loading")
                    }
                    searching && shown.groups.isEmpty() -> item(key = "no_match") {
                        QuietLine("No model matches “$trimmed”", "model_no_match")
                    }
                    searching -> modelGroups(shown.groups, row)
                    editing -> modelGroups(every.groups, row)
                    else -> {
                        // The model of a conversation is listed even when he does not keep it.
                        if (shown.groups.none { group -> group.models.any { it.kept } }) {
                            item(key = "empty") { QuietLine("No model is on your list.", "model_empty") }
                        }
                        modelGroups(shown.groups, row)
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

/** Each provider's heading stays at the top while its models scroll under it. */
private fun LazyListScope.modelGroups(groups: List<ModelGroup>, row: @Composable (ModelOption) -> Unit) {
    groups.forEach { group ->
        stickyHeader(key = "g_${group.id}") {
            SheetGroupLabel(
                group.provider,
                Modifier.background(OrtziColors.Bg).testTag("model_group_${group.id}"),
            )
        }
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
    selected: Boolean,
    highlighted: Boolean,
    effort: Effort?,
    testTag: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (highlighted) OrtziColors.Sel else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp)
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
        ModelName(model.name, color = OrtziColors.Ink, modifier = Modifier.weight(1f))
        effort?.let {
            Text(text = Formatting.effortLabel(it), fontSize = 14.sp, color = OrtziColors.Ink3, maxLines = 1)
        }
    }
}

@Composable
private fun EditRow(model: ModelOption, onKeep: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clip(RoundedCornerShape(12.dp))
            .toggleable(value = model.kept, role = Role.Checkbox, onValueChange = onKeep)
            .padding(horizontal = 14.dp, vertical = 8.dp)
            .testTag("model_edit_${model.id}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        CheckBox(model.kept)
        ModelName(
            model.name,
            color = if (model.kept) OrtziColors.Ink else OrtziColors.Ink3,
            modifier = Modifier.weight(1f),
        )
    }
}
