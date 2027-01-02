package com.uesteibar.ortzi.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.InterceptPlatformTextInput
import androidx.compose.ui.platform.PlatformTextInputInterceptor
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import kotlinx.coroutines.flow.first
import uniffi.ortzi_core.ConnectionPhase
import uniffi.ortzi_core.Request

/** A place for the cursor, which can go there without opening a keyboard that is closed. */
@Stable
internal class Cursor {
    val requester = FocusRequester()
    var isHere by mutableStateOf(false)
        private set

    /** The cursor came while the keyboard was closed. It opens when he taps the field. */
    var quiet by mutableStateOf(false)
        private set

    fun moved(here: Boolean) {
        if (isHere && !here) quiet = false
        isHere = here
    }

    fun tapped() {
        quiet = false
    }

    fun take(keyboardOpen: Boolean) {
        quiet = !keyboardOpen
        requester.requestFocus()
    }
}

/** Marks the text field that [cursor] goes to. */
internal fun Modifier.takes(cursor: Cursor): Modifier = focusRequester(cursor.requester)
    .pointerInput(cursor) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            cursor.tapped()
        }
    }

/** Marks what [cursor] is in when anything inside has the focus. */
internal fun Modifier.holds(cursor: Cursor): Modifier = onFocusChanged { cursor.moved(it.hasFocus) }

/** The text fields in [content] ask for the keyboard only when [cursor] is not quiet. */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
internal fun OpensNoKeyboard(cursor: Cursor, content: @Composable () -> Unit) {
    val untilTapped = remember(cursor) {
        PlatformTextInputInterceptor { request, next ->
            snapshotFlow { cursor.quiet }.first { !it }
            next.startInputMethod(request)
        }
    }
    InterceptPlatformTextInput(untilTapped, content)
}

/** The two places for the cursor under a transcript. */
@Stable
internal class ChatCursors {
    val composer = Cursor()
    val card = Cursor()

    /** The card that asks for a value and that he holds folded. */
    var foldedAsk: String? = null
}

private val Request.asksForValue: String?
    get() = when (this) {
        is Request.Secret -> id
        is Request.Login -> id
        is Request.Connection ->
            if (phase != ConnectionPhase.CONNECTING && fields.isNotEmpty()) "$id:$attempt" else null
        is Request.Approval, is Request.Question, is Request.Unsupported -> null
    }

/**
 * A card that asks for a value takes the cursor from an empty composer, and gives it back when it
 * goes: from the composer a key or a password would go to the bot. [composerHolds]: something is in
 * the composer, and keeps the cursor there. He can still tap the composer and write to the bot.
 * [folded]: he holds the card folded, and then no field of it can have the cursor.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun rememberChatCursors(
    conversationId: String,
    request: Request?,
    folded: Boolean,
    composerHolds: Boolean,
    composerShown: Boolean,
): ChatCursors {
    val cursors = remember(conversationId) { ChatCursors() }
    val asks = request?.asksForValue
    val keyboardOpen = WindowInsets.isImeVisible
    // Read before the card that goes takes its focus with it.
    val wasInCard = remember(conversationId, asks) { cursors.card.isHere }
    LaunchedEffect(cursors, asks) {
        when {
            asks == null -> if (wasInCard && composerShown) cursors.composer.take(keyboardOpen)
            !folded && !composerHolds && (wasInCard || cursors.composer.isHere) -> cursors.card.take(keyboardOpen)
        }
    }
    val focus = LocalFocusManager.current
    LaunchedEffect(cursors, folded) {
        if (folded) {
            cursors.foldedAsk = asks
            // The keyboard of a field of the card closes with it. One for the composer stays.
            if (cursors.card.isHere) focus.clearFocus()
        } else {
            // He opened the card: its field has the cursor again.
            if (asks != null && cursors.foldedAsk == asks && !composerHolds) cursors.card.take(keyboardOpen)
            cursors.foldedAsk = null
        }
    }
    val leaveEmptyComposer = {
        if (asks != null && !folded && !composerHolds && cursors.composer.isHere) cursors.card.take(keyboardOpen)
    }
    // It empties when he sends.
    LaunchedEffect(cursors, composerHolds) { leaveEmptyComposer() }
    // He comes back from the app where he copied the value.
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { leaveEmptyComposer() }
    return cursors
}
