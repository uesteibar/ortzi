package com.uesteibar.ortzi

import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Composer
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelList
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.ModelPrefs
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.Places
import uniffi.ortzi_core.Request
import uniffi.ortzi_core.Roster
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale
import kotlin.math.abs
import kotlin.math.exp

data class SessionTitleParts(
    val key: String?,
    val title: String,
)

object Formatting {
    private val keyPattern = Regex("^[A-Z]+-\\d+$")
    private val clockFormatter = DateTimeFormatter.ofPattern("HH:mm", Locale.US)
    private val weekdayFormatter = DateTimeFormatter.ofPattern("EEE", Locale.US)
    private val dayMonthFormatter = DateTimeFormatter.ofPattern("d MMM", Locale.US)
    private val fullWeekdayFormatter = DateTimeFormatter.ofPattern("EEEE", Locale.US)
    private val longDayFormatter = DateTimeFormatter.ofPattern("d MMMM", Locale.US)
    private val datedDayFormatter = DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.US)

    fun splitSessionTitle(raw: String): SessionTitleParts {
        val sep = raw.indexOf(" · ")
        if (sep > 0) {
            val prefix = raw.substring(0, sep)
            if (keyPattern.matches(prefix)) {
                return SessionTitleParts(key = prefix, title = raw.substring(sep + 3))
            }
        }
        return SessionTitleParts(key = null, title = raw)
    }

    fun splitPath(path: String): List<String> =
        path.split(" › ").filter { it.isNotEmpty() }

    fun effortLabel(effort: Effort): String = when (effort) {
        Effort.NONE -> "Off"
        Effort.MINIMAL -> "Minimal"
        Effort.LOW -> "Low"
        Effort.MEDIUM -> "Medium"
        Effort.HIGH -> "High"
        Effort.XHIGH -> "X-high"
        Effort.MAX -> "Max"
        Effort.ULTRA -> "Ultra"
        Effort.PERSISTENT -> "Persistent"
    }

    fun formatClock(timeMs: Long, zoneId: ZoneId = ZoneId.systemDefault()): String =
        Instant.ofEpochMilli(timeMs).atZone(zoneId).format(clockFormatter)

    /** When a limit resets: the time, with its weekday on another day, or a date that is far away. */
    fun formatReset(timeMs: Long, nowMs: Long, zoneId: ZoneId = ZoneId.systemDefault()): String {
        val day = localDay(timeMs, zoneId)
        val days = ChronoUnit.DAYS.between(localDay(nowMs, zoneId), day)
        val clock = formatClock(timeMs, zoneId)
        return when {
            days > 6L -> day.format(dayMonthFormatter)
            days == 0L -> clock
            else -> "${day.format(weekdayFormatter)} $clock"
        }
    }

    fun localDay(timeMs: Long, zoneId: ZoneId): LocalDate =
        Instant.ofEpochMilli(timeMs).atZone(zoneId).toLocalDate()

    /** What a day of the chat is called, seen on [today]. */
    fun formatDay(timeMs: Long, today: LocalDate, zoneId: ZoneId): String {
        val day = localDay(timeMs, zoneId)
        val ago = ChronoUnit.DAYS.between(day, today)
        return when {
            ago <= 0L -> "Today"
            ago == 1L -> "Yesterday"
            ago <= 6L -> day.format(fullWeekdayFormatter)
            day.year == today.year -> day.format(longDayFormatter)
            else -> day.format(datedDayFormatter)
        }
    }

    /** The rows that are the first of their day, of rows oldest first. A row with no time is skipped. */
    fun dayStarts(times: List<Long>, zoneId: ZoneId): Set<Int> {
        var last: LocalDate? = null
        return buildSet {
            times.forEachIndexed { index, timeMs ->
                if (timeMs <= 0L) return@forEachIndexed
                val day = localDay(timeMs, zoneId)
                if (day != last) add(index)
                last = day
            }
        }
    }

    fun millisUntilNextDay(nowMs: Long, zoneId: ZoneId): Long {
        val next = localDay(nowMs, zoneId).plusDays(1).atStartOfDay(zoneId)
        return next.toInstant().toEpochMilli() - nowMs
    }

    fun formatElapsed(startedAtMs: Long, nowMs: Long): String {
        val totalSec = ((nowMs - startedAtMs) / 1000L).coerceAtLeast(0L)
        val minutes = totalSec / 60L
        val seconds = totalSec % 60L
        return if (minutes > 0L) {
            "${minutes}m ${seconds.toString().padStart(2, '0')}s"
        } else {
            "${seconds}s"
        }
    }

    fun formatWaiting(sinceMs: Long, nowMs: Long): String {
        val diffSec = ((nowMs - sinceMs) / 1000L).coerceAtLeast(0L)
        return when {
            diffSec < 60L -> "now"
            diffSec < 3600L -> "${diffSec / 60L} min"
            diffSec < 86400L -> "${diffSec / 3600L} h"
            else -> "${diffSec / 86400L} d"
        }
    }

    fun formatRelativeTime(
        timeMs: Long,
        nowMs: Long,
        zoneId: ZoneId = ZoneId.systemDefault(),
    ): String {
        if (timeMs <= 0L) return ""
        val diffSec = ((nowMs - timeMs) / 1000L).coerceAtLeast(0L)
        if (diffSec < 60L) return "now"
        if (diffSec < 3600L) return "${diffSec / 60L} min"
        val thenDate = Instant.ofEpochMilli(timeMs).atZone(zoneId).toLocalDate()
        val nowDate = Instant.ofEpochMilli(nowMs).atZone(zoneId).toLocalDate()
        val dayDiff = ChronoUnit.DAYS.between(thenDate, nowDate)
        return when {
            dayDiff == 0L -> "${diffSec / 3600L} h"
            dayDiff == 1L -> "Yesterday"
            dayDiff in 2L..6L -> thenDate.format(weekdayFormatter)
            else -> thenDate.format(dayMonthFormatter)
        }
    }

    fun projectKey(botId: String, projectId: String?): String =
        "$botId:${projectId ?: "none"}"

    fun draftPlaceKey(botId: String, projectId: String?): String =
        "draft:$botId:${projectId ?: "none"}"

    fun formatRunningTasksLabel(count: Int): String =
        if (count == 1) "1 task running" else "$count tasks running"
}

