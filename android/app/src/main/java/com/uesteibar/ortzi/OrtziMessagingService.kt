package com.uesteibar.ortzi

import android.content.Context
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

/**
 * Receives encrypted Web Push payloads (`data.p`) over FCM and shows, replaces or clears
 * notifications per conversation (`docs/push.md`, section 4).
 */
class OrtziMessagingService : FirebaseMessagingService() {
    override fun onMessageReceived(message: RemoteMessage) {
        val dataP = message.data["p"]?.takeIf { it.isNotBlank() } ?: return
        val store = resolveKeyStore(this)
        val identity = store.load() ?: return
        PushNotifications.handleEncrypted(this, dataP, identity)
    }

    override fun onNewToken(token: String) {
        val trimmed = token.trim()
        if (trimmed.isEmpty()) return
        val store = resolveKeyStore(this)
        try {
            store.saveFcmToken(trimmed)
        } catch (_: Throwable) {
        }
        (application as? OrtziApp)?.onNewFcmToken(trimmed)
    }

    companion object {
        @Volatile
        internal var keyStoreOverrideForTest: PushKeyStore? = null

        private fun resolveKeyStore(context: Context): PushKeyStore {
            keyStoreOverrideForTest?.let { return it }
            (context.applicationContext as? OrtziApp)?.pushKeyStore?.let { return it }
            return KeystorePushKeyStore(context.applicationContext)
        }
    }
}
