package com.uesteibar.ortzi.ui

import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.PushAvailability
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziRadii
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.BotPushSetting
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.PushSwitch

private const val FOOT_NOTE =
    "Bot chat: replies, approvals and questions in its own chat. " +
        "Sessions: approvals and questions in its other sessions. The same on every device."

private val ColumnWidth = 72.dp

@Composable
fun NotificationsSheet(
    state: OrtziState,
    onDismiss: () -> Unit,
    onOpenAndroidSettings: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    val availability = state.effectivePushAvailability
    val permitted = state.notificationsPermitted
    val onThisPhone = state.pushOnThisPhone
    val settings = state.pushSettings
    val loading = state.pushLoading
    val statusLine = state.pushStatusLine

    var addressDraft by remember(state.displayPushAddress) {
        mutableStateOf(state.displayPushAddress)
    }
    val addressDirty = addressDraft.trim() != state.displayPushAddress.trim()

    LaunchedEffect(Unit) {
        state.refreshPushEnvironment()
        state.refreshPushSettings()
    }

    val openSettings = onOpenAndroidSettings ?: {
        val intent = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).apply {
            putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        try {
            context.startActivity(intent)
        } catch (_: Throwable) {
        }
    }

    OrtziSheet(onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .imePadding()
                .testTag("notifications_sheet"),
        ) {
            Text(
                text = "Notifications",
                fontSize = 17.sp,
                lineHeight = 22.sp,
                fontWeight = OrtziWeights.SemiBold,
                color = OrtziColors.Ink,
                modifier = Modifier.padding(start = 22.dp, end = 22.dp, bottom = 4.dp),
            )

            Column(
                modifier = Modifier
                    .weight(1f, fill = false)
                    .verticalScroll(rememberScrollState())
                    .padding(start = 8.dp, end = 8.dp, bottom = 24.dp),
            ) {
                Spacer(modifier = Modifier.height(4.dp))

                HereSection(
                    availability = availability,
                    permitted = permitted,
                    onThisPhone = onThisPhone,
                    onToggle = { state.togglePushOnThisPhone(it) },
                    onOpenAndroidSettings = openSettings,
                )

                HorizontalDivider(
                    modifier = Modifier.padding(horizontal = 14.dp),
                    thickness = 1.dp,
                    color = OrtziColors.Line2,
                )

                BotsHeader()

                val bots = settings?.bots.orEmpty()
                val settingsError = settings?.error
                when {
                    bots.isNotEmpty() -> {
                        bots.forEach { bot ->
                            BotSettingRow(
                                bot = bot,
                                onToggle = { switch, next ->
                                    state.toggleBotPushSetting(bot.botId, switch, next)
                                },
                            )
                        }
                    }

                    loading -> {
                        Text(
                            text = "Loading…",
                            fontSize = 14.sp,
                            lineHeight = 20.sp,
                            color = OrtziColors.Ink3,
                            modifier = Modifier
                                .padding(horizontal = 14.dp, vertical = 14.dp)
                                .testTag("notifications_loading"),
                        )
                    }

                    settingsError != null -> {
                        Text(
                            text = settingsError,
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink3,
                            modifier = Modifier
                                .padding(horizontal = 14.dp, vertical = 10.dp)
                                .testTag("notifications_settings_error"),
                        )
                    }

                    else -> {
                        Text(
                            text = "Enter a push address below to load bot switches.",
                            fontSize = 13.sp,
                            lineHeight = 18.sp,
                            color = OrtziColors.Ink3,
                            modifier = Modifier
                                .padding(horizontal = 14.dp, vertical = 10.dp)
                                .testTag("notifications_no_address_hint"),
                        )
                    }
                }

                Text(
                    text = FOOT_NOTE,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 10.dp, bottom = 4.dp),
                )

                Text(
                    text = "Push address",
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Ink3,
                    modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 16.dp),
                )

                PushAddressField(
                    value = addressDraft,
                    dirty = addressDirty,
                    onValueChange = { addressDraft = it },
                    onSave = {
                        focusManager.clearFocus()
                        state.updatePushAddress(addressDraft)
                    },
                )

                if (!statusLine.isNullOrBlank()) {
                    Text(
                        text = statusLine,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        color = OrtziColors.Ink3,
                        modifier = Modifier
                            .padding(start = 14.dp, end = 14.dp, top = 6.dp)
                            .testTag("notifications_status_line"),
                    )
                }
            }
        }
    }
}

