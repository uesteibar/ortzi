package com.uesteibar.ortzi.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Archive
import uniffi.ortzi_core.Face
import uniffi.ortzi_core.Pin
import uniffi.ortzi_core.PlaceRef

internal sealed interface RowMenuTarget {
    val conversationId: String
    val title: String
    val face: Face
    val unread: Boolean

    data class Bot(
        val botId: String,
        override val conversationId: String,
        override val title: String,
        override val face: Face,
        override val unread: Boolean,
        val pinned: Boolean,
    ) : RowMenuTarget

    data class Session(
        override val conversationId: String,
        override val title: String,
        override val face: Face,
        override val unread: Boolean,
        val archive: Archive,
        val pin: Pin,
    ) : RowMenuTarget
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun RowMenuSheet(
    target: RowMenuTarget,
    onDismiss: () -> Unit,
    onOpenConversation: (String) -> Unit,
    onToggleUnread: (String, Boolean) -> Unit,
    onTogglePin: (String) -> Unit,
    onSetSessionPinned: (String, Boolean) -> Unit,
    onRename: (String, String) -> Unit,
    onArchive: (String, String) -> Unit,
    onNewSession: (PlaceRef) -> Unit,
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
                .testTag("row_menu_sheet"),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 14.dp, end = 14.dp, top = 2.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                BotFace(face = target.face, size = 24.dp)
                Text(
                    text = target.title,
                    fontSize = 15.sp,
                    lineHeight = 20.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Ink2,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            RowMenuOption(
                iconResId = R.drawable.ic_message_square,
                label = "Open",
                testTag = "menu_open",
                onClick = {
                    onDismiss()
                    onOpenConversation(target.conversationId)
                },
            )

            RowMenuOption(
                iconResId = if (target.unread) R.drawable.ic_eye else R.drawable.ic_circle_dot,
                label = if (target.unread) "Mark read" else "Mark unread",
                testTag = "menu_unread",
                onClick = {
                    onDismiss()
                    onToggleUnread(target.conversationId, target.unread)
                },
            )

            when (target) {
                is RowMenuTarget.Session -> {
                    if (target.pin.allowed) {
                        RowMenuOption(
                            iconResId = R.drawable.ic_pin,
                            label = pinLabel(target.pin.pinned),
                            testTag = "menu_pin",
                            onClick = {
                                onDismiss()
                                onSetSessionPinned(target.conversationId, !target.pin.pinned)
                            },
                        )
                    }
                    RowMenuOption(
                        iconResId = R.drawable.ic_pencil,
                        label = "Rename",
                        testTag = "menu_rename",
                        onClick = {
                            onDismiss()
                            onRename(target.conversationId, target.title)
                        },
                    )
                    val allowed = target.archive.allowed
                    RowMenuOption(
                        iconResId = R.drawable.ic_archive,
                        label = "Archive",
                        enabled = allowed,
                        trailingReason = if (allowed) null else target.archive.reason,
                        testTag = "menu_archive",
                        onClick = {
                            onDismiss()
                            onArchive(target.conversationId, target.title)
                        },
                    )
                }

                is RowMenuTarget.Bot -> {
                    RowMenuOption(
                        iconResId = R.drawable.ic_pin,
                        label = pinLabel(target.pinned),
                        testTag = "menu_pin",
                        onClick = {
                            onDismiss()
                            onTogglePin(target.botId)
                        },
                    )
                    RowMenuOption(
                        iconResId = R.drawable.ic_plus,
                        label = "New session",
                        testTag = "menu_new_session",
                        onClick = {
                            onDismiss()
                            onNewSession(PlaceRef(botId = target.botId, projectId = null))
                        },
                    )
                }
            }
        }
    }
}

private fun pinLabel(pinned: Boolean): String = if (pinned) "Unpin" else "Pin to top"

@Composable
internal fun RenameSessionDialog(
    conversationId: String,
    initialTitle: String,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    var fieldValue by remember(conversationId, initialTitle) {
        mutableStateOf(
            TextFieldValue(
                text = initialTitle,
                selection = TextRange(0, initialTitle.length),
            ),
        )
    }
    var focused by remember { mutableStateOf(false) }
    val focusRequester = remember { FocusRequester() }

    LaunchedEffect(conversationId, initialTitle) {
        focusRequester.requestFocus()
    }

    Dialog(onDismissRequest = onDismiss) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .testTag("rename_dialog"),
            shape = RoundedCornerShape(14.dp),
            color = OrtziColors.Bg,
            border = BorderStroke(1.dp, OrtziColors.Line),
            shadowElevation = 4.dp,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(20.dp),
            ) {
                Text(
                    text = "Rename session",
                    fontSize = 17.sp,
                    lineHeight = 22.sp,
                    fontWeight = OrtziWeights.SemiBold,
                    color = OrtziColors.Ink,
                )
                Spacer(modifier = Modifier.height(14.dp))
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(OrtziColors.Bg)
                        .border(
                            width = 1.dp,
                            color = if (focused) OrtziColors.Ink4 else OrtziColors.Line,
                            shape = RoundedCornerShape(10.dp),
                        )
                        .padding(horizontal = 12.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    BasicTextField(
                        value = fieldValue,
                        onValueChange = { fieldValue = it },
                        singleLine = true,
                        textStyle = OrtziBaseTextStyle.copy(
                            fontSize = 16.sp,
                            lineHeight = 22.sp,
                            color = OrtziColors.Ink,
                        ),
                        cursorBrush = SolidColor(OrtziColors.Ink),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(
                            onDone = { onConfirm(fieldValue.text) },
                        ),
                        modifier = Modifier
                            .fillMaxWidth()
                            .focusRequester(focusRequester)
                            .onFocusChanged { focused = it.isFocused }
                            .testTag("rename_input"),
                    )
                }
                Spacer(modifier = Modifier.height(18.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier
                            .heightIn(min = 48.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .border(1.dp, OrtziColors.Line, RoundedCornerShape(10.dp))
                            .clickable(role = Role.Button, onClick = onDismiss)
                            .padding(horizontal = 16.dp)
                            .testTag("rename_cancel"),
                    ) {
                        Text(
                            text = "Cancel",
                            fontSize = 15.sp,
                            fontWeight = OrtziWeights.Medium,
                            color = OrtziColors.Ink2,
                        )
                    }
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier
                            .heightIn(min = 48.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(OrtziColors.Ink)
                            .clickable(role = Role.Button, onClick = { onConfirm(fieldValue.text) })
                            .padding(horizontal = 18.dp)
                            .testTag("rename_confirm"),
                    ) {
                        Text(
                            text = "Rename",
                            fontSize = 15.sp,
                            fontWeight = OrtziWeights.Medium,
                            color = OrtziColors.Bg,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun RowMenuOption(
    @DrawableRes iconResId: Int,
    label: String,
    testTag: String,
    enabled: Boolean = true,
    trailingReason: String? = null,
    onClick: () -> Unit,
) {
    val contentAlpha = if (enabled) 1f else 0.4f
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(52.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp)
            .testTag(testTag),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        OrtziIcon(
            resId = iconResId,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink,
            modifier = Modifier.alpha(contentAlpha),
        )
        Text(
            text = label,
            fontSize = 16.sp,
            color = OrtziColors.Ink,
            maxLines = 1,
            modifier = Modifier.alpha(contentAlpha),
        )
        if (!trailingReason.isNullOrEmpty()) {
            Spacer(modifier = Modifier.weight(1f))
            Text(
                text = trailingReason,
                fontSize = 14.sp,
                color = OrtziColors.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
