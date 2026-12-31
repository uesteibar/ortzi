package com.uesteibar.ortzi.ui

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziRadii

/** Every bottom sheet of the app. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun OrtziSheet(onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = OrtziColors.Bg,
        scrimColor = OrtziColors.Scrim,
        shape = RoundedCornerShape(topStart = OrtziRadii.R4, topEnd = OrtziRadii.R4),
        dragHandle = { SheetDragHandle() },
        content = content,
    )
}
