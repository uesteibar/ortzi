package com.uesteibar.ortzi

import android.app.Application

class OrtziApp : Application() {
    @Volatile
    private var _ortziState: OrtziState? = null

    val ortziState: OrtziState
        get() = _ortziState ?: synchronized(this) {
            _ortziState ?: OrtziState(this).also { _ortziState = it }
        }

    /** Replaces the in-memory state and core with a fresh instance reading SharedPreferences. */
    fun recreateStateForRestart() {
        synchronized(this) {
            _ortziState = OrtziState(this)
        }
    }
}
