package com.uesteibar.ortzi.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentDataType
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDataType
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Request
import uniffi.ortzi_core.SecretKind

/** How much of the screen a card may take while no keyboard is open. */
private const val MAX_SHARE = 0.6f

/** The input is as high as its border, so the border too is in sight when the keyboard leaves little room. */
private val FieldHeight = 50.dp
private const val KEY_NOTE = "Saved on the gateway. The bot does not see it."

private val Request.id: String
    get() = when (this) {
        is Request.Approval -> id
        is Request.Question -> id
        is Request.Secret -> id
        is Request.Login -> id
        is Request.Unsupported -> id
    }

private val Request.title: String
    get() = when (this) {
        is Request.Approval -> title
        is Request.Question -> title
        is Request.Secret -> title
        is Request.Login -> title
        is Request.Unsupported -> title
    }

private val Request.sinceMs: Long
    get() = when (this) {
        is Request.Approval -> sinceMs
        is Request.Question -> sinceMs
        is Request.Secret -> sinceMs
        is Request.Login -> sinceMs
        is Request.Unsupported -> sinceMs
    }

/**
 * What waits for him, docked above the composer. A tall card scrolls inside itself, and the actions
 * of an approval stay in sight.
 */
@Composable
internal fun RequestCard(
    state: OrtziState,
    conversationId: String,
    request: Request,
    cursor: Cursor,
    modifier: Modifier = Modifier,
) = key(request.id) {
    val maxHeight = (LocalConfiguration.current.screenHeightDp * MAX_SHARE).dp
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(max = maxHeight)
            .holds(cursor)
            .testTag("request_card"),
        shape = RoundedCornerShape(14.dp),
        color = OrtziColors.Bg,
        border = BorderStroke(1.dp, OrtziColors.AttLine),
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Column(
                modifier = Modifier
                    .weight(1f, fill = false)
                    .verticalScroll(rememberScrollState())
                    .testTag("request_scroll"),
            ) {
                Header(request)
                when (request) {
                    is Request.Approval -> {
                        Well(request.command)
                        Why(request.reason)
                    }
                    is Request.Question -> Question(state, conversationId, request)
                    is Request.Secret -> SecretFields(state, conversationId, request, cursor)
                    is Request.Login -> LoginFields(state, conversationId, request, cursor)
                    is Request.Unsupported ->
                        Why("Ortzi cannot show this request. Answer it in the official app.")
                }
            }
            if (request is Request.Approval) {
                Actions(request.choices) { state.answerApproval(conversationId, request.id, it) }
            }
        }
    }
}

@Composable
private fun Header(request: Request) {
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    val waited = Formatting.formatWaiting(request.sinceMs, nowMs)
    val step = (request as? Request.Question)?.step
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        // Beside the first line of a title that wraps.
        StatusMark(mark = Mark.NEEDS_YOU, modifier = Modifier.padding(top = 7.5.dp))
        Text(
            text = request.title,
            fontSize = 16.sp,
            lineHeight = 22.sp,
            fontWeight = OrtziWeights.SemiBold,
            color = OrtziColors.Ink,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = if (step == null) waited else "${step.number} of ${step.count} · $waited",
            fontSize = 12.sp,
            lineHeight = 22.sp,
            color = OrtziColors.Ink3,
        )
    }
}

/** What it is about, as code. */
@Composable
private fun Well(text: String) {
    if (text.isEmpty()) return
    Text(
        text = text,
        fontFamily = FontFamily.Monospace,
        fontSize = 13.sp,
        lineHeight = 20.sp,
        color = OrtziColors.Ink,
        modifier = Modifier
            .padding(top = 10.dp)
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(OrtziColors.Sunk)
            .padding(horizontal = 12.dp, vertical = 9.dp),
    )
}

@Composable
private fun Why(text: String) {
    if (text.isBlank()) return
    Text(
        text = text,
        fontSize = 15.sp,
        lineHeight = 22.sp,
        color = OrtziColors.Ink2,
        modifier = Modifier.padding(top = 10.dp),
    )
}

