package com.uesteibar.ortzi.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDataType
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.offset
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziRadii
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.delay
import uniffi.ortzi_core.ApprovalDecision
import uniffi.ortzi_core.ConnectionPhase
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.Request
import uniffi.ortzi_core.SecretKind

/** How much of the screen a card may take while no keyboard is open. */
private const val MAX_SHARE = 0.6f

private val FieldHeight = 52.dp

/** Between the sheet and a box, and between two boxes. */
private val PartGap = 8.dp
private val TitleLine = 21.sp

/** What the card takes to close or open, and what it takes to fade. */
private const val FOLD_MS = 220
private const val FOLD_FADE_MS = 180

private val HeaderSpare = 3.dp

/** The most of the card that a long title takes, before it scrolls. */
private const val HEADER_SHARE = 0.5f
private const val KEY_NOTE = "Saved on the gateway. The bot does not see it."

internal val Request.id: String
    get() = when (this) {
        is Request.Approval -> id
        is Request.Question -> id
        is Request.Secret -> id
        is Request.Login -> id
        is Request.Connection -> id
        is Request.Unsupported -> id
    }

private val Request.title: String
    get() = when (this) {
        is Request.Approval -> title
        is Request.Question -> title
        is Request.Secret -> title
        is Request.Login -> title
        is Request.Connection -> title
        is Request.Unsupported -> title
    }

private val Request.sinceMs: Long
    get() = when (this) {
        is Request.Approval -> sinceMs
        is Request.Question -> sinceMs
        is Request.Secret -> sinceMs
        is Request.Login -> sinceMs
        is Request.Connection -> sinceMs
        is Request.Unsupported -> sinceMs
    }

/**
 * What waits for him, docked above the composer: a grey tray, on it a white sheet with what the bot
 * shows, under it a white box for each thing that he types, then the buttons that answer. A tall
 * card scrolls inside itself, and the actions of an approval stay in sight. A press on the title
 * row folds the card to that row.
 */
@Composable
internal fun RequestCard(
    state: OrtziState,
    conversationId: String,
    request: Request,
    folded: Boolean,
    cursor: Cursor,
    modifier: Modifier = Modifier,
) = key(request.id) {
    val typed = remember { Typed() }
    val maxHeight = (LocalConfiguration.current.screenHeightDp * MAX_SHARE).dp
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(max = maxHeight)
            .holds(cursor)
            .testTag("request_card"),
        shape = RoundedCornerShape(OrtziRadii.R4),
        color = OrtziColors.Tray,
    ) {
        Column {
            // Outside the scroll: the title of a tall card is always there to fold it.
            Column(
                modifier = Modifier
                    .zIndex(1f)
                    .heightIn(max = maxHeight * HEADER_SHARE)
                    .verticalScroll(rememberScrollState()),
            ) {
                Header(request, folded) { state.foldRequest(conversationId, request.id, !folded) }
            }
            Folds(folded, Modifier.weight(1f, fill = false).pulledUp(HeaderSpare)) {
                Column(modifier = Modifier.padding(start = 12.dp, end = 12.dp, bottom = 12.dp)) {
                    Column(
                        modifier = Modifier
                            .weight(1f, fill = false)
                            .verticalScroll(rememberScrollState())
                            .testTag("request_scroll"),
                    ) {
                        when (request) {
                            is Request.Approval -> Paper { Reading(code = request.command, words = request.reason) }
                            is Request.Question -> Question(state, conversationId, request, typed)
                            is Request.Secret -> SecretFields(state, conversationId, request, typed, cursor)
                            is Request.Login -> LoginFields(state, conversationId, request, typed, cursor)
                            is Request.Connection -> ConnectionFields(state, conversationId, request, typed, cursor)
                            is Request.Unsupported -> Paper {
                                Reading(words = "Ortzi cannot show this request. Answer it in the official app.")
                            }
                        }
                    }
                    if (request is Request.Approval) {
                        Actions(request.choices) { state.answerApproval(conversationId, request.id, it) }
                    }
                }
            }
        }
    }
}

/**
 * The title row takes 48 dp, which is [HeaderSpare] more than it shows above an open card's body:
 * the body starts that much higher, and stays where the design has it.
 */
private fun Modifier.pulledUp(by: Dp): Modifier = layout { measurable, constraints ->
    val spare = by.roundToPx()
    val placed = measurable.measure(constraints.offset(vertical = spare))
    layout(placed.width, (placed.height - spare).coerceAtLeast(0)) { placed.place(0, -spare) }
}

