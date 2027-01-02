package com.uesteibar.ortzi

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationManagerCompat
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging

/**
 * Whether this build and device can receive FCM push notifications.
 */
enum class PushAvailability {
    /** Firebase config, relay URL, and Google Play services are all present. */
    READY,

    /** Built without `google-services.json` or `ORTZI_PUSH_RELAY_URL`. */
    NOT_BUILT_IN,

    /** Device does not have Google Play services available. */
    NO_PLAY_SERVICES,
}

/**
 * Thin platform seam for push capabilities so Robolectric and rig tests can inspect or override
 * Firebase, Play Services, permission state, and relay origin without touching production code.
 */
interface PushEnvironment {
    fun relayUrl(): String
    fun availability(): PushAvailability
    fun notificationsPermitted(): Boolean
    fun needsRuntimePermission(): Boolean
    fun deviceModel(): String
    fun fetchFcmToken(onResult: (String?) -> Unit)
}

class AndroidPushEnvironment(
    context: Context,
) : PushEnvironment {
    private val appContext = context.applicationContext

    override fun relayUrl(): String = BuildConfig.PUSH_RELAY_URL.trim()

    override fun availability(): PushAvailability {
        if (!BuildConfig.PUSH_FIREBASE_CONFIGURED || relayUrl().isBlank()) {
            return PushAvailability.NOT_BUILT_IN
        }
        val playStatus = try {
            GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(appContext)
        } catch (_: Throwable) {
            ConnectionResult.SERVICE_MISSING
        }
        return if (playStatus == ConnectionResult.SUCCESS) {
            PushAvailability.READY
        } else {
            PushAvailability.NO_PLAY_SERVICES
        }
    }

    override fun notificationsPermitted(): Boolean {
        val enabled = try {
            NotificationManagerCompat.from(appContext).areNotificationsEnabled()
        } catch (_: Throwable) {
            true
        }
        if (!enabled) return false
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            appContext.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) ==
                PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
    }

    override fun needsRuntimePermission(): Boolean =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

    override fun deviceModel(): String {
        val manufacturer = Build.MANUFACTURER?.trim().orEmpty()
        val model = Build.MODEL?.trim().orEmpty()
        return when {
            model.isEmpty() -> "Android phone"
            manufacturer.isNotEmpty() && !model.startsWith(manufacturer, ignoreCase = true) ->
                "$manufacturer $model"
            else -> model
        }
    }

    override fun fetchFcmToken(onResult: (String?) -> Unit) {
        try {
            if (FirebaseApp.getApps(appContext).isEmpty()) {
                if (FirebaseApp.initializeApp(appContext) == null) {
                    onResult(null)
                    return
                }
            }
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                onResult(if (task.isSuccessful) task.result?.takeIf { it.isNotBlank() } else null)
            }
        } catch (_: Throwable) {
            onResult(null)
        }
    }
}