@Composable
private fun HereSection(
    availability: PushAvailability,
    permitted: Boolean,
    onThisPhone: Boolean,
    onToggle: (Boolean) -> Unit,
    onOpenAndroidSettings: () -> Unit,
) {
    when {
        availability == PushAvailability.NOT_BUILT_IN -> {
            StaticHereRow()
            Text(
                text = "This build of Ortzi has no push configuration.",
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier
                    .padding(start = 14.dp, end = 14.dp, bottom = 10.dp)
                    .testTag("notifications_not_built_in"),
            )
        }

        availability == PushAvailability.NO_PLAY_SERVICES -> {
            StaticHereRow()
            Text(
                text = "Push notifications need Google Play services on this phone.",
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink2,
                modifier = Modifier
                    .padding(start = 14.dp, end = 14.dp, bottom = 10.dp)
                    .testTag("notifications_no_play_services"),
            )
        }

        !permitted -> {
            StaticHereRow()
            Text(
                text = "Android blocks Ortzi's notifications. Turn them on in Android's settings.",
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink2,
                modifier = Modifier
                    .padding(start = 14.dp, end = 14.dp, bottom = 6.dp)
                    .testTag("notifications_refused_note"),
            )
            OpenAndroidSettingsButton(onClick = onOpenAndroidSettings)
            Spacer(modifier = Modifier.height(6.dp))
        }

        else -> {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 52.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .toggleable(
                        value = onThisPhone,
                        role = Role.Checkbox,
                        onValueChange = onToggle,
                    )
                    .padding(horizontal = 14.dp)
                    .testTag("notifications_on_this_phone"),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "On this phone",
                    fontSize = 16.sp,
                    fontWeight = OrtziWeights.Medium,
                    color = OrtziColors.Ink,
                    modifier = Modifier.weight(1f),
                )
                CheckBox(on = onThisPhone)
            }
            Text(
                text = "When a bot needs you or answers in its chat, and you are not in Ortzi on any device.",
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.padding(start = 14.dp, end = 14.dp, bottom = 10.dp),
            )
        }
    }
}

@Composable
private fun StaticHereRow() {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .padding(horizontal = 14.dp)
            .testTag("notifications_here_off"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = "On this phone",
            fontSize = 16.sp,
            fontWeight = OrtziWeights.Medium,
            color = OrtziColors.Ink,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = "Off",
            fontSize = 14.sp,
            color = OrtziColors.Ink3,
        )
    }
}

