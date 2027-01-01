package com.uesteibar.ortzi.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.ManualUpdateCheckState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.SessionMode
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights

@Composable
fun GatewaySheet(
    mode: SessionMode,
    versionName: String = "",
    selfUpdateEnabled: Boolean = false,
    notificationsOn: Boolean = false,
    lastRecordingLine: String? = null,
    manualCheckState: ManualUpdateCheckState = ManualUpdateCheckState.Idle,
    onOpenNotifications: () -> Unit = {},
    onCheckForUpdates: () -> Unit = {},
    onOpenWhatsNew: () -> Unit = {},
    onDismiss: () -> Unit,
    onDisconnect: () -> Unit,
) {
    OrtziSheet(onDismiss) {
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

                    SessionMode.Restoring, SessionMode.Disconnected -> Unit
                }
                if (versionName.isNotBlank()) {
                    Spacer(modifier = Modifier.height(3.dp))
                    Text(
                        text = "Ortzi $versionName",
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (lastRecordingLine != null) {
                    Spacer(modifier = Modifier.height(3.dp))
                    Text(
                        text = lastRecordingLine,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        modifier = Modifier.testTag("settings_last_recording"),
                    )
                }
            }

            HorizontalDivider(
                modifier = Modifier.padding(horizontal = 14.dp),
                thickness = 1.dp,
                color = OrtziColors.Line2,
            )
            Spacer(modifier = Modifier.height(6.dp))

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .clickable(role = Role.Button, onClick = onOpenNotifications)
                    .padding(horizontal = 14.dp)
                    .testTag("settings_notifications"),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Notifications",
                    fontSize = 16.sp,
                    fontWeight = OrtziWeights.Medium,
                    color = OrtziColors.Ink,
                    maxLines = 1,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = if (notificationsOn) "On" else "Off",
                    fontSize = 14.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                    modifier = Modifier.testTag("settings_notifications_value"),
                )
                Spacer(modifier = Modifier.width(2.dp))
                OrtziIcon(
                    resId = R.drawable.ic_chevron_right,
                    contentDescription = null,
                    size = 18.dp,
                    tint = OrtziColors.Ink4,
                )
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .clickable(role = Role.Button, onClick = onOpenWhatsNew)
                    .padding(horizontal = 14.dp)
                    .testTag("settings_whats_new"),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "What's new",
                    fontSize = 16.sp,
                    fontWeight = OrtziWeights.Medium,
                    color = OrtziColors.Ink,
                    maxLines = 1,
                )
            }

            if (selfUpdateEnabled) {
                val checking = manualCheckState is ManualUpdateCheckState.Checking
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .clickable(enabled = !checking, role = Role.Button, onClick = onCheckForUpdates)
                        .padding(horizontal = 14.dp)
                        .testTag("settings_check_updates"),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 52.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = "Check for updates",
                            fontSize = 16.sp,
                            fontWeight = OrtziWeights.Medium,
                            color = if (checking) OrtziColors.Ink3 else OrtziColors.Ink,
                            maxLines = 1,
                            modifier = Modifier.weight(1f),
                        )
                        when (manualCheckState) {
                            ManualUpdateCheckState.Checking -> Text(
                                text = "Checking…",
                                fontSize = 13.5.sp,
                                color = OrtziColors.Ink3,
                                maxLines = 1,
                            )

                            ManualUpdateCheckState.UpToDate -> Text(
                                text = "Up to date",
                                fontSize = 13.5.sp,
                                color = OrtziColors.Ink3,
                                maxLines = 1,
                                modifier = Modifier.testTag("settings_up_to_date"),
                            )

                            else -> Unit
                        }
                    }
                    if (manualCheckState is ManualUpdateCheckState.Failed) {
                        Text(
                            text = manualCheckState.reason,
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Bad,
                            modifier = Modifier
                                .padding(bottom = 10.dp)
                                .testTag("settings_check_error"),
                        )
                    }
                }
            }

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