object PinnedBotsPolicy {
    fun toggle(current: List<String>, botId: String): List<String> =
        if (botId in current) current.filterNot { it == botId } else current + botId

    fun encode(ids: List<String>): String =
        ids.asSequence().filter { it.isNotBlank() }.distinct().joinToString("\n")

    fun decode(raw: String?): List<String> =
        raw.orEmpty()
            .split('\n')
            .asSequence()
            .map { it.trim() }
            .filter { it.isNotEmpty() }
            .distinct()
            .toList()
}

/** What the screen reads off the core's model list. The rules of the list are the core's. */
object ModelSelector {
    fun find(list: ModelList, modelId: String): ModelOption? =
        list.groups.firstNotNullOfOrNull { group -> group.models.find { it.id == modelId } }

    /**
     * The effort beside the model's name, or null for none: the model has no effort setting.
     * [option] is null while the models are not listed: then nothing says a model has none.
     */
    fun nameEffort(effort: Effort, option: ModelOption?): String? =
        if (option != null && option.efforts.isEmpty()) null else Formatting.effortLabel(effort)

    /**
     * The level at the right of a model's row, or null for none: the one that the model remembers.
     * A draft has sent nothing yet, so the model that it holds shows the draft's level instead;
     * [held] is null outside a draft.
     */
    fun rowEffort(option: ModelOption, inUseId: String, held: Effort?): Effort? =
        if (held != null && option.id == inUseId && option.efforts.isNotEmpty()) held else option.lastEffort
}