/** What he has typed and ticked on a card. It outlives a fold, and nothing saves it. */
private class Typed {
    var words by mutableStateOf("")
    var picked by mutableStateOf(emptySet<String>())
    var value by mutableStateOf("")
    var name by mutableStateOf("")
    var password by mutableStateOf("")
    var connectionAttempt by mutableStateOf(-1)
    var connectionValues by mutableStateOf<Map<String, String>>(emptyMap())
}

/** What a fold hides. It is gone then: no field of it can have the cursor. */
@Composable
private fun Folds(folded: Boolean, modifier: Modifier, content: @Composable () -> Unit) {
    val move = tween<IntSize>(FOLD_MS, easing = OrtziMotion.Out)
    val fade = tween<Float>(FOLD_FADE_MS)
    AnimatedVisibility(
        visible = !folded,
        modifier = modifier,
        enter = expandVertically(move, expandFrom = Alignment.Top) + fadeIn(fade),
        exit = shrinkVertically(move, shrinkTowards = Alignment.Top) + fadeOut(fade),
    ) { content() }
}

@Composable
private fun Header(request: Request, folded: Boolean, onToggle: () -> Unit) {
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000L)
            nowMs = System.currentTimeMillis()
        }
    }
    val waited = Formatting.formatWaiting(request.sinceMs, nowMs)
    val step = when (request) {
        is Request.Question -> request.step
        is Request.Connection -> request.step
        else -> null
    }
    val turn by animateFloatAsState(
        targetValue = if (folded) 180f else 0f,
        animationSpec = tween(OrtziMotion.CHANGE_MS, easing = OrtziMotion.Out),
        label = "fold_chevron",
    )
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClickLabel = if (folded) "Open" else "Fold", onClick = onToggle)
            .semantics { stateDescription = if (folded) "Folded" else "Open" }
            .testTag("request_title")
            .padding(start = 16.dp, end = 16.dp, top = 13.dp, bottom = 11.dp + HeaderSpare),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            text = request.title,
            fontSize = 16.sp,
            lineHeight = TitleLine,
            fontWeight = OrtziWeights.SemiBold,
            color = OrtziColors.Ink,
            maxLines = if (folded) 1 else Int.MAX_VALUE,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).alignByBaseline(),
        )
        Text(
            text = if (step == null) waited else "${step.number} of ${step.count} · $waited",
            fontSize = 12.sp,
            color = OrtziColors.Ink3,
            modifier = Modifier.alignByBaseline(),
        )
        // Beside the first line of a title that wraps, at any size of the font.
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier.height(with(LocalDensity.current) { TitleLine.toDp() }),
        ) { SignMark(mark = Mark.NEEDS_YOU) }
        // 20 dp of chevron in 16 dp of the row, as in the mock.
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier.width(16.dp).height(with(LocalDensity.current) { TitleLine.toDp() }),
        ) {
            OrtziIcon(
                resId = R.drawable.ic_chevron_down,
                contentDescription = null,
                modifier = Modifier.requiredSize(20.dp).rotate(turn),
                size = 20.dp,
                tint = OrtziColors.Ink3,
            )
        }
    }
}

/** The white sheet: what the bot shows, to read or to pick from. Its rows run to its edges. */
@Composable
private fun Paper(content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(OrtziRadii.Paper))
            .background(OrtziColors.Bg),
        content = content,
    )
}

/** What it is about: as code, in small words, or both. */
@Composable
private fun Reading(code: String = "", words: String = "") {
    if (code.isEmpty() && words.isBlank()) return
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (code.isNotEmpty()) {
            Text(
                text = code,
                fontFamily = FontFamily.Monospace,
                fontSize = 13.sp,
                lineHeight = 20.sp,
                color = OrtziColors.Ink,
            )
        }
        if (words.isNotBlank()) {
            // Beside code they are the small print; alone they are what the card says.
            Text(
                text = words,
                fontSize = if (code.isEmpty()) 15.sp else 13.sp,
                lineHeight = if (code.isEmpty()) 21.sp else 18.sp,
                color = OrtziColors.Ink2,
            )
        }
    }
}

/** Only what the gateway takes as an answer. They wrap when they do not fit. */
@Composable
private fun Actions(offered: List<ApprovalDecision>, onDecision: (ApprovalDecision) -> Unit) {
    FlexWrapButtons(modifier = Modifier.padding(top = 8.dp)) {
        if (ApprovalDecision.ALLOW_ONCE in offered) {
            PrimaryButton(label = "Allow once", onClick = { onDecision(ApprovalDecision.ALLOW_ONCE) })
        }
        if (ApprovalDecision.ALLOW_SESSION in offered) {
            SecondaryButton(
                label = "Always in this session",
                onClick = { onDecision(ApprovalDecision.ALLOW_SESSION) },
            )
        }
        if (ApprovalDecision.DENY in offered) {
            QuietButton(
                label = "Deny",
                onClick = { onDecision(ApprovalDecision.DENY) },
                pressedColor = OrtziColors.Bad,
            )
        }
    }
}

