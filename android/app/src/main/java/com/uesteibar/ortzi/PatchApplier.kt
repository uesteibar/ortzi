package com.uesteibar.ortzi

import uniffi.ortzi_core.Change
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Roster

sealed interface PatchResult {
    data class Applied(val conversation: Conversation) : PatchResult
    data object Ignored : PatchResult
    data object Gap : PatchResult
}

/**
 * Pure patch and revision rules from docs/seam.md (mirroring core/src/patch.rs).
 */
object PatchApplier {

    fun shouldAcceptRoster(current: Roster?, incoming: Roster): Boolean =
        current == null || incoming.revision >= current.revision

    fun apply(current: Conversation?, patch: ConversationPatch): PatchResult {
        if (current == null || current.id != patch.conversationId) {
            return PatchResult.Ignored
        }
        if (patch.revision <= current.revision) {
            return PatchResult.Ignored
        }
        if (patch.revision != current.revision + 1UL) {
            return PatchResult.Gap
        }

        val updated = when (val change = patch.change) {
            is Change.ItemAdded -> current.copy(
                items = current.items + change.item,
                revision = patch.revision,
            )

            is Change.TextAppended -> {
                val index = current.items.indexOfLast { it.id == change.itemId }
                if (index < 0) return PatchResult.Gap
                val target = current.items[index]
                val reply = target.body as? ItemBody.Reply ?: return PatchResult.Gap
                val nextItems = current.items.toMutableList()
                nextItems[index] = target.copy(
                    body = reply.copy(markdown = reply.markdown + change.text),
                )
                current.copy(
                    items = nextItems,
                    revision = patch.revision,
                )
            }

            is Change.ItemReplaced -> {
                val index = current.items.indexOfLast { it.id == change.item.id }
                if (index < 0) return PatchResult.Gap
                val nextItems = current.items.toMutableList()
                nextItems[index] = change.item
                current.copy(
                    items = nextItems,
                    revision = patch.revision,
                )
            }

            is Change.StatusChanged -> current.copy(
                status = change.status,
                revision = patch.revision,
            )

            is Change.QueueChanged -> current.copy(
                queue = change.queue,
                revision = patch.revision,
            )

            is Change.RequestChanged -> current.copy(
                request = change.request,
                revision = patch.revision,
            )

            is Change.ComposerChanged -> current.copy(
                composer = change.composer,
                revision = patch.revision,
            )

            is Change.ArchiveChanged -> current.copy(
                archive = change.archive,
                revision = patch.revision,
            )
        }
        return PatchResult.Applied(updated)
    }
}