/** The core's model preferences as one string: one entry per line, its fields split by tabs. */
object ModelPrefsPolicy {
    private const val EDITED = "edited"
    private const val KEPT = "kept"
    private const val EFFORT = "effort"

    fun encode(prefs: ModelPrefs): String {
        val kept = prefs.kept?.let { ids -> listOf(EDITED) + ids.map { "$KEPT\t$it" } }.orEmpty()
        val efforts = prefs.efforts.map { (id, effort) -> "$EFFORT\t$id\t${effort.name}" }
        return (kept + efforts).joinToString("\n")
    }

    fun decode(raw: String?): ModelPrefs? {
        if (raw == null) return null
        val entries = raw.split('\n').map { it.split('\t') }
        val kept = entries.filter { it.size == 2 && it[0] == KEPT }.map { it[1] }
        val efforts = entries.filter { it.size == 3 && it[0] == EFFORT }.mapNotNull { entry ->
            Effort.entries.firstOrNull { it.name == entry[2] }?.let { entry[1] to it }
        }
        return ModelPrefs(
            kept = kept.takeIf { listOf(EDITED) in entries },
            efforts = efforts.toMap(),
        )
    }
}

enum class TranscriptEmptyState {
    NONE,
    LOADING,
    EMPTY,
}

object TranscriptEmptyPolicy {
    const val SETTLE_DELAY_MS = 2_500L

    fun resolve(
        itemCount: Int,
        hasStatus: Boolean,
        isGateway: Boolean,
        conversationId: String,
        settledEmpty: Boolean,
    ): TranscriptEmptyState {
        if (itemCount > 0 || hasStatus) return TranscriptEmptyState.NONE
        if (!isGateway || conversationId.startsWith("chat:")) return TranscriptEmptyState.EMPTY
        return if (settledEmpty) TranscriptEmptyState.EMPTY else TranscriptEmptyState.LOADING
    }
}

object TranscriptScrollPolicy {
    const val AT_BOTTOM_SLOP_DP = 16
    const val LOAD_OLDER_THRESHOLD_SCREENS = 2

    fun isAtBottom(
        firstVisibleItemIndex: Int,
        firstVisibleItemScrollOffset: Int,
        slopPx: Int,
    ): Boolean = firstVisibleItemIndex == 0 && firstVisibleItemScrollOffset <= slopPx

    /**
     * Estimates how many pixels the viewport is scrolled above the newest item (index 0 in a
     * reverseLayout LazyColumn).
     */
    fun distanceFromBottomPx(
        firstVisibleItemIndex: Int,
        firstVisibleItemScrollOffset: Int,
        itemKeysInLayoutOrder: List<Any>,
        knownItemHeightsByKey: Map<Any, Int>,
        averageVisibleItemHeightPx: Int,
    ): Int = distanceFromBottomPx(
        firstVisibleItemIndex = firstVisibleItemIndex,
        firstVisibleItemScrollOffset = firstVisibleItemScrollOffset,
        itemCount = itemKeysInLayoutOrder.size,
        keyAtLayoutIndex = { idx -> itemKeysInLayoutOrder[idx] },
        knownItemHeightsByKey = knownItemHeightsByKey,
        averageVisibleItemHeightPx = averageVisibleItemHeightPx,
    )

    fun distanceFromBottomPx(
        firstVisibleItemIndex: Int,
        firstVisibleItemScrollOffset: Int,
        itemCount: Int,
        keyAtLayoutIndex: (Int) -> Any?,
        knownItemHeightsByKey: Map<Any, Int>,
        averageVisibleItemHeightPx: Int,
    ): Int {
        if (firstVisibleItemIndex <= 0) {
            return firstVisibleItemScrollOffset.coerceAtLeast(0)
        }
        var distance = firstVisibleItemScrollOffset.coerceAtLeast(0)
        val fallback = averageVisibleItemHeightPx.coerceAtLeast(0)
        val limit = firstVisibleItemIndex.coerceAtMost(itemCount)
        for (i in 0 until limit) {
            val key = keyAtLayoutIndex(i)
            val h = if (key != null) knownItemHeightsByKey[key] ?: fallback else fallback
            distance += h.coerceAtLeast(0)
        }
        return distance
    }

