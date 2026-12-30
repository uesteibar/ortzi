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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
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
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelOption

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ModelSheet(
    state: OrtziState,
    currentModelId: String,
    currentEffort: Effort,
    botId: String? = null,
    conversationId: String? = null,
    onDismiss: () -> Unit,
    onSelectModel: (ModelOption) -> Unit,
    onSelectEffort: (Effort) -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by remember { mutableStateOf("") }
    val trimmed = query.trim()
    val modelList = remember(query, currentModelId, botId, conversationId, state.roster?.revision) {
        state.models(query, botId = botId, conversationId = conversationId)
    }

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
            SheetSearchField(
                value = query,
                onValueChange = { query = it },
                placeholder = "Search models",
                inputTestTag = "model_search_input",
                clearTestTag = "model_search_clear",
            )

            LazyColumn(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp)
                    .testTag("model_list"),
                contentPadding = PaddingValues(bottom = 8.dp),
            ) {
                if (trimmed.isEmpty()) {
                    if (modelList.recent.isNotEmpty()) {
                        item(key = "h_recent") {
                            SheetGroupLabel("Recent")
                        }
                        items(
                            items = modelList.recent,
                            key = { "rec_${it.id}" },
                        ) { model ->
                            ModelOptionRow(
                                model = model,
                                showProvider = true,
                                selected = model.id == currentModelId,
                                highlighted = false,
                                testTag = "model_recent_${model.id}",
                                onClick = { onSelectModel(model) },
                            )
                        }
                    }

                    modelList.groups.forEach { group ->
                        item(key = "g_${group.provider}") {
                            SheetGroupLabel(group.provider)
                        }
                        items(
                            items = group.models,
                            key = { "opt_${it.id}" },
                        ) { model ->
                            ModelOptionRow(
                                model = model,
                                showProvider = false,
                                selected = model.id == currentModelId,
                                highlighted = false,
                                testTag = "model_opt_${model.id}",
                                onClick = { onSelectModel(model) },
                            )
                        }
                    }
                } else if (modelList.matches.isEmpty()) {
                    item(key = "no_match") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 28.dp)
                                .testTag("model_no_match"),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "No model matches “$trimmed”",
                                fontSize = 15.sp,
                                color = OrtziColors.Ink3,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                } else {
                    itemsIndexed(
                        items = modelList.matches,
                        key = { _, it -> "match_${it.id}" },
                    ) { index, model ->
                        ModelOptionRow(
                            model = model,
                            showProvider = true,
                            selected = model.id == currentModelId,
                            highlighted = index == 0,
                            testTag = "model_match_${model.id}",
                            onClick = { onSelectModel(model) },
                        )
                    }
                }
            }

            HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 22.dp, end = 12.dp, top = 8.dp, bottom = 14.dp)
                    .testTag("effort_footer"),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (!Formatting.isStandardEffort(currentEffort)) {
                    Text(
                        text = "Current: ${Formatting.effortLabel(currentEffort)}",
                        fontSize = 13.sp,
                        fontWeight = OrtziWeights.MediumStrong,
                        color = OrtziColors.Ink2,
                        modifier = Modifier.testTag("effort_other_current"),
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Text(
                        text = "Effort",
                        fontSize = 13.sp,
                        fontWeight = OrtziWeights.MediumStrong,
                        color = OrtziColors.Ink3,
                    )

                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(14.dp))
                            .background(OrtziColors.Sunk)
                            .padding(3.dp),
                        horizontalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        val efforts = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH)
                        efforts.forEach { effort ->
                            val isSelected = effort == currentEffort
                            val shape = RoundedCornerShape(11.dp)
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier
                                    .weight(1f)
                                    .height(48.dp)
                                    .clip(shape)
                                    .then(
                                        if (isSelected) {
                                            Modifier
                                                .background(OrtziColors.Bg)
                                                .border(1.dp, OrtziColors.Line, shape)
                                        } else {
                                            Modifier
                                        },
                                    )
                                    .clickable(role = Role.RadioButton) {
                                        onSelectEffort(effort)
                                    }
                                    .semantics { selected = isSelected }
                                    .testTag("effort_${effort.name.lowercase()}"),
                            ) {
                                Text(
                                    text = Formatting.effortLabel(effort),
                                    fontSize = 15.sp,
                                    fontWeight = if (isSelected) OrtziWeights.MediumStrong else OrtziWeights.Regular,
                                    color = if (isSelected) OrtziColors.Ink else OrtziColors.Ink2,
                                    maxLines = 1,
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
private fun ModelOptionRow(
    model: ModelOption,
    showProvider: Boolean,
    selected: Boolean,
    highlighted: Boolean,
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
        Text(
            text = model.name,
            fontSize = 16.sp,
            color = OrtziColors.Ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (showProvider) {
            Text(
                text = model.provider,
                fontSize = 14.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
            )
        }
        Box(
            modifier = Modifier.width(18.dp),
            contentAlignment = Alignment.Center,
        ) {
            if (selected) {
                OrtziIcon(
                    resId = R.drawable.ic_check,
                    contentDescription = "Selected",
                    size = 18.dp,
                    tint = OrtziColors.Ink,
                )
            }
        }
    }
}
