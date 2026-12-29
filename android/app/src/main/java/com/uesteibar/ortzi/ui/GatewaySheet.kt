package com.uesteibar.ortzi.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.SessionMode
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GatewaySheet(
    mode: SessionMode,
    onDismiss: () -> Unit,
    onDisconnect: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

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
                .navigationBarsPadding()
                .padding(start = 8.dp, end = 8.dp, bottom = 24.dp)
                .testTag("gateway_sheet"),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 14.dp, end = 14.dp, top = 2.dp, bottom = 12.dp),
            ) {
                when (mode) {
                    is SessionMode.Gateway -> {
                        Text(
                            text = "Gateway",
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            fontWeight = OrtziWeights.MediumStrong,
                            color = OrtziColors.Ink3,
                        )
                        Spacer(modifier = Modifier.height(3.dp))
                        Text(
                            text = mode.address,
                            fontSize = 15.5.sp,
                            lineHeight = 21.sp,
                            color = OrtziColors.Ink,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.testTag("gateway_sheet_address"),
                        )
                    }

                    SessionMode.Demo -> {
                        Text(
                            text = "Demo",
                            fontSize = 15.5.sp,
                            lineHeight = 21.sp,
                            fontWeight = OrtziWeights.MediumStrong,
                            color = OrtziColors.Ink2,
                            modifier = Modifier.testTag("gateway_sheet_demo"),
                        )
                    }

                    SessionMode.Disconnected -> Unit
                }
            }

            HorizontalDivider(
                modifier = Modifier.padding(horizontal = 14.dp),
                thickness = 1.dp,
                color = OrtziColors.Line2,
            )
            Spacer(modifier = Modifier.height(6.dp))

            val actionLabel = if (mode is SessionMode.Demo) "Leave the demo" else "Disconnect"
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .clickable(
                        role = Role.Button,
                        onClick = {
                            onDismiss()
                            onDisconnect()
                        },
                    )
                    .padding(horizontal = 14.dp)
                    .testTag("gateway_disconnect"),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = actionLabel,
                    fontSize = 16.sp,
                    fontWeight = OrtziWeights.Medium,
                    color = OrtziColors.Ink,
                    maxLines = 1,
                )
            }
        }
    }
}