@Composable
private fun OpenAndroidSettingsButton(onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val pressed = source.isHeld()
    Box(
        contentAlignment = Alignment.CenterStart,
        modifier = Modifier
            .padding(horizontal = 14.dp)
            .heightIn(min = 48.dp)
            .clickable(
                interactionSource = source,
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .testTag("notifications_open_android_settings"),
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .height(36.dp)
                .shrinksUnderAFinger(source)
                .background(
                    color = if (pressed) OrtziColors.SecondPressed else OrtziColors.Second,
                    shape = RoundedCornerShape(OrtziRadii.R2),
                )
                .padding(horizontal = 14.dp),
        ) {
            Text(
                text = "Open Android settings",
                fontSize = 14.sp,
                lineHeight = 18.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun BotsHeader() {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(34.dp)
            .padding(start = 14.dp, end = 6.dp, bottom = 4.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        Text(
            text = "Bots",
            fontSize = 13.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink3,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = "Bot chat",
            fontSize = 12.5.sp,
            fontWeight = OrtziWeights.Medium,
            color = OrtziColors.Ink3,
            textAlign = TextAlign.Center,
            maxLines = 1,
            modifier = Modifier.width(ColumnWidth),
        )
        Text(
            text = "Sessions",
            fontSize = 12.5.sp,
            fontWeight = OrtziWeights.Medium,
            color = OrtziColors.Ink3,
            textAlign = TextAlign.Center,
            maxLines = 1,
            modifier = Modifier.width(ColumnWidth),
        )
    }
}

@Composable
private fun BotSettingRow(
    bot: BotPushSetting,
    onToggle: (PushSwitch, Boolean) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .testTag("notif_bot_${bot.botId}"),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .padding(start = 14.dp, end = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BotFace(
                face = bot.face,
                size = 28.dp,
                mark = Mark.NONE,
            )
            Spacer(modifier = Modifier.width(12.dp))
            Text(
                text = bot.name,
                fontSize = 16.sp,
                lineHeight = 20.sp,
                fontWeight = OrtziWeights.Regular,
                color = OrtziColors.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(end = 6.dp),
            )
            CheckCell(
                checked = bot.botChat,
                label = "${bot.name}, bot chat",
                tag = "notif_chat_${bot.botId}",
                onToggle = { onToggle(PushSwitch.BOT_CHAT, !bot.botChat) },
            )
            CheckCell(
                checked = bot.sessions,
                label = "${bot.name}, sessions",
                tag = "notif_sessions_${bot.botId}",
                onToggle = { onToggle(PushSwitch.SESSIONS, !bot.sessions) },
            )
        }
        val botError = bot.error
        if (!botError.isNullOrBlank()) {
            Text(
                text = botError,
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier
                    .padding(start = 54.dp, end = 14.dp, bottom = 6.dp)
                    .testTag("notif_bot_error_${bot.botId}"),
            )
        }
    }
}

@Composable
private fun CheckCell(
    checked: Boolean,
    label: String,
    tag: String,
    onToggle: () -> Unit,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(width = ColumnWidth, height = 52.dp)
            .clip(RoundedCornerShape(12.dp))
            .toggleable(
                value = checked,
                role = Role.Checkbox,
                onValueChange = { onToggle() },
            )
            .semantics { contentDescription = label }
            .testTag(tag),
    ) {
        CheckBox(on = checked)
    }
}

@Composable
private fun PushAddressField(
    value: String,
    dirty: Boolean,
    onValueChange: (String) -> Unit,
    onSave: () -> Unit,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 14.dp, end = 14.dp, top = 4.dp)
            .heightIn(min = 44.dp)
            .clip(RoundedCornerShape(OrtziRadii.R2))
            .background(OrtziColors.Sunk)
            .padding(start = 14.dp, end = if (dirty) 4.dp else 14.dp),
    ) {
        Box(
            contentAlignment = Alignment.CenterStart,
            modifier = Modifier
                .weight(1f)
                .padding(vertical = 10.dp),
        ) {
            if (value.isEmpty()) {
                Text(
                    text = "http://host:8788",
                    fontSize = 15.sp,
                    lineHeight = 20.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = true,
                textStyle = OrtziBaseTextStyle.copy(
                    fontSize = 15.sp,
                    lineHeight = 20.sp,
                    color = OrtziColors.Ink,
                ),
                cursorBrush = SolidColor(OrtziColors.Ink),
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Uri,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(onDone = { onSave() }),
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("notifications_push_address_input"),
            )
        }
        if (dirty) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(OrtziRadii.R2))
                    .clickable(role = Role.Button, onClick = onSave)
                    .padding(horizontal = 12.dp)
                    .testTag("notifications_push_address_save"),
            ) {
                Text(
                    text = "Save",
                    fontSize = 14.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Ink,
                )
            }
        }
    }
}

/**
 * Post-sign-in permission card (contract point 15). Smallest fit using the app's tray card tokens.
 */
@Composable
fun PushPermissionCard(
    onTurnOn: () -> Unit,
    onNotNow: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 12.dp)
            .clip(RoundedCornerShape(OrtziRadii.Tray))
            .background(OrtziColors.Tray)
            .padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 10.dp)
            .testTag("push_permission_card"),
    ) {
        Text(
            text = "Get a push when a bot needs you",
            fontSize = 16.sp,
            lineHeight = 22.sp,
            fontWeight = OrtziWeights.SemiBold,
            color = OrtziColors.Ink,
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = "Approvals, questions and bot chat replies while Ortzi is closed.",
            fontSize = 13.5.sp,
            lineHeight = 19.sp,
            color = OrtziColors.Ink2,
        )
        Spacer(modifier = Modifier.height(10.dp))
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PrimaryButton(
                label = "Turn on",
                onClick = onTurnOn,
                modifier = Modifier.testTag("push_permission_turn_on"),
            )
            QuietButton(
                label = "Not now",
                onClick = onNotNow,
                modifier = Modifier.testTag("push_permission_not_now"),
            )
        }
    }
}
