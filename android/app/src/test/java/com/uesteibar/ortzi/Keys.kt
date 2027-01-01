package com.uesteibar.ortzi

import android.os.Looper
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import android.view.WindowManager
import android.view.inspector.WindowInspector
import org.robolectric.Shadows.shadowOf

/**
 * The window a phone would give the focus: the top one that takes it. Robolectric leaves the focus
 * with the activity when a sheet or a menu comes up over it.
 */
fun focusedWindow(): View = WindowInspector.getGlobalWindowViews().last {
    (it.layoutParams as WindowManager.LayoutParams).flags and WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE == 0
}

/**
 * One event of a key, to the window that has the focus: what the window does with a real one, less
 * the keyboard. Instrumentation cannot send it, because the test runs on the main thread.
 */
fun sendKey(event: KeyEvent) {
    val window = focusedWindow()
    if (!window.dispatchKeyEventPreIme(event)) window.dispatchKeyEvent(event)
    shadowOf(Looper.getMainLooper()).idle()
}

/** Types [text] on a real keyboard. */
fun sendText(text: String) {
    val events = checkNotNull(KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD).getEvents(text.toCharArray()))
    events.forEach(::sendKey)
}

/** A key of a real keyboard goes down and comes up. */
fun sendKeyDownUp(code: Int) {
    sendKey(KeyEvent(KeyEvent.ACTION_DOWN, code))
    sendKey(KeyEvent(KeyEvent.ACTION_UP, code))
}
