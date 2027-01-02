package com.uesteibar.ortzi.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.contextmenu.data.TextContextMenuData
import androidx.compose.foundation.text.contextmenu.data.TextContextMenuItem
import androidx.compose.foundation.text.contextmenu.provider.LocalTextContextMenuToolbarProvider
import androidx.compose.foundation.text.contextmenu.provider.TextContextMenuDataProvider
import androidx.compose.foundation.text.contextmenu.provider.TextContextMenuProvider
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

private const val COPY_MESSAGE_LABEL = "Copy message"

private object CopyMessageKey

/** Copies the message being drawn; null outside one, and in one with no words. */
private val LocalCopyMessage = compositionLocalOf<(() -> Boolean)?> { null }

/**
 * A message that says [words]: the selection menu of its text starts with "Copy message",
 * and TalkBack offers the same on what is drawn with [offersCopyMessage].
 */
@Composable
internal fun CopyableMessage(words: String, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val focus = LocalFocusManager.current
    val said by rememberUpdatedState(words)
    val copy = remember(context) { { copyToClipboard(context, said) } }
    // The menu is there from the first frame, with words or without: a selection container
    // draws its text anew when it gets one.
    val menu = remember(copy, focus) {
        CopyMessageFirst(
            offered = { said.isNotEmpty() },
            // Losing the focus drops the selection, as the system's own "Copy" does.
            copy = { copy(); focus.clearFocus() },
        )
    }
    Column {
        // Compose makes the system's menu inside its own text components and gives it to
        // nobody else, so an empty one, of no size, is asked for it. One for each message,
        // as Compose has it.
        SelectionContainer(Modifier.focusProperties { canFocus = false }.size(0.dp)) {
            val found = LocalTextContextMenuToolbarProvider.current
            SideEffect { menu.system = found }
        }
        CompositionLocalProvider(
            LocalCopyMessage provides copy.takeIf { words.isNotEmpty() },
            LocalTextContextMenuToolbarProvider provides menu,
            content = content,
        )
    }
}

/** TalkBack's "Copy message" on a part of a message. */
@Composable
internal fun Modifier.offersCopyMessage(): Modifier {
    val copy = LocalCopyMessage.current ?: return this
    return semantics { customActions = listOf(CustomAccessibilityAction(COPY_MESSAGE_LABEL, copy)) }
}

/** The system's menu, with "Copy message" before what it has for the selection. */
private class CopyMessageFirst(
    private val offered: () -> Boolean,
    private val copy: () -> Unit,
) : TextContextMenuProvider {
    var system: TextContextMenuProvider? = null

    override suspend fun showTextContextMenu(dataProvider: TextContextMenuDataProvider) {
        val entry = TextContextMenuItem(key = CopyMessageKey, label = COPY_MESSAGE_LABEL) {
            copy()
            close()
        }
        system?.showTextContextMenu(
            object : TextContextMenuDataProvider by dataProvider {
                override fun data(): TextContextMenuData {
                    val rest = dataProvider.data()
                    return if (offered()) TextContextMenuData(listOf(entry) + rest.components) else rest
                }
            },
        )
    }
}