@Composable
private fun Question(state: OrtziState, conversationId: String, request: Request.Question, typed: Typed) {
    if (request.choices.isNotEmpty()) {
        Paper {
            request.choices.forEachIndexed { index, choice ->
                if (index > 0) HorizontalDivider(thickness = 1.dp, color = OrtziColors.Line2)
                if (request.multiSelect) {
                    val on = choice in typed.picked
                    PickedChoice(choice, on) { typed.picked = if (on) typed.picked - choice else typed.picked + choice }
                } else {
                    Choice(choice) { state.answerQuestion(conversationId, request.id, choice) }
                }
            }
        }
        Spacer(Modifier.height(PartGap))
    }
    CardField(
        value = typed.words,
        onValueChange = { typed.words = it },
        label = "Another answer",
        tag = "question_input",
        sentences = true,
        onSend = {
            val words = typed.words
            if (words.isNotBlank() && state.answerQuestion(conversationId, request.id, words)) typed.words = ""
        },
    )
    if (request.multiSelect) {
        PrimaryButton(
            label = "Send",
            enabled = typed.picked.isNotEmpty(),
            // In the order of the card, not of his presses.
            onClick = { state.answerChoices(conversationId, request.id, request.choices.filter { it in typed.picked }) },
            modifier = Modifier.padding(top = 8.dp).fillMaxWidth(),
        )
    }
}

/** A press answers. The text wraps and is never cut. */
@Composable
private fun Choice(label: String, onClick: () -> Unit) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(start = 14.dp, end = 12.dp, top = 12.dp, bottom = 12.dp),
    ) {
        ChoiceText(label, Modifier.weight(1f))
        OrtziIcon(
            resId = R.drawable.ic_chevron_right,
            contentDescription = null,
            size = 16.dp,
            tint = OrtziColors.Ink4,
        )
    }
}

@Composable
private fun ChoiceText(label: String, modifier: Modifier = Modifier) {
    Text(
        text = label,
        fontSize = 15.5.sp,
        lineHeight = 21.sp,
        fontWeight = OrtziWeights.Medium,
        color = OrtziColors.Ink,
        modifier = modifier,
    )
}

/** A press picks or drops it. Send answers with all that are picked. */
@Composable
private fun PickedChoice(label: String, on: Boolean, onToggle: () -> Unit) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(11.dp),
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .toggleable(value = on, role = Role.Checkbox) { onToggle() }
            .padding(horizontal = 14.dp, vertical = 13.5.dp),
    ) {
        CheckBox(on, Modifier.padding(top = 1.dp))
        ChoiceText(label, Modifier.weight(1f))
    }
}

/** A key, a password or a code. What he types is in this field and nowhere else: it is not saved. */
@Composable
private fun SecretFields(
    state: OrtziState,
    conversationId: String,
    request: Request.Secret,
    typed: Typed,
    cursor: Cursor,
) {
    if (request.detail.isNotEmpty() || request.prompt.isNotBlank()) {
        Paper { Reading(code = request.detail, words = request.prompt) }
        Spacer(Modifier.height(PartGap))
    }
    CardField(
        value = typed.value,
        onValueChange = { typed.value = it },
        label = when (request.kind) {
            SecretKind.KEY -> "Value"
            SecretKind.SUDO -> "Password"
            SecretKind.UNLOCK -> "Master password"
            SecretKind.CODE -> "Code"
        },
        tag = "secret_input",
        masked = true,
        cursor = cursor,
        onSend = { if (typed.value.isNotEmpty()) state.answerSecret(conversationId, request.id, typed.value) },
    )
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.padding(start = 4.dp, top = 6.dp),
    ) {
        Text(
            text = if (request.kind == SecretKind.KEY) KEY_NOTE else "",
            fontSize = 12.5.sp,
            lineHeight = 17.sp,
            color = OrtziColors.Ink3,
            modifier = Modifier.weight(1f),
        )
        Skip(state, conversationId, request.id)
    }
}

