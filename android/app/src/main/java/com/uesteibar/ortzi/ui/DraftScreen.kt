package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.ActiveDraft
import com.uesteibar.ortzi.DraftPlacePolicy
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.VoiceTarget
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.ProjectRow

private enum class DraftPickerSheet {
    BOTS,
    PROJECTS,
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DraftScreen(
    activeDraft: ActiveDraft,
    state: OrtziState,
    onBack: () -> Unit,
    onChangePlace: (PlaceRef) -> Unit,
    onOpenModelSheet: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val place = activeDraft.draft.place
    val rosterBots = state.roster?.bots.orEmpty()
    val currentBot = rosterBots.firstOrNull { it.id == place.botId }
    val projectName: String? = remember(place.botId, place.projectId, place.label, currentBot) {
        if (place.projectId == null) {
            null
        } else {
            currentBot?.projects?.firstOrNull { it.id == place.projectId }?.name
                ?: Formatting.splitPath(place.label).getOrNull(1)
        }
    }
    var openSheet by remember { mutableStateOf<DraftPickerSheet?>(null) }
    val focusRequester = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current

    LaunchedEffect(Unit) {
        focusRequester.requestFocus()
    }

    val approvals = activeDraft.approvals
    val composer = remember(activeDraft.modelId, activeDraft.modelName, activeDraft.effort, approvals) {
        Composer(
            modelId = activeDraft.modelId,
            modelName = activeDraft.modelName,
            effort = activeDraft.effort,
            turnRunning = false,
            approvals = approvals,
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
                Text(
                    text = "New session",
                    fontSize = 17.sp,
                    lineHeight = 22.sp,
                    fontWeight = OrtziWeights.SemiBold,
                    color = OrtziColors.Ink,
                    maxLines = 1,
                )
                Spacer(modifier = Modifier.weight(1f))
                ReturnSign(state.roster?.connection)
            }
            HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
        }

        val placeKey = Formatting.draftPlaceKey(place.botId, place.projectId)
        val pendingSends = state.pendingSendsForDraft(placeKey)

        if (pendingSends.isEmpty()) {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 24.dp, vertical = 20.dp),
                verticalArrangement = Arrangement.Center,
            ) {
                FlowRow(
                    modifier = Modifier
                        .fillMaxWidth()
                        .testTag("draft_sentence"),
                    horizontalArrangement = Arrangement.Start,
                    verticalArrangement = Arrangement.spacedBy(0.dp),
                    itemVerticalAlignment = Alignment.CenterVertically,
                ) {
                    SentenceWord("Start")
                    SentenceWord("a")
                    SentenceWord("session")
                    SentenceWord("with")
                    SentenceSelectorWord(
                        label = place.botName,
                        face = place.face,
                        expanded = openSheet == DraftPickerSheet.BOTS,
                        accessibilityLabel = DraftPlacePolicy.botAccessibilityLabel(place.botName),
                        testTag = "draft_bot_selector",
                        onClick = {
                            focusManager.clearFocus()
                            openSheet = DraftPickerSheet.BOTS
                        },
                    )
                    SentenceWord("in", leadingSpace = true)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        SentenceSelectorWord(
                            label = projectName ?: "no project",
                            face = null,
                            expanded = openSheet == DraftPickerSheet.PROJECTS,
                            accessibilityLabel = DraftPlacePolicy.projectAccessibilityLabel(projectName),
                            testTag = "draft_project_selector",
                            onClick = {
                                focusManager.clearFocus()
                                openSheet = DraftPickerSheet.PROJECTS
                            },
                        )
                        Text(
                            text = ".",
                            fontSize = 26.sp,
                            lineHeight = 36.sp,
                            fontWeight = OrtziWeights.Medium,
                            letterSpacing = (-0.01).em,
                            color = OrtziColors.Ink3,
                            modifier = Modifier.padding(start = 1.dp),
                        )
                    }
                }
                Spacer(modifier = Modifier.height(14.dp))
                Text(
                    text = "The session starts with your first message.",
                    fontSize = 14.5.sp,
                    lineHeight = 20.sp,
                    color = OrtziColors.Ink3,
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
                modelOption = rememberModelOption(state, composer.modelId, botId = place.botId),
                modelRefusal = state.modelRefusal,
                draft = state.draftTextForPlace(place),
                isEditingQueued = false,
                onDraftChange = { state.updateDraftForPlace(place, it) },
                onSubmit = { state.sendDraft() },
                onQueue = {},
                onCancelEdit = {},
                onOpenModelSheet = onOpenModelSheet,
                onOpenEffortSheet = { state.openEffortSheet() },
                onOpenApprovalSheet = { state.openApprovalSheet() },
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

    when (openSheet) {
        DraftPickerSheet.BOTS -> {
            DraftBotsSheet(
                bots = rosterBots,
                selectedBotId = place.botId,
                onDismiss = { openSheet = null },
                onSelectBot = { bot ->
                    openSheet = null
                    onChangePlace(DraftPlacePolicy.resolvePlaceForBotChange(projectName, bot))
                },
            )
        }

        DraftPickerSheet.PROJECTS -> {
            val named = currentBot?.let { DraftPlacePolicy.namedProjects(it) }.orEmpty()
            DraftProjectsSheet(
                botName = place.botName,
                projects = named,
                selectedProjectId = place.projectId,
                onDismiss = { openSheet = null },
                onSelectProject = { projectId ->
                    openSheet = null
                    onChangePlace(PlaceRef(botId = place.botId, projectId = projectId))
                },
            )
        }

        null -> Unit
    }
}

@Composable
private fun SentenceWord(
    text: String,
    leadingSpace: Boolean = false,
) {
    Text(
        text = text,
        fontSize = 26.sp,
        lineHeight = 36.sp,
        fontWeight = OrtziWeights.Medium,
        letterSpacing = (-0.01).em,
        color = OrtziColors.Ink3,
        modifier = Modifier.padding(
            start = if (leadingSpace) 6.dp else 0.dp,
            end = 7.dp,
        ),
    )
}

@Composable
private fun SentenceSelectorWord(
    label: String,
    face: Face?,
    expanded: Boolean,
    accessibilityLabel: String,
    testTag: String,
    onClick: () -> Unit,
) {
    val underlineColor = OrtziColors.Ink4
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(10.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = accessibilityLabel }
            .testTag(testTag),
    ) {
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(8.dp))
                .background(if (expanded) OrtziColors.Sel else Color.Transparent)
                .drawBehind {
                    if (!expanded) {
                        val stroke = 1.5.dp.toPx()
                        val y = size.height - stroke / 2f
                        drawLine(
                            color = underlineColor,
                            start = Offset(6.dp.toPx(), y),
                            end = Offset(size.width - 6.dp.toPx(), y),
                            strokeWidth = stroke,
                        )
                    }
                }
                .padding(horizontal = 6.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (face != null) {
                BotFace(face = face, size = 20.dp)
                Spacer(modifier = Modifier.width(7.dp))
            }
            Text(
                text = label,
                fontSize = 26.sp,
                lineHeight = 34.sp,
                fontWeight = OrtziWeights.Medium,
                letterSpacing = (-0.01).em,
                color = OrtziColors.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.width(4.dp))
            OrtziIcon(
                resId = R.drawable.ic_chevron_down,
                contentDescription = null,
                size = 15.dp,
                tint = OrtziColors.Ink3,
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DraftBotsSheet(
    bots: List<BotRow>,
    selectedBotId: String,
    onDismiss: () -> Unit,
    onSelectBot: (BotRow) -> Unit,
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
                .padding(horizontal = 8.dp)
                .testTag("draft_bots_sheet"),
        ) {
            SheetGroupLabel("Bots")
            LazyColumn(
                modifier = Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(top = 2.dp, bottom = 18.dp),
            ) {
                items(items = bots, key = { it.id }) { bot ->
                    val isSelected = bot.id == selectedBotId
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(52.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .clickable(role = Role.RadioButton) { onSelectBot(bot) }
                            .padding(horizontal = 14.dp)
                            .semantics { selected = isSelected }
                            .testTag("draft_bot_option_${bot.id}"),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        BotFace(face = bot.face, size = 22.dp)
                        Text(
                            text = bot.name,
                            fontSize = 16.sp,
                            color = OrtziColors.Ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = DraftPlacePolicy.projectCountLabel(
                                DraftPlacePolicy.namedProjects(bot).size,
                            ),
                            fontSize = 13.5.sp,
                            color = OrtziColors.Ink3,
                            maxLines = 1,
                        )
                        Box(
                            modifier = Modifier.width(18.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (isSelected) {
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
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DraftProjectsSheet(
    botName: String,
    projects: List<ProjectRow>,
    selectedProjectId: String?,
    onDismiss: () -> Unit,
    onSelectProject: (String?) -> Unit,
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
                .padding(horizontal = 8.dp)
                .testTag("draft_projects_sheet"),
        ) {
            SheetGroupLabel("Projects of $botName")
            LazyColumn(
                modifier = Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(top = 2.dp, bottom = 18.dp),
            ) {
                items(items = projects, key = { it.id ?: it.name }) { project ->
                    val projectId = project.id ?: return@items
                    val isSelected = projectId == selectedProjectId
                    DraftProjectRow(
                        label = project.name,
                        selected = isSelected,
                        testTag = "draft_project_option_$projectId",
                        onClick = { onSelectProject(projectId) },
                    )
                }
                item(key = "no_project") {
                    DraftProjectRow(
                        label = "No project",
                        selected = selectedProjectId == null,
                        testTag = "draft_project_option_none",
                        onClick = { onSelectProject(null) },
                    )
                }
            }
        }
    }
}

@Composable
private fun DraftProjectRow(
    label: String,
    selected: Boolean,
    testTag: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(52.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 14.dp)
            .semantics { this.selected = selected }
            .testTag(testTag),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = label,
            fontSize = 16.sp,
            color = OrtziColors.Ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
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
