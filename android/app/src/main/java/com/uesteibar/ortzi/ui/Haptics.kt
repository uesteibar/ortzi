package com.uesteibar.ortzi.ui

import android.view.HapticFeedbackConstants
import android.view.View

/** One light tick, the system's own: there is none where touch feedback is switched off. */
internal fun View.tick() {
    performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
}
