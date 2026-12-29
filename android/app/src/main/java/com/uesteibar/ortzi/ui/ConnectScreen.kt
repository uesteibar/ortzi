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
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights

@Composable
fun ConnectScreen(
    state: OrtziState,
    modifier: Modifier = Modifier,
) {
    val focusManager = LocalFocusManager.current
    var showToken by remember { mutableStateOf(false) }
    var addressFocused by remember { mutableStateOf(false) }
    var tokenFocused by remember { mutableStateOf(false) }

    val connecting = state.connectInProgress
    val error = state.connectError
    val progressMessage = state.connectProgressMessage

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
            fontWeight = OrtziWeights.BoldTitle,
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

        Text(
            text = "Gateway address",
            fontSize = 13.5.sp,
            lineHeight = 18.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink2,
        )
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
                value = state.connectAddress,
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
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        if (state.connectAddress.isEmpty()) {
                            Text(
                                text = "http://host:9119",
                                fontSize = 16.sp,
                                lineHeight = 22.sp,
                                color = OrtziColors.Ink3,
                            )
                        }
                        innerTextField()
                    }
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .onFocusChanged { addressFocused = it.isFocused }
                    .testTag("connect_address_input"),
            )
        }

        Spacer(modifier = Modifier.height(16.dp))

        Text(
            text = "Session token",
            fontSize = 13.5.sp,
            lineHeight = 18.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = OrtziColors.Ink2,
        )
        Spacer(modifier = Modifier.height(6.dp))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 50.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(if (connecting) OrtziColors.Sunk else OrtziColors.Bg)
                .border(
                    width = 1.dp,
                    color = if (tokenFocused && !connecting) OrtziColors.Ink4 else OrtziColors.Line,
                    shape = RoundedCornerShape(10.dp),
                )
                .padding(start = 14.dp, end = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicTextField(
                value = state.connectToken,
                onValueChange = { state.updateConnectToken(it) },
                enabled = !connecting,
                singleLine = true,
                visualTransformation = if (showToken) {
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
                    onDone = {
                        focusManager.clearFocus()
                        state.connectGateway()
                    },
                ),
                decorationBox = { innerTextField ->
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        if (state.connectToken.isEmpty()) {
                            Text(
                                text = "Paste session token",
                                fontSize = 16.sp,
                                lineHeight = 22.sp,
                                color = OrtziColors.Ink3,
                            )
                        }
                        innerTextField()
                    }
                },
                modifier = Modifier
                    .weight(1f)
                    .onFocusChanged { tokenFocused = it.isFocused }
                    .testTag("connect_token_input"),
            )

            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .clickable(
                        enabled = !connecting,
                        role = Role.Button,
                        onClick = { showToken = !showToken },
                    )
                    .semantics {
                        contentDescription = if (showToken) "Hide token" else "Show token"
                    }
                    .testTag("connect_toggle_token"),
            ) {
                OrtziIcon(
                    resId = if (showToken) R.drawable.ic_eye_off else R.drawable.ic_eye,
                    contentDescription = null,
                    size = 18.dp,
                    tint = if (connecting) OrtziColors.Ink4 else OrtziColors.Ink2,
                )
            }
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
                    onClick = {
                        focusManager.clearFocus()
                        state.connectGateway()
                    },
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
                        state.enterDemoMode()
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