/** Only what the gateway takes as an answer. */
@Composable
private fun Actions(offered: List<ApprovalDecision>, onDecision: (ApprovalDecision) -> Unit) {
    Column(
        modifier = Modifier.padding(top = 12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (ApprovalDecision.DENY in offered) {
                QuietButton(label = "Deny", onClick = { onDecision(ApprovalDecision.DENY) })
            }
            if (ApprovalDecision.ALLOW_SESSION in offered) {
                SecondaryButton(
                    label = "Always in this session",
                    onClick = { onDecision(ApprovalDecision.ALLOW_SESSION) },
                    modifier = Modifier.weight(1f),
                )
            }
        }
        if (ApprovalDecision.ALLOW_ONCE in offered) {
            PrimaryButton(label = "Allow once", onClick = { onDecision(ApprovalDecision.ALLOW_ONCE) })
        }
    }
}

@Composable
private fun Question(state: OrtziState, conversationId: String, request: Request.Question) {
    var words by remember { mutableStateOf("") }
    if (request.multiSelect) {
        ManyChoices(request.choices) { state.answerChoices(conversationId, request.id, it) }
    } else if (request.choices.isNotEmpty()) {
        FlexWrapButtons(gap = 8.dp, modifier = Modifier.padding(top = 12.dp)) {
            request.choices.forEach { choice ->
                Choice(choice) { state.answerQuestion(conversationId, request.id, choice) }
            }
        }
    }
    CardField(
        value = words,
        onValueChange = { words = it },
        label = "Another answer",
        tag = "question_input",
        onSend = {
            if (words.isNotBlank() && state.answerQuestion(conversationId, request.id, words)) words = ""
        },
    )
}

/** A press answers. Long text wraps to the left edge, short text stays in the middle. */
@Composable
private fun Choice(label: String, onClick: () -> Unit) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .heightIn(min = 48.dp)
            .widthIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .border(1.dp, OrtziColors.Line, RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) {
        ChoiceText(label)
    }
}

@Composable
private fun ChoiceText(label: String, modifier: Modifier = Modifier) {
    Text(
        text = label,
        fontSize = 15.sp,
        lineHeight = 21.sp,
        fontWeight = OrtziWeights.MediumStrong,
        color = OrtziColors.Ink,
        modifier = modifier,
    )
}