    fun shouldShowGoToBottom(
        distanceFromBottomPx: Int,
        viewportHeightPx: Int,
    ): Boolean = viewportHeightPx > 0 && distanceFromBottomPx >= viewportHeightPx

    /**
     * Estimates how many pixels remain above the top edge of the viewport (towards the oldest item
     * at the highest layout index of a reverseLayout LazyColumn).
     */
    fun distanceFromTopPx(
        lastVisibleItemIndex: Int,
        lastVisibleItemOffset: Int,
        lastVisibleItemSize: Int,
        viewportEndOffset: Int,
        lastContentItemIndex: Int,
        keyAtLayoutIndex: (Int) -> Any?,
        knownItemHeightsByKey: Map<Any, Int>,
        averageVisibleItemHeightPx: Int,
    ): Int {
        if (lastContentItemIndex < 0) return 0
        var distance = (lastVisibleItemOffset + lastVisibleItemSize - viewportEndOffset).coerceAtLeast(0)
        val fallback = averageVisibleItemHeightPx.coerceAtLeast(0)
        val start = (lastVisibleItemIndex + 1).coerceAtLeast(0)
        for (i in start..lastContentItemIndex) {
            val key = keyAtLayoutIndex(i)
            val h = if (key != null) knownItemHeightsByKey[key] ?: fallback else fallback
            distance += h.coerceAtLeast(0)
        }
        return distance
    }

    fun shouldLoadOlder(
        hasOlder: Boolean,
        isLoadingOlder: Boolean,
        distanceFromTopPx: Int,
        viewportHeightPx: Int,
    ): Boolean = hasOlder &&
        !isLoadingOlder &&
        viewportHeightPx > 0 &&
        distanceFromTopPx <= viewportHeightPx * LOAD_OLDER_THRESHOLD_SCREENS

    /**
     * Returns the scrollBy delta (in reverseLayout LazyColumn coordinates) needed to align the top
     * edge of the target item with [viewportTopEdgePx].
     *
     * Negative delta scrolls towards newer items (index 0, clamping naturally at the newest message
     * when the target fits in the last screen). Positive delta scrolls towards older items (needed
     * when a single unread reply is taller than the viewport).
     */
    fun firstUnreadScrollDeltaPx(
        targetItemOffsetPx: Int,
        targetItemSizePx: Int,
        viewportTopEdgePx: Int,
    ): Float = ((targetItemOffsetPx + targetItemSizePx) - viewportTopEdgePx).toFloat()
}

enum class ComposerActionMode {
    SEND,
    STEER,
    STOP,
    SAVE,
}

data class ComposerUiState(
    val mode: ComposerActionMode,
    val placeholder: String,
    val showQueueButton: Boolean,
    val showMicButton: Boolean,
    val showActionButton: Boolean,
    val actionEnabled: Boolean,
)

object ComposerPolicy {
    /** The grey line of the composer: a choice not taken, else that the last turn fell back. */
    fun greyLine(refusal: String?, composer: Composer): String? =
        refusal ?: composer.fallback.takeIf { composer.confirm == null }

