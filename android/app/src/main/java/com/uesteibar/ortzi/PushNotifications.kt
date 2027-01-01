package com.uesteibar.ortzi

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import uniffi.ortzi_core.PushKind
import uniffi.ortzi_core.PushPayload
import uniffi.ortzi_core.decodePushPayload

/**
 * Notification channels, rendering, grouping, replacement, silencing and clearing for incoming
 * Web Push payloads (`docs/push.md`, section 4).
 */
object PushNotifications {
    const val CHANNEL_NEEDS_YOU = "ortzi_needs_you"
    const val CHANNEL_BOT_REPLIES = "ortzi_bot_replies"
    const val GROUP_KEY = "com.uesteibar.ortzi.PUSH"
    const val NOTIF_ID_CONVERSATION = 1001
    const val NOTIF_ID_SUMMARY = 1000
    const val SUMMARY_TAG = "ortzi_summary"

    const val ACTION_OPEN_PUSH = "com.uesteibar.ortzi.OPEN_PUSH"
    const val EXTRA_CONVERSATION_ID = "com.uesteibar.ortzi.PUSH_CONVERSATION_ID"
    const val EXTRA_KIND = "com.uesteibar.ortzi.PUSH_KIND"

    fun ensureChannels(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        val needsYou = NotificationChannel(
            CHANNEL_NEEDS_YOU,
            "Needs you",
            NotificationManager.IMPORTANCE_HIGH,
        ).apply {
            description = "Approvals, questions, and other prompts waiting for you"
        }
        val replies = NotificationChannel(
            CHANNEL_BOT_REPLIES,
            "Bot replies",
            NotificationManager.IMPORTANCE_DEFAULT,
        ).apply {
            description = "New replies in bot chats"
        }
        nm.createNotificationChannel(needsYou)
        nm.createNotificationChannel(replies)
    }

    /**
     * Decrypts a base64url `data.p` payload with [identity] and applies it. Unknown `v`, `type`,
     * or `kind`, or ciphertext that does not decrypt, silently does nothing.
     */
    fun handleEncrypted(context: Context, dataP: String, identity: PushIdentity): Boolean {
        val payload = decodePushPayload(dataP, identity.privateKey, identity.auth) ?: return false
        handlePayload(context, payload)
        return true
    }

    fun handlePayload(context: Context, payload: PushPayload) {
        when (payload) {
            is PushPayload.Show -> show(context, payload)
            is PushPayload.Clear -> clearConversation(context, payload.conversation)
        }
    }

    fun channelFor(kind: PushKind): String = when (kind) {
        PushKind.REPLY -> CHANNEL_BOT_REPLIES
        PushKind.APPROVAL,
        PushKind.QUESTION,
        PushKind.SUDO,
        PushKind.SECRET,
        PushKind.VAULT,
        -> CHANNEL_NEEDS_YOU
    }

    fun tapIntent(context: Context, conversationId: String, kind: PushKind? = null): Intent =
        Intent(context, MainActivity::class.java).apply {
            action = ACTION_OPEN_PUSH
            putExtra(EXTRA_CONVERSATION_ID, conversationId)
            if (kind != null) putExtra(EXTRA_KIND, kind.name)
            flags = Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
        }

    private fun tapPendingIntent(context: Context, conversationId: String, kind: PushKind): PendingIntent =
        PendingIntent.getActivity(
            context,
            conversationId.hashCode(),
            tapIntent(context, conversationId, kind),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun summaryPendingIntent(context: Context): PendingIntent {
        val intent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
        }
        return PendingIntent.getActivity(
            context,
            NOTIF_ID_SUMMARY,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    private fun show(context: Context, payload: PushPayload.Show) {
        ensureChannels(context)
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        val channelId = channelFor(payload.kind)
        val title = contentTitle(payload)
        val sub = subText(payload)

        val builder = NotificationCompat.Builder(context, channelId)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle(title)
            .setContentText(payload.text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(payload.text))
            .setWhen(payload.at)
            .setShowWhen(true)
            .setAutoCancel(true)
            .setGroup(GROUP_KEY)
            .setGroupAlertBehavior(NotificationCompat.GROUP_ALERT_CHILDREN)
            .setSilent(!payload.alert)
            .setContentIntent(tapPendingIntent(context, payload.conversation, payload.kind))
            .setCategory(
                if (payload.kind == PushKind.REPLY) {
                    NotificationCompat.CATEGORY_MESSAGE
                } else {
                    NotificationCompat.CATEGORY_STATUS
                },
            )
            .setPriority(
                if (payload.kind == PushKind.REPLY) {
                    NotificationCompat.PRIORITY_DEFAULT
                } else {
                    NotificationCompat.PRIORITY_HIGH
                },
            )
        if (sub != null) {
            builder.setSubText(sub)
        }
        if (payload.count > 1u) {
            builder.setNumber(payload.count.toInt())
        }

        nm.notify(payload.conversation, NOTIF_ID_CONVERSATION, builder.build())
        postOrUpdateSummary(context, nm, channelId)
    }

    fun clearConversation(context: Context, conversationId: String) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        nm.cancel(conversationId, NOTIF_ID_CONVERSATION)
        val remaining = activeConversationCount(nm, excludingTag = conversationId)
        if (remaining == 0) {
            nm.cancel(SUMMARY_TAG, NOTIF_ID_SUMMARY)
        } else {
            postOrUpdateSummary(context, nm, CHANNEL_BOT_REPLIES, countOverride = remaining)
        }
    }

    private fun activeConversationCount(nm: NotificationManager, excludingTag: String? = null): Int {
        return try {
            nm.activeNotifications.count { sbn ->
                sbn.id == NOTIF_ID_CONVERSATION && (excludingTag == null || sbn.tag != excludingTag)
            }
        } catch (_: Throwable) {
            0
        }
    }

    private fun postOrUpdateSummary(
        context: Context,
        nm: NotificationManager,
        channelId: String,
        countOverride: Int? = null,
    ) {
        val count = countOverride ?: activeConversationCount(nm).coerceAtLeast(1)
        val summaryText = if (count == 1) "1 conversation" else "$count conversations"
        val summary = NotificationCompat.Builder(context, channelId)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle("Ortzi")
            .setContentText(summaryText)
            .setGroup(GROUP_KEY)
            .setGroupSummary(true)
            .setGroupAlertBehavior(NotificationCompat.GROUP_ALERT_CHILDREN)
            .setSilent(true)
            .setAutoCancel(true)
            .setContentIntent(summaryPendingIntent(context))
            .build()
        nm.notify(SUMMARY_TAG, NOTIF_ID_SUMMARY, summary)
    }

    private fun contentTitle(payload: PushPayload.Show): String {
        val base = when (payload.kind) {
            PushKind.REPLY -> payload.bot
            PushKind.APPROVAL -> "${payload.bot} wants approval"
            PushKind.QUESTION -> "${payload.bot} asks"
            PushKind.SUDO -> "${payload.bot} needs sudo"
            PushKind.SECRET -> "${payload.bot} needs a secret"
            PushKind.VAULT -> "${payload.bot} needs vault access"
        }
        return if (payload.kind != PushKind.REPLY && payload.count > 1u) {
            "$base (${payload.count})"
        } else {
            base
        }
    }

    private fun subText(payload: PushPayload.Show): String? {
        return when {
            payload.kind == PushKind.REPLY -> {
                if (payload.count > 1u) "${payload.count} unread" else null
            }
            payload.botChat -> "Bot chat"
            payload.title.isNotBlank() -> payload.title
            else -> null
        }
    }
}
