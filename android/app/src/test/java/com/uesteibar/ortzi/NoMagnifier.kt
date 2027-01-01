package com.uesteibar.ortzi

import android.widget.Magnifier
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements

/**
 * Robolectric draws no magnifier, and the system's own throws when a selection takes it away.
 * robolectric.properties puts this in its place for every test.
 */
@Implements(Magnifier::class)
class NoMagnifier {
    @Implementation
    fun show(sourceCenterX: Float, sourceCenterY: Float) = Unit

    @Implementation
    fun show(sourceCenterX: Float, sourceCenterY: Float, magnifierCenterX: Float, magnifierCenterY: Float) = Unit

    @Implementation
    fun update() = Unit

    @Implementation
    fun dismiss() = Unit
}
