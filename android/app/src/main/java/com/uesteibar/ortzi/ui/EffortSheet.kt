package com.uesteibar.ortzi.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelOption

/**
 * One row for each level that the model in use has, in the core's order.
 * [model] is null while the models are not listed.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EffortSheet(
    modelName: String,
    model: ModelOption?,
    current: Effort,
    onDismiss: () -> Unit,
    onSelect: (Effort) -> Unit,
) {
    // The model in use can change under the sheet, to one with no effort setting.
    if (model != null && model.efforts.isEmpty()) {
        LaunchedEffect(Unit) { onDismiss() }
        return
    }
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = OrtziColors.Bg,
        scrimColor = Color(0x4D141414),
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        dragHandle = { SheetDragHandle() },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(start = 8.dp, end = 8.dp, bottom = 12.dp)
                .testTag("effort_sheet"),
        ) {
            Text(
                text = "Effort · $modelName",
                fontSize = 13.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = 14.dp, end = 14.dp, bottom = 6.dp).testTag("effort_title"),
            )
            if (model == null) {
                Text(
                    text = "Loading models…",
                    fontSize = 15.sp,
                    color = OrtziColors.Ink3,
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 16.dp).testTag("effort_loading"),
                )
            } else {
                Column(modifier = Modifier.verticalScroll(rememberScrollState()).testTag("effort_list")) {
                    model.efforts.forEach { effort ->
                        EffortRow(effort, selected = effort == current, onClick = { onSelect(effort) })
                    }
                }
            }
        }
    }
}

@Composable
private fun EffortRow(effort: Effort, selected: Boolean, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(52.dp)
            .clip(RoundedCornerShape(12.dp))
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 14.dp)
            .testTag("effort_${effort.name.lowercase()}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(modifier = Modifier.width(18.dp), contentAlignment = Alignment.Center) {
            if (selected) {
                OrtziIcon(resId = R.drawable.ic_check, contentDescription = null, size = 18.dp, tint = OrtziColors.Ink)
            }
        }
        Text(text = Formatting.effortLabel(effort), fontSize = 16.sp, color = OrtziColors.Ink, maxLines = 1)
    }
}
