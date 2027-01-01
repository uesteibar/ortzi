package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.ConnectMethod
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.AlloChatFontFamily
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights

@Composable
fun ConnectScreen(
    state: OrtziState,
    modifier: Modifier = Modifier,
) {
    val focusManager = LocalFocusManager.current
    var showPassword by remember { mutableStateOf(false) }
    var showToken by remember { mutableStateOf(false) }
    var addressFocused by remember { mutableStateOf(false) }
    var usernameFocused by remember { mutableStateOf(false) }
    var passwordFocused by remember { mutableStateOf(false) }
    var tokenFocused by remember { mutableStateOf(false) }

    val connect = state.connectState
    val connecting = connect.inProgress
    val error = connect.error
    val progressMessage = connect.progressMessage

    fun submitConnect() {
        focusManager.clearFocus()
        showPassword = false
        showToken = false
        state.connectGateway()
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(OrtziColors.Bg)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 20.dp)
            .testTag("connect_screen"),
    ) {
        Spacer(modifier = Modifier.height(28.dp))

        Text(
            text = "Ortzi",
            fontSize = 28.sp,
            lineHeight = 34.sp,
            fontFamily = AlloChatFontFamily,
            fontWeight = OrtziWeights.Strong,
            letterSpacing = (-0.015).em,
            color = OrtziColors.Ink,
        )
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = "Connect to your Hermes gateway.",
            fontSize = 15.5.sp,
            lineHeight = 22.sp,
            color = OrtziColors.Ink2,
        )

        Spacer(modifier = Modifier.height(28.dp))

        FieldLabel("Gateway address")
        Spacer(modifier = Modifier.height(6.dp))
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 50.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(if (connecting) OrtziColors.Sunk else OrtziColors.Bg)
                .border(
                    width = 1.dp,
                    color = if (addressFocused && !connecting) OrtziColors.Ink4 else OrtziColors.Line,
                    shape = RoundedCornerShape(10.dp),
                )
                .padding(horizontal = 14.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            BasicTextField(
                value = connect.address,
                onValueChange = { state.updateConnectAddress(it) },
                enabled = !connecting,
                singleLine = true,
                textStyle = OrtziBaseTextStyle.copy(
                    fontSize = 16.sp,
                    lineHeight = 22.sp,
                    color = if (connecting) OrtziColors.Ink2 else OrtziColors.Ink,
                ),
                cursorBrush = SolidColor(OrtziColors.Ink),
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Uri,
                    imeAction = ImeAction.Next,
                    autoCorrectEnabled = false,
                ),
                keyboardActions = KeyboardActions(
                    onNext = { focusManager.moveFocus(FocusDirection.Down) },
                ),
                decorationBox = { innerTextField ->
                    FieldPlaceholderBox(
                        isEmpty = connect.address.isEmpty(),
                        placeholder = "http://host:9119",
                        innerTextField = innerTextField,
                    )
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .onFocusChanged { addressFocused = it.isFocused }
                    .testTag("connect_address_input"),
            )
        }

        Spacer(modifier = Modifier.height(16.dp))

        if (connect.method == ConnectMethod.PASSWORD) {
            FieldLabel("Username")
            Spacer(modifier = Modifier.height(6.dp))
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 50.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(if (connecting) OrtziColors.Sunk else OrtziColors.Bg)
                    .border(
                        width = 1.dp,
                        color = if (usernameFocused && !connecting) OrtziColors.Ink4 else OrtziColors.Line,
                        shape = RoundedCornerShape(10.dp),
                    )
                    .padding(horizontal = 14.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                BasicTextField(
                    value = connect.username,
                    onValueChange = { state.updateConnectUsername(it) },
                    enabled = !connecting,
                    singleLine = true,
                    textStyle = OrtziBaseTextStyle.copy(
                        fontSize = 16.sp,
                        lineHeight = 22.sp,
                        color = if (connecting) OrtziColors.Ink2 else OrtziColors.Ink,
                    ),
                    cursorBrush = SolidColor(OrtziColors.Ink),
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Text,
                        imeAction = ImeAction.Next,
                        autoCorrectEnabled = false,
                    ),
                    keyboardActions = KeyboardActions(
                        onNext = { focusManager.moveFocus(FocusDirection.Down) },
                    ),
                    decorationBox = { innerTextField ->
                        FieldPlaceholderBox(
                            isEmpty = connect.username.isEmpty(),
                            placeholder = "Username",
                            innerTextField = innerTextField,
                        )
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .onFocusChanged { usernameFocused = it.isFocused }
                        .testTag("connect_username_input"),
                )
            }

            Spacer(modifier = Modifier.height(16.dp))

            FieldLabel("Password")
            Spacer(modifier = Modifier.height(6.dp))
            SecretFieldRow(
                value = connect.password,
                onValueChange = { state.updateConnectPassword(it) },
                placeholder = "Password",
                revealed = showPassword,
                onToggleReveal = { showPassword = !showPassword },
                revealContentDescription = if (showPassword) "Hide password" else "Show password",
                focused = passwordFocused,
                onFocusChanged = { passwordFocused = it },
                connecting = connecting,
                onDone = ::submitConnect,
                inputTag = "connect_password_input",
                toggleTag = "connect_toggle_password",
            )
        } else {
            FieldLabel("Session token")
            Spacer(modifier = Modifier.height(6.dp))
            SecretFieldRow(
                value = connect.token,
                onValueChange = { state.updateConnectToken(it) },
                placeholder = "Paste session token",
                revealed = showToken,
                onToggleReveal = { showToken = !showToken },
                revealContentDescription = if (showToken) "Hide token" else "Show token",
                focused = tokenFocused,
                onFocusChanged = { tokenFocused = it },
                connecting = connecting,
                onDone = ::submitConnect,
                inputTag = "connect_token_input",
                toggleTag = "connect_toggle_token",
            )
        }

        if (!error.isNullOrBlank()) {
            Spacer(modifier = Modifier.height(12.dp))
            Text(
                text = error,
                fontSize = 14.sp,
                lineHeight = 20.sp,
                color = OrtziColors.Bad,
                modifier = Modifier.testTag("connect_error"),
            )
        } else if (connecting && !progressMessage.isNullOrBlank()) {
            Spacer(modifier = Modifier.height(12.dp))
            Text(
                text = progressMessage,
                fontSize = 14.sp,
                lineHeight = 20.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.testTag("connect_progress_message"),
            )
        }

        Spacer(modifier = Modifier.height(24.dp))

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .fillMaxWidth()
                .height(50.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(OrtziColors.Ink)
                .clickable(
                    enabled = !connecting,
                    role = Role.Button,
                    onClick = ::submitConnect,
                )
                .testTag("connect_button"),
        ) {
            if (connecting) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center,
                ) {
                    WorkingSpinner(
                        size = 14.dp,
                        trackColor = OrtziColors.Bg.copy(alpha = 0.28f),
                        indicatorColor = OrtziColors.Bg,
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = "Connecting…",
                        fontSize = 15.5.sp,
                        fontWeight = OrtziWeights.MediumStrong,
                        color = OrtziColors.Bg,
                    )
                }
            } else {
                Text(
                    text = "Connect",
                    fontSize = 15.5.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Bg,
                )
            }
        }

        Spacer(modifier = Modifier.height(10.dp))

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp)
                .clip(RoundedCornerShape(12.dp))
                .clickable(
                    enabled = !connecting,
                    role = Role.Button,
                    onClick = {
                        focusManager.clearFocus()
                        showPassword = false
                        showToken = false
                        state.toggleConnectMethod()
                    },
                )
                .alpha(if (connecting) 0.45f else 1f)
                .testTag("connect_swap_method"),
        ) {
            Text(
                text = if (connect.method == ConnectMethod.PASSWORD) {
                    "Use a session token instead"
                } else {
                    "Use a password instead"
                },
                fontSize = 14.5.sp,
                fontWeight = OrtziWeights.Medium,
                color = OrtziColors.Ink2,
            )
        }

        Spacer(modifier = Modifier.height(2.dp))

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp)
                .clip(RoundedCornerShape(12.dp))
                .clickable(
                    enabled = !connecting,
                    role = Role.Button,
                    onClick = {
                        focusManager.clearFocus()
                        state.enterDemoMode()
                        // From here the demo's bots arrive as a gateway's do.
                        state.botsArrive = true
                    },
                )
                .alpha(if (connecting) 0.45f else 1f)
                .testTag("connect_demo_button"),
        ) {
            Text(
                text = "Try the demo",
                fontSize = 15.sp,
                fontWeight = OrtziWeights.Medium,
                color = OrtziColors.Ink2,
            )
        }
    }
}

