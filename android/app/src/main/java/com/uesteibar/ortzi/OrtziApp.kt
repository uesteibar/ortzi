package com.uesteibar.ortzi

import android.app.Application
import android.content.pm.ApplicationInfo
import android.os.StrictMode
import java.io.File
import kotlin.concurrent.thread

class OrtziApp : Application() {
    @Volatile
    private var _ortziState: OrtziState? = null

    override fun onCreate() {
        super.onCreate()
        thread(name = "ortzi-captures") {
            Captures.removeOld(File(cacheDir, Captures.DIRECTORY), System.currentTimeMillis())
        }
        if ((applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0) {
            StrictMode.setThreadPolicy(
                StrictMode.ThreadPolicy.Builder()
                    .detectCustomSlowCalls()
                    .detectNetwork()
                    .detectDiskReads()
                    .detectDiskWrites()
                    .penaltyLog()
                    .build(),
            )
        }
    }

    val ortziState: OrtziState
        get() = _ortziState ?: synchronized(this) {
            _ortziState ?: OrtziState(this).also { _ortziState = it }
        }

    /** A test's state in place of the app's own, so that the activity starts on it. */
    internal fun useStateForTest(state: OrtziState) {
        synchronized(this) {
            _ortziState?.shutdown()
            _ortziState = state
        }
    }

    /**
     * Replaces the in-memory state and core with a fresh instance reading stored credentials and
     * SharedPreferences, simulating a full app restart.
     */
    fun recreateStateForRestart() {
        synchronized(this) {
            _ortziState?.shutdown()
            _ortziState = OrtziState(this)
        }
    }
}