    fun resolve(
        botName: String,
        turnRunning: Boolean,
        request: Request?,
        isEditingQueued: Boolean,
        hasText: Boolean,
        hasAttachments: Boolean = false,
        submitting: Boolean = false,
        /** The text is a skill or a command: in a running turn it waits for its end. */
        waits: Boolean = false,
    ): ComposerUiState {
        val hasContent = hasText || hasAttachments
        val steering = !isEditingQueued && request == null && turnRunning
        val mode = when {
            isEditingQueued -> ComposerActionMode.SAVE
            steering && hasContent -> ComposerActionMode.STEER
            steering -> ComposerActionMode.STOP
            else -> ComposerActionMode.SEND
        }
        val placeholder = when {
            isEditingQueued -> "Edit queued message"
            steering -> "Steer $botName"
            else -> "Message $botName"
        }
        // What waits cannot steer, so the one button says Queue. With files the send queues both.
        val queuesOnly = steering && waits && hasText && !hasAttachments
        val showActionButton =
            !queuesOnly && (submitting || mode != ComposerActionMode.SEND || hasContent)
        val showMicButton = !submitting && !isEditingQueued && !hasText && !hasAttachments
        return ComposerUiState(
            mode = mode,
            placeholder = placeholder,
            showQueueButton = steering && hasText && !hasAttachments,
            showMicButton = showMicButton,
            showActionButton = showActionButton,
            actionEnabled = !submitting && showActionButton,
        )
    }
}

object DraftPlacePolicy {
    fun resolvePlaceForBotChange(
        currentProjectName: String?,
        targetBot: BotRow,
    ): PlaceRef {
        val matched = if (currentProjectName != null) {
            targetBot.projects.firstOrNull { it.id != null && it.name == currentProjectName }
        } else {
            null
        }
        return PlaceRef(botId = targetBot.id, projectId = matched?.id)
    }

    fun namedProjects(bot: BotRow): List<uniffi.ortzi_core.ProjectRow> =
        bot.projects.filter { it.id != null }

    fun projectCountLabel(count: Int): String = when (count) {
        0 -> "no projects"
        1 -> "1 project"
        else -> "$count projects"
    }

    fun botAccessibilityLabel(botName: String): String = "Bot: $botName. Change"

    fun projectAccessibilityLabel(projectName: String?): String =
        "Project: ${projectName ?: "No project"}. Change"

    fun defaultPlace(places: Places, roster: Roster?): PlaceRef? {
        places.recent.firstOrNull()?.let { return PlaceRef(it.botId, it.projectId) }
        places.all.firstOrNull()?.let { return PlaceRef(it.botId, it.projectId) }
        roster?.bots?.firstOrNull()?.let { bot ->
            return PlaceRef(bot.id, bot.projects.firstOrNull()?.id)
        }
        return null
    }
}

object TranscriptTimeDragMath {
    const val MAX_REVEAL_DP: Float = 64f
    const val EDGE_GUARD_DP: Float = 24f
    const val DRAG_SLOP_DP: Float = 10f
    const val RELEASE_ANIM_MS: Int = 200

    fun isInLeftEdgeGuard(downX: Float, edgeGuardPx: Float): Boolean =
        downX <= edgeGuardPx

    fun shouldYieldToVerticalScroll(dx: Float, dy: Float, slopPx: Float): Boolean =
        abs(dy) > slopPx && abs(dy) >= abs(dx)

    fun shouldStartLeftDrag(dx: Float, dy: Float, slopPx: Float): Boolean =
        dx < -slopPx && abs(dx) > abs(dy)

    /**
     * Maps a raw horizontal drag delta [dx] (negative when dragging left) to a smooth,
     * resistance-damped leftward translation in `[-maxRevealPx, 0f]`.
     */
    fun computeTranslationX(dx: Float, maxRevealPx: Float): Float {
        if (dx >= 0f || maxRevealPx <= 0f) return 0f
        val pull = -dx
        val revealed = maxRevealPx * (1f - exp(-pull / maxRevealPx))
        return -revealed.coerceIn(0f, maxRevealPx)
    }

    fun revealAlpha(translationX: Float, maxRevealPx: Float): Float {
        if (translationX >= 0f || maxRevealPx <= 0f) return 0f
        return ((-translationX) / (maxRevealPx * 0.45f)).coerceIn(0f, 1f)
    }
}