@Composable
private fun LoginFields(
    state: OrtziState,
    conversationId: String,
    request: Request.Login,
    typed: Typed,
    cursor: Cursor,
) {
    val ready = typed.name.isNotBlank() && typed.password.isNotEmpty()
    val save = { if (ready) state.answerLogin(conversationId, request.id, typed.name, typed.password) }
    if (request.site.isNotEmpty()) {
        Paper { Reading(code = request.site) }
        Spacer(Modifier.height(PartGap))
    }
    CardField(
        value = typed.name,
        onValueChange = { typed.name = it },
        label = "Email or user name",
        tag = "login_name",
        plain = true,
        cursor = cursor,
    )
    Spacer(Modifier.height(PartGap))
    CardField(
        value = typed.password,
        onValueChange = { typed.password = it },
        label = "Password",
        tag = "login_password",
        masked = true,
        onDone = save,
    )
    Row(
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier.padding(top = 8.dp),
    ) {
        PrimaryButton(label = "Save login", enabled = ready, onClick = save, modifier = Modifier.weight(1f))
        Skip(state, conversationId, request.id)
    }
}

@Composable
private fun Skip(state: OrtziState, conversationId: String, requestId: String) =
    QuietButton(label = "Skip", onClick = { state.skipRequest(conversationId, requestId) })

/**
 * A tool server on the gateway that asks for a key, settings, or approval. Secret values live
 * only in this field state until submitted — never in drafts, saved state, or logs.
 */
@Composable
private fun ConnectionFields(
    state: OrtziState,
    conversationId: String,
    request: Request.Connection,
    typed: Typed,
    cursor: Cursor,
) {
    val attempt = request.attempt.toInt()
    if (request.phase != ConnectionPhase.CONNECTING && typed.connectionAttempt != attempt) {
        typed.connectionAttempt = attempt
        typed.connectionValues = request.fields.associate { f ->
            f.name to if (f.secret) "" else f.default
        }
    }

    if (request.target.isNotEmpty() || request.detail.isNotBlank()) {
        Paper {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                if (request.target.isNotEmpty()) {
                    Text(
                        text = request.target,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 13.5.sp,
                        lineHeight = 19.sp,
                        color = OrtziColors.Ink,
                    )
                }
                if (request.phase == ConnectionPhase.CONNECTING) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        WorkingSpinner(
                            modifier = Modifier.testTag("connection_spinner"),
                            size = 12.dp,
                            trackColor = OrtziColors.Ink4,
                            indicatorColor = OrtziColors.Ink2,
                            turnMs = 900,
                            label = null,
                        )
                        Text(
                            text = request.detail,
                            fontSize = 14.sp,
                            lineHeight = 19.sp,
                            color = OrtziColors.Ink3,
                        )
                    }
                } else if (request.detail.isNotBlank()) {
                    Text(
                        text = request.detail,
                        fontSize = 14.sp,
                        lineHeight = 19.sp,
                        color = if (request.phase == ConnectionPhase.FAILED) OrtziColors.Bad else OrtziColors.Ink2,
                    )
                }
            }
        }
    }

    if (request.phase == ConnectionPhase.CONNECTING) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 6.dp),
            horizontalArrangement = Arrangement.End,
        ) {
            Skip(state, conversationId, request.id)
        }
        return
    }

    if (request.fields.isEmpty()) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp),
        ) {
            PrimaryButton(
                label = request.action,
                onClick = { state.answerConnection(conversationId, request.id, emptyMap()) },
            )
            Spacer(Modifier.weight(1f))
            Skip(state, conversationId, request.id)
        }
        return
    }

    val ready = request.fields.all { f ->
        !f.required || typed.connectionValues[f.name].orEmpty().isNotBlank()
    }
    val submit = {
        if (ready) {
            val payload = request.fields.mapNotNull { f ->
                val v = typed.connectionValues[f.name].orEmpty()
                if (v.isNotEmpty()) f.name to v else null
            }.toMap()
            state.answerConnection(conversationId, request.id, payload)
        }
    }
    val oneSecret = request.fields.size == 1 && request.fields[0].secret

    if (oneSecret) {
        val f = request.fields[0]
        Spacer(Modifier.height(PartGap))
        CardField(
            value = typed.connectionValues[f.name].orEmpty(),
            onValueChange = { typed.connectionValues = typed.connectionValues + (f.name to it) },
            label = f.name,
            tag = "connection_input_${f.name}",
            masked = true,
            cursor = cursor,
            sendEnabled = ready,
            onSend = submit,
        )
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.padding(start = 4.dp, top = 6.dp),
        ) {
            Text(
                text = KEY_NOTE,
                fontSize = 12.5.sp,
                lineHeight = 17.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.weight(1f),
            )
            Skip(state, conversationId, request.id)
        }
    } else {
        request.fields.forEachIndexed { index, f ->
            Text(
                text = f.name,
                fontFamily = FontFamily.Monospace,
                fontSize = 12.5.sp,
                lineHeight = 16.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.padding(start = 4.dp, top = 10.dp, bottom = 4.dp),
            )
            CardField(
                value = typed.connectionValues[f.name].orEmpty(),
                onValueChange = { typed.connectionValues = typed.connectionValues + (f.name to it) },
                label = if (f.secret) "Value" else "",
                tag = "connection_input_${f.name}",
                masked = f.secret,
                plain = !f.secret,
                mono = !f.secret,
                cursor = if (index == 0) cursor else null,
                onDone = if (index == request.fields.lastIndex) submit else null,
            )
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp),
        ) {
            PrimaryButton(label = request.action, enabled = ready, onClick = submit)
            Text(
                text = KEY_NOTE,
                fontSize = 12.5.sp,
                lineHeight = 17.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.weight(1f),
            )
            Skip(state, conversationId, request.id)
        }
    }
}