@Composable
private fun FieldLabel(text: String) {
    Text(
        text = text,
        fontSize = 13.5.sp,
        lineHeight = 18.sp,
        fontWeight = OrtziWeights.MediumStrong,
        color = OrtziColors.Ink2,
    )
}

@Composable
private fun FieldPlaceholderBox(
    isEmpty: Boolean,
    placeholder: String,
    innerTextField: @Composable () -> Unit,
) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (isEmpty) {
            Text(
                text = placeholder,
                fontSize = 16.sp,
                lineHeight = 22.sp,
                color = OrtziColors.Ink3,
            )
        }
        innerTextField()
    }
}

@Composable
private fun SecretFieldRow(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    revealed: Boolean,
    onToggleReveal: () -> Unit,
    revealContentDescription: String,
    focused: Boolean,
    onFocusChanged: (Boolean) -> Unit,
    connecting: Boolean,
    onDone: () -> Unit,
    inputTag: String,
    toggleTag: String,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 50.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (connecting) OrtziColors.Sunk else OrtziColors.Bg)
            .border(
                width = 1.dp,
                color = if (focused && !connecting) OrtziColors.Ink4 else OrtziColors.Line,
                shape = RoundedCornerShape(10.dp),
            )
            .padding(start = 14.dp, end = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            enabled = !connecting,
            singleLine = true,
            visualTransformation = if (revealed) {
                VisualTransformation.None
            } else {
                PasswordVisualTransformation()
            },
            textStyle = OrtziBaseTextStyle.copy(
                fontSize = 16.sp,
                lineHeight = 22.sp,
                color = if (connecting) OrtziColors.Ink2 else OrtziColors.Ink,
            ),
            cursorBrush = SolidColor(OrtziColors.Ink),
            keyboardOptions = KeyboardOptions(
                keyboardType = KeyboardType.Password,
                imeAction = ImeAction.Done,
                autoCorrectEnabled = false,
            ),
            keyboardActions = KeyboardActions(
                onDone = { onDone() },
            ),
            decorationBox = { innerTextField ->
                FieldPlaceholderBox(
                    isEmpty = value.isEmpty(),
                    placeholder = placeholder,
                    innerTextField = innerTextField,
                )
            },
            modifier = Modifier
                .weight(1f)
                .onFocusChanged { onFocusChanged(it.isFocused) }
                .testTag(inputTag),
        )

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(48.dp)
                .clip(CircleShape)
                .clickable(
                    enabled = !connecting,
                    role = Role.Button,
                    onClick = onToggleReveal,
                )
                .semantics {
                    contentDescription = revealContentDescription
                }
                .testTag(toggleTag),
        ) {
            OrtziIcon(
                resId = if (revealed) R.drawable.ic_eye_off else R.drawable.ic_eye,
                contentDescription = null,
                size = 18.dp,
                tint = if (connecting) OrtziColors.Ink4 else OrtziColors.Ink2,
            )
        }
    }
}