/** A press picks or drops a choice, and Send answers with all that are picked. */
@Composable
private fun ManyChoices(choices: List<String>, onSend: (List<String>) -> Unit) {
    var picked by remember { mutableStateOf(emptySet<String>()) }
    Column(
        modifier = Modifier.padding(top = 12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        choices.forEach { choice ->
            val on = choice in picked
            Row(
                horizontalArrangement = Arrangement.spacedBy(11.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .border(
                        width = 1.dp,
                        color = if (on) OrtziColors.Ink else OrtziColors.Line,
                        shape = RoundedCornerShape(12.dp),
                    )
                    .toggleable(value = on, role = Role.Checkbox) {
                        picked = if (on) picked - choice else picked + choice
                    }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
            ) {
                CheckBox(on)
                ChoiceText(choice, Modifier.weight(1f))
            }
        }
        // In the order of the card, not of his presses.
        PrimaryButton(
            label = "Send",
            enabled = picked.isNotEmpty(),
            onClick = { onSend(choices.filter { it in picked }) },
        )
    }
}

@Composable
private fun CheckBox(on: Boolean) {
    val shape = RoundedCornerShape(5.dp)
    val look = if (on) {
        Modifier.background(OrtziColors.Ink, shape)
    } else {
        Modifier.border(1.5.dp, OrtziColors.Ink4, shape)
    }
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .padding(top = 1.dp)
            .size(18.dp)
            .then(look),
    ) {
        if (on) {
            OrtziIcon(
                resId = R.drawable.ic_check,
                contentDescription = null,
                size = 12.dp,
                tint = OrtziColors.Bg,
            )
        }
    }
}

/** A key, a password or a code. What he types is in this field and nowhere else: it is not saved. */
@Composable
private fun SecretFields(state: OrtziState, conversationId: String, request: Request.Secret, cursor: Cursor) {
    var value by remember { mutableStateOf("") }
    Well(request.detail)
    Why(request.prompt)
    CardField(
        value = value,
        onValueChange = { value = it },
        label = when (request.kind) {
            SecretKind.KEY -> "Value"
            SecretKind.SUDO -> "Password"
            SecretKind.UNLOCK -> "Master password"
            SecretKind.CODE -> "Code"
        },
        tag = "secret_input",
        masked = true,
        cursor = cursor,
        onSend = { if (value.isNotEmpty()) state.answerSecret(conversationId, request.id, value) },
    )
    Skip(if (request.kind == SecretKind.KEY) KEY_NOTE else "") {
        state.skipRequest(conversationId, request.id)
    }
}

@Composable
private fun LoginFields(state: OrtziState, conversationId: String, request: Request.Login, cursor: Cursor) {
    var name by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val ready = name.isNotBlank() && password.isNotEmpty()
    val save = { if (ready) state.answerLogin(conversationId, request.id, name, password) }
    Well(request.site)
    CardField(
        value = name,
        onValueChange = { name = it },
        label = "Email or user name",
        tag = "login_name",
        plain = true,
        cursor = cursor,
    )
    CardField(
        value = password,
        onValueChange = { password = it },
        label = "Password",
        tag = "login_password",
        masked = true,
        onDone = save,
    )
    PrimaryButton(
        label = "Save login",
        enabled = ready,
        onClick = save,
        modifier = Modifier.padding(top = 10.dp),
    )
    Skip("") { state.skipRequest(conversationId, request.id) }
}

@Composable
private fun Skip(note: String, onSkip: () -> Unit) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.padding(top = 4.dp),
    ) {
        Text(
            text = note,
            fontSize = 12.5.sp,
            lineHeight = 18.sp,
            color = OrtziColors.Ink3,
            modifier = Modifier.weight(1f),
        )
        QuietButton(label = "Skip", onClick = onSkip, horizontalPadding = 10.dp)
    }
}

/**
 * One line of input. With [onSend] it has a round send button. A [masked] field shows dots, and its
 * keyboard learns and suggests nothing. A [plain] one takes a name as he types it.
 */
@Composable
private fun CardField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    tag: String,
    masked: Boolean = false,
    plain: Boolean = false,
    onSend: (() -> Unit)? = null,
    onDone: (() -> Unit)? = onSend,
    cursor: Cursor? = null,
) {
    var focused by remember { mutableStateOf(false) }
    Row(
        modifier = Modifier
            .padding(top = 10.dp)
            .fillMaxWidth()
            .height(FieldHeight)
            .clip(RoundedCornerShape(12.dp))
            .border(
                width = 1.dp,
                color = if (focused) OrtziColors.Ink4 else OrtziColors.Line,
                shape = RoundedCornerShape(12.dp),
            )
            .padding(start = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            visualTransformation = if (masked) PasswordVisualTransformation() else VisualTransformation.None,
            textStyle = OrtziBaseTextStyle.copy(fontSize = 16.sp, color = OrtziColors.Ink),
            cursorBrush = SolidColor(OrtziColors.Ink),
            keyboardOptions = KeyboardOptions(
                keyboardType = when {
                    masked -> KeyboardType.Password
                    plain -> KeyboardType.Email
                    else -> KeyboardType.Text
                },
                autoCorrectEnabled = if (masked || plain) false else null,
                imeAction = if (onDone == null) ImeAction.Next else ImeAction.Send,
            ),
            keyboardActions = KeyboardActions(onSend = { onDone?.invoke() }),
            decorationBox = { innerTextField ->
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = FieldHeight),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    if (value.isEmpty()) {
                        Text(text = label, fontSize = 16.sp, color = OrtziColors.Ink3)
                    }
                    innerTextField()
                }
            },
            modifier = Modifier
                .weight(1f)
                .then(if (cursor != null) Modifier.takes(cursor) else Modifier)
                .onFocusChanged { focused = it.isFocused }
                .semantics {
                    contentDescription = label
                    // It is for the gateway: no password manager fills it in or offers to save it.
                    if (masked) contentDataType = ContentDataType.None
                }
                .testTag(tag),
        )
        if (onSend != null) SendButton(onSend)
    }
}