/**
 * One line of input, in a white box of its own. With [onSend] the box has a round send button. A [masked]
 * field shows dots, and its keyboard learns and suggests nothing. A [plain] one takes a name as he
 * types it. A field of [sentences] takes his words, and asks for a capital at the start of each.
 */
@Composable
private fun CardField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    tag: String,
    masked: Boolean = false,
    plain: Boolean = false,
    mono: Boolean = false,
    sentences: Boolean = false,
    sendEnabled: Boolean = true,
    onSend: (() -> Unit)? = null,
    onDone: (() -> Unit)? = onSend,
    cursor: Cursor? = null,
) {
    // A fold takes the field away. Built again, the cursor stands after what he typed.
    var field by remember { mutableStateOf(TextFieldValue(value, TextRange(value.length))) }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(FieldHeight)
            .background(OrtziColors.Bg, RoundedCornerShape(OrtziRadii.Paper))
            .padding(start = 14.dp, end = if (onSend == null) 14.dp else 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicTextField(
            value = field.copy(text = value),
            onValueChange = {
                field = it
                if (it.text != value) onValueChange(it.text)
            },
            singleLine = true,
            visualTransformation = if (masked) PasswordVisualTransformation() else VisualTransformation.None,
            textStyle = OrtziBaseTextStyle.copy(
                fontFamily = if (mono) FontFamily.Monospace else OrtziBaseTextStyle.fontFamily,
                fontSize = if (mono) 14.sp else 16.sp,
                color = OrtziColors.Ink,
            ),
            cursorBrush = SolidColor(OrtziColors.Ink),
            keyboardOptions = KeyboardOptions(
                keyboardType = when {
                    masked -> KeyboardType.Password
                    plain -> KeyboardType.Email
                    else -> KeyboardType.Text
                },
                capitalization = if (sentences) KeyboardCapitalization.Sentences else KeyboardCapitalization.Unspecified,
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
                    if (value.isEmpty() && label.isNotEmpty()) {
                        Text(
                            text = label,
                            fontSize = 16.sp,
                            color = OrtziColors.Ink3,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    innerTextField()
                }
            },
            modifier = Modifier
                .weight(1f)
                .then(if (cursor != null) Modifier.takes(cursor) else Modifier)
                .semantics {
                    contentDescription = label
                    // It is for the gateway: no password manager fills it in or offers to save it.
                    if (masked) contentDataType = ContentDataType.None
                }
                .testTag(tag),
        )
        if (onSend != null) {
            InkCircleButton(
                onClick = onSend,
                enabled = sendEnabled,
                size = 36.dp,
                modifier = Modifier.semantics { contentDescription = "Send the answer" },
            ) {
                OrtziIcon(
                    resId = R.drawable.ic_arrow_up,
                    contentDescription = null,
                    size = 18.dp,
                    tint = if (sendEnabled) OrtziColors.Bg else OrtziColors.Ink3,
                )
            }
        }
    }
}

/** Between two buttons, and between two rows of them: a button has 2 dp of its own above and below. */
private val BUTTON_GAP = 6.dp
private val BUTTON_ROW_GAP = 2.dp

/** As many in a row as fit whole. The items of a row share its width. */
@Composable
private fun FlexWrapButtons(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Layout(content = content, modifier = modifier) { measurables, constraints ->
        val hGap = BUTTON_GAP.roundToPx()
        val vGap = BUTTON_ROW_GAP.roundToPx()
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
