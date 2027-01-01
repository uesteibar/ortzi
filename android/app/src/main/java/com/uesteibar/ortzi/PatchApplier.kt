package com.uesteibar.ortzi

import uniffi.ortzi_core.Change
import uniffi.ortzi_core.Conversation
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part
import uniffi.ortzi_core.Roster
import uniffi.ortzi_core.Step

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

    fun apply(current: Conversation?, patch: ConversationPatch): PatchResult =
        applyBatch(current, listOf(patch))

    /**
     * Applies an ordered batch of patches in a single pass, copying the item list at most once
     * even when hundreds of patches arrive together.
     */
    fun applyBatch(current: Conversation?, patches: List<ConversationPatch>): PatchResult {
        if (current == null || patches.isEmpty()) {
            return PatchResult.Ignored
        }

        var revision = current.revision
        var title = current.title
        var mutableItems: ArrayList<Item>? = null
        var hasOlder = current.hasOlder
        var status = current.status
        var queue = current.queue
        var request = current.request
        var requestFolded = current.requestFolded
        var composer = current.composer
        var archive = current.archive
        var pin = current.pin
        var tasks = current.tasks
        var came = current.came
        var appliedAny = false

        fun itemsList(): ArrayList<Item> {
            val existing = mutableItems
            if (existing != null) return existing
            val copy = ArrayList<Item>(current.items.size + patches.size.coerceAtMost(64))
            copy.addAll(current.items)
            mutableItems = copy
            return copy
        }

        for (patch in patches) {
            if (patch.conversationId != current.id) continue
            if (patch.revision <= revision) continue
            if (patch.revision != revision + 1UL) {
                return PatchResult.Gap
            }

            when (val change = patch.change) {
                is Change.ItemAdded -> {
                    itemsList().add(change.item)
                }

                is Change.TextAppended -> {
                    val list = itemsList()
                    val index = findLastIndexById(list, change.itemId)
                    if (index < 0) return PatchResult.Gap
                    val target = list[index]
                    val reply = target.body as? ItemBody.Reply ?: return PatchResult.Gap
                    val last = reply.parts.lastOrNull() as? Part.Markdown
                    val parts = if (last == null) {
                        reply.parts
                    } else {
                        reply.parts.dropLast(1) + Part.Markdown(last.text + change.text)
                    }
                    list[index] = target.copy(
                        body = reply.copy(markdown = reply.markdown + change.text, parts = parts),
                    )
                }

                is Change.ItemReplaced -> {
                    val list = itemsList()
                    val index = findLastIndexById(list, change.item.id)
                    if (index < 0) return PatchResult.Gap
                    list[index] = change.item
                }

                is Change.ItemsInserted -> {
                    val list = itemsList()
                    val beforeId = change.beforeItemId
                    if (beforeId == null) {
                        list.addAll(change.items)
                    } else {
                        val at = findFirstIndexById(list, beforeId)
                        if (at < 0) return PatchResult.Gap
                        list.addAll(at, change.items)
                    }
                }

                is Change.OlderChanged -> {
                    hasOlder = change.hasOlder
                }

                is Change.StatusChanged -> {
                    status = change.status
                }

                is Change.StatusSaid -> {
                    status = status?.copy(text = change.text, command = change.command, openText = change.openText)
                }

                is Change.StepsChanged -> {
                    status = status?.let { it.copy(steps = joined(it.steps, change.steps)) }
                }

                is Change.QueueChanged -> {
                    queue = change.queue
                }

                is Change.RequestChanged -> {
                    request = change.request
                    requestFolded = change.folded
                }

                is Change.ComposerChanged -> {
                    composer = change.composer
                }

                is Change.ArchiveChanged -> {
                    archive = change.archive
                }

                is Change.PinChanged -> {
                    pin = change.pin
                }

                is Change.TitleChanged -> {
                    title = change.title
                }

                is Change.TasksChanged -> {
                    tasks = change.tasks
                }

                is Change.CameChanged -> {
                    came = change.came
                }
            }

            revision = patch.revision
            appliedAny = true
        }

        if (!appliedAny) return PatchResult.Ignored

        return PatchResult.Applied(
            current.copy(
                revision = revision,
                title = title,
                items = mutableItems ?: current.items,
                hasOlder = hasOlder,
                status = status,
                queue = queue,
                request = request,
                requestFolded = requestFolded,
                composer = composer,
                archive = archive,
                pin = pin,
                tasks = tasks,
                came = came,
            ),
        )
    }

    /** The steps that changed in their places, and the new ones at the end. */
    private fun joined(steps: List<Step>, changed: List<Step>): List<Step> {
        val next = steps.toMutableList()
        for (step in changed) {
            val at = next.indexOfLast { it.id == step.id }
            if (at < 0) next.add(step) else next[at] = step
        }
        return next
    }

    private fun findLastIndexById(items: List<Item>, id: String): Int {
        for (i in items.lastIndex downTo 0) {
            if (items[i].id == id) return i
        }
        return -1
    }

    private fun findFirstIndexById(items: List<Item>, id: String): Int {
        for (i in items.indices) {
            if (items[i].id == id) return i
        }
        return -1
    }
}