@Composable
private fun SendButton(onClick: () -> Unit) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(48.dp)
            .clip(CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = "Send the answer" },
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(36.dp)
                .clip(CircleShape)
                .background(OrtziColors.Ink),
        ) {
            OrtziIcon(
                resId = R.drawable.ic_arrow_up,
                contentDescription = null,
                size = 15.dp,
                tint = OrtziColors.Bg,
            )
        }
    }
}

@Composable
private fun PrimaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .fillMaxWidth()
            .height(48.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (enabled) OrtziColors.Ink else OrtziColors.Sunk)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
    ) {
        Text(
            text = label,
            fontSize = 15.sp,
            fontWeight = OrtziWeights.MediumStrong,
            color = if (enabled) OrtziColors.Bg else OrtziColors.Ink3,
            maxLines = 1,
        )
    }
}

/** As many in a row as fit whole. The items of a row share its width. */
@Composable
private fun FlexWrapButtons(
    gap: Dp,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Layout(content = content, modifier = modifier) { measurables, constraints ->
        val hGap = gap.roundToPx()
        val vGap = hGap
        val maxWidth = constraints.maxWidth
        val naturalConstraints = constraints.copy(minWidth = 0, minHeight = 0)
        val naturalWidths = measurables.map { it.maxIntrinsicWidth(constraints.maxHeight).coerceAtMost(maxWidth) }

        val rows = mutableListOf<MutableList<Int>>()
        var currentRow = mutableListOf<Int>()
        var currentWidth = 0
        for (i in measurables.indices) {
            val w = naturalWidths[i]
            val needed = if (currentRow.isEmpty()) w else currentWidth + hGap + w
            if (currentRow.isNotEmpty() && needed > maxWidth) {
                rows.add(currentRow)
                currentRow = mutableListOf(i)
                currentWidth = w
            } else {
                currentRow.add(i)
                currentWidth = needed
            }
        }
        if (currentRow.isNotEmpty()) {
            rows.add(currentRow)
        }

        val placedRows = rows.map { rowIndices ->
            val totalGap = hGap * (rowIndices.size - 1)
            val baseSum = rowIndices.sumOf { naturalWidths[it] }
            val extra = (maxWidth - totalGap - baseSum).coerceAtLeast(0)
            val perItem = extra / rowIndices.size
            val remainder = extra % rowIndices.size
            rowIndices.mapIndexed { idx, i ->
                val targetWidth = (naturalWidths[i] + perItem + if (idx < remainder) 1 else 0)
                    .coerceAtMost(maxWidth)
                measurables[i].measure(
                    Constraints(
                        minWidth = targetWidth,
                        maxWidth = targetWidth,
                        minHeight = naturalConstraints.minHeight,
                        maxHeight = naturalConstraints.maxHeight,
                    ),
                )
            }
        }

        val rowHeights = placedRows.map { row -> row.maxOfOrNull(Placeable::height) ?: 0 }
        val totalHeight = rowHeights.sum() + vGap * (placedRows.size - 1).coerceAtLeast(0)

        layout(maxWidth, totalHeight) {
            var y = 0
            placedRows.forEachIndexed { rowIdx, row ->
                var x = 0
                row.forEach { placeable ->
                    placeable.placeRelative(x, y)
                    x += placeable.width + hGap
                }
                y += rowHeights[rowIdx] + vGap
            }
        }
    }
}
