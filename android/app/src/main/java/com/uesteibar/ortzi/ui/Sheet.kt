package com.uesteibar.ortzi.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import com.uesteibar.ortzi.OrtziApp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziRadii

/** Every bottom sheet of the app. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun OrtziSheet(onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val state = (LocalContext.current.applicationContext as? OrtziApp)?.ortziState
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = OrtziColors.Bg,
        scrimColor = OrtziColors.Scrim,
        shape = RoundedCornerShape(topStart = OrtziRadii.R4, topEnd = OrtziRadii.R4),
        dragHandle = { SheetDragHandle() },
    ) {
        Column(
            modifier = if (state == null) {
                Modifier
            } else {
                Modifier
                    .pointerInput(state) {
                        awaitPointerEventScope {
                            while (true) {
                                val event = awaitPointerEvent(PointerEventPass.Initial)
                                if (event.changes.any { it.pressed && !it.previousPressed }) {
                                    state.onUserInput()
                                }
                            }
                        }
                    }
                    .onPreviewKeyEvent {
                        if (it.type == KeyEventType.KeyDown) {
                            state.onUserInput()
                        }
                        false
                    }
            },
            content = content,
        )
    }
}
