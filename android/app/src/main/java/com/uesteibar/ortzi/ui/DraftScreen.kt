package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.ActiveDraft
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.VoiceTarget
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Composer

@Composable
fun DraftScreen(
    activeDraft: ActiveDraft,
    state: OrtziState,
    onBack: () -> Unit,
    onOpenPlaceSheet: () -> Unit,
    onOpenModelSheet: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val place = activeDraft.draft.place
    val focusRequester = remember { FocusRequester() }

    LaunchedEffect(Unit) {
        focusRequester.requestFocus()
    }

    val composer = remember(activeDraft.modelId, activeDraft.modelName, activeDraft.effort) {
        Composer(
            modelId = activeDraft.modelId,
            modelName = activeDraft.modelName,
            effort = activeDraft.effort,
            turnRunning = false,
        )
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(OrtziColors.Bg)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .testTag("draft_screen"),
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(64.dp)
                    .padding(start = 4.dp, end = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                OrtziIconButton(
                    resId = R.drawable.ic_arrow_left,
                    contentDescription = "Back",
                    onClick = onBack,
                    iconSize = 24.dp,
                    tint = OrtziColors.Ink,
                    modifier = Modifier.testTag("draft_up"),
                )
                Box(
                    modifier = Modifier.padding(start = 2.dp, end = 1.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    BotFace(face = place.face, size = 24.dp)
                }
                Column(
                    modifier = Modifier
                        .heightIn(min = 56.dp)
                        .widthIn(min = 48.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .clickable(role = Role.Button, onClick = onOpenPlaceSheet)
                        .padding(end = 10.dp)
                        .semantics {
                            contentDescription = "New session in ${place.label}. Change the place"
                        }
                        .testTag("draft_place_chip"),
                    verticalArrangement = Arrangement.Center,
                ) {
                    Text(
                        text = "New session",
                        fontSize = 17.sp,
                        lineHeight = 22.sp,
                        fontWeight = OrtziWeights.SemiBold,
                        color = OrtziColors.Ink,
                        maxLines = 1,
                        modifier = Modifier.padding(start = 7.dp),
                    )
                    Row(
                        modifier = Modifier
                            .padding(top = 2.dp)
                            .height(22.dp)
                            .clip(RoundedCornerShape(7.dp))
                            .background(OrtziColors.Sunk)
                            .padding(start = 7.dp, end = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        PathInline(
                            path = place.label,
                            fontSize = 13.sp,
                            color = OrtziColors.Ink2,
                        )
                        Spacer(modifier = Modifier.width(3.dp))
                        OrtziIcon(
                            resId = R.drawable.ic_chevron_down,
                            contentDescription = null,
                            size = 13.dp,
                            tint = OrtziColors.Ink3,
                        )
                    }
                }
            }
            HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
        }

        val placeKey = Formatting.draftPlaceKey(place.botId, place.projectId)
        val pendingSends = state.pendingSendsForDraft(placeKey)

        if (pendingSends.isEmpty()) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(top = 96.dp, start = 24.dp, end = 24.dp),
                contentAlignment = Alignment.TopCenter,
            ) {
                Text(
                    text = "The session starts with your first message.",
                    fontSize = 13.5.sp,
                    lineHeight = 20.sp,
                    color = OrtziColors.Ink3,
                    textAlign = TextAlign.Center,
                )
            }
        } else {
            LazyColumn(
                reverseLayout = true,
                verticalArrangement = Arrangement.Top,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .testTag("draft_transcript_list"),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 24.dp),
            ) {
                items(
                    count = pendingSends.size,
                    key = { idx -> "pending_send_${pendingSends[pendingSends.lastIndex - idx].id}" },
                ) { idx ->
                    val item = pendingSends[pendingSends.lastIndex - idx]
                    PendingSendRow(
                        item = item,
                        onRetry = { state.retryPendingSend(item.id) },
                        onDiscard = { state.discardPendingSend(item.id) },
                    )
                }
            }
        }

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 12.dp, bottom = 6.dp),
        ) {
            val draftVoiceRecording = state.voiceRecording?.takeIf {
                it.target == VoiceTarget.Draft(placeKey)
            }
            val startVoiceRecording = rememberVoiceMicStarter(state = state) {
                state.startVoiceRecordingForDraft(place)
            }
            val pickFiles = rememberFilePickerLauncher(state = state) { uris ->
                state.attachUrisForPlace(place, uris)
            }

            ComposerBox(
                botName = place.botName,
                composer = composer,
                draft = state.draftTextForPlace(place),
                isEditingQueued = false,
                onDraftChange = { state.updateDraftForPlace(place, it) },
                onSubmit = { state.sendDraft() },
                onQueue = {},
                onCancelEdit = {},
                onOpenModelSheet = onOpenModelSheet,
                submitting = state.draftSending,
                focusRequester = focusRequester,
                voiceRecording = draftVoiceRecording,
                onMicClick = startVoiceRecording,
                onVoiceDiscard = { state.discardVoiceRecording() },
                onVoiceSend = { state.sendVoiceRecording() },
                attachments = state.attachedFilesForPlace(place),
                attachmentError = state.attachmentErrorForPlace(place),
                onAttachClick = pickFiles,
                onRemoveAttachment = { id -> state.removeAttachedFileForPlace(place, id) },
            )
        }
    }
}
