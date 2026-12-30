package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.AttachmentPolicy
import com.uesteibar.ortzi.AvailableUpdate
import com.uesteibar.ortzi.ChangelogRelease
import com.uesteibar.ortzi.UpdateDownloadState
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun UpdateSheet(
    update: AvailableUpdate,
    downloadState: UpdateDownloadState,
    canInstallPackages: Boolean,
    onUpdateClick: () -> Unit,
    onLaterClick: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val isDownloading = downloadState is UpdateDownloadState.Downloading
    val isReadyToInstall = downloadState is UpdateDownloadState.ReadyToInstall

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
                .padding(bottom = 18.dp)
                .testTag("update_sheet"),
        ) {
            Text(
                text = "Update available · ${update.version}",
                fontSize = 18.sp,
                lineHeight = 24.sp,
                fontWeight = OrtziWeights.SemiBold,
                color = OrtziColors.Ink,
                modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 12.dp),
            )
            HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)

            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 360.dp)
                    .testTag("update_notes_list"),
                contentPadding = PaddingValues(horizontal = 20.dp, vertical = 14.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (update.notes.isEmpty()) {
                    item(key = "no_notes") {
                        Text(
                            text = "Version ${update.version} is ready to install.",
                            fontSize = 15.sp,
                            lineHeight = 22.sp,
                            color = OrtziColors.Ink2,
                        )
                    }
                } else {
                    items(items = update.notes, key = { it.version }) { release ->
                        ChangelogReleaseBlock(release = release)
                    }
                }
            }

            if (!canInstallPackages) {
                Text(
                    text = "The first time, Android will ask you to allow installs from Ortzi.",
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 6.dp)
                        .testTag("update_install_permission_note"),
                )
            }

            when (downloadState) {
                is UpdateDownloadState.Downloading -> {
                    val fraction = if (downloadState.totalBytes > 0L) {
                        (downloadState.downloadedBytes.toFloat() / downloadState.totalBytes.toFloat())
                            .coerceIn(0f, 1f)
                    } else {
                        null
                    }
                    val progressLabel = if (downloadState.totalBytes > 0L && fraction != null) {
                        "Downloading… ${(fraction * 100f).toInt()}% (${AttachmentPolicy.formatFileSize(downloadState.downloadedBytes)} / ${AttachmentPolicy.formatFileSize(downloadState.totalBytes)})"
                    } else {
                        "Downloading… ${AttachmentPolicy.formatFileSize(downloadState.downloadedBytes)}"
                    }
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 8.dp)
                            .testTag("update_progress"),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = progressLabel,
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink2,
                        )
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(4.dp)
                                .clip(RoundedCornerShape(2.dp))
                                .background(OrtziColors.Sunk2),
                        ) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth(fraction ?: 0.35f)
                                    .height(4.dp)
                                    .clip(RoundedCornerShape(2.dp))
                                    .background(OrtziColors.Ink),
                            )
                        }
                    }
                }

                is UpdateDownloadState.Failed -> {
                    Text(
                        text = downloadState.reason,
                        fontSize = 13.5.sp,
                        lineHeight = 19.sp,
                        color = OrtziColors.Bad,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 8.dp)
                            .testTag("update_error"),
                    )
                }

                is UpdateDownloadState.ReadyToInstall -> {
                    if (downloadState.awaitingPermission) {
                        Text(
                            text = "Allow installs from Ortzi in system settings, then tap Install.",
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink2,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 20.dp, vertical = 6.dp)
                                .testTag("update_awaiting_permission"),
                        )
                    }
                }

                UpdateDownloadState.Idle -> Unit
            }

            HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, top = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .height(48.dp)
                        .widthIn(min = 72.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .clickable(enabled = !isDownloading, role = Role.Button, onClick = onLaterClick)
                        .padding(horizontal = 16.dp)
                        .testTag("update_later"),
                ) {
                    Text(
                        text = "Later",
                        fontSize = 15.sp,
                        fontWeight = OrtziWeights.MediumStrong,
                        color = if (isDownloading) OrtziColors.Ink4 else OrtziColors.Ink2,
                        maxLines = 1,
                    )
                }
                val primaryLabel = when {
                    isDownloading -> "Downloading…"
                    isReadyToInstall -> "Install"
                    else -> "Update"
                }
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(if (isDownloading) OrtziColors.Sunk2 else OrtziColors.Ink)
                        .clickable(enabled = !isDownloading, role = Role.Button, onClick = onUpdateClick)
                        .padding(horizontal = 16.dp)
                        .testTag("update_install"),
                ) {
                    Text(
                        text = primaryLabel,
                        fontSize = 15.sp,
                        fontWeight = OrtziWeights.MediumStrong,
                        color = if (isDownloading) OrtziColors.Ink3 else OrtziColors.Bg,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WhatsNewSheet(
    releases: List<ChangelogRelease>,
    onDismiss: () -> Unit,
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
                .padding(bottom = 18.dp)
                .testTag("whats_new_sheet"),
        ) {
            Text(
                text = "What's new",
                fontSize = 18.sp,
                lineHeight = 24.sp,
                fontWeight = OrtziWeights.SemiBold,
                color = OrtziColors.Ink,
                modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 12.dp),
            )
            HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)

            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 420.dp)
                    .testTag("whats_new_list"),
                contentPadding = PaddingValues(horizontal = 20.dp, vertical = 14.dp),
                verticalArrangement = Arrangement.spacedBy(18.dp),
            ) {
                if (releases.isEmpty()) {
                    item(key = "empty") {
                        Text(
                            text = "No release notes available.",
                            fontSize = 15.sp,
                            color = OrtziColors.Ink3,
                        )
                    }
                } else {
                    items(items = releases, key = { it.version }) { release ->
                        ChangelogReleaseBlock(release = release)
                    }
                }
            }

            HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, top = 12.dp)
                    .height(48.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(OrtziColors.Ink)
                    .clickable(role = Role.Button, onClick = onDismiss)
                    .testTag("whats_new_done"),
            ) {
                Text(
                    text = "Done",
                    fontSize = 15.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Bg,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun ChangelogReleaseBlock(release: ChangelogRelease) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .testTag("changelog_release_${release.version}"),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = release.version,
                fontSize = 15.sp,
                lineHeight = 20.sp,
                fontWeight = OrtziWeights.SemiBold,
                color = OrtziColors.Ink,
            )
            if (release.date.isNotBlank()) {
                Text(
                    text = release.date,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                )
            }
        }
        release.changes.forEach { change ->
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = change.title,
                    fontSize = 15.sp,
                    lineHeight = 21.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Ink,
                )
                if (change.text.isNotBlank()) {
                    Text(
                        text = change.text,
                        fontSize = 14.sp,
                        lineHeight = 20.sp,
                        color = OrtziColors.Ink2,
                    )
                }
            }
        }
        Spacer(modifier = Modifier.height(2.dp))
    }
}
