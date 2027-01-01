package com.uesteibar.ortzi

import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry

private val device get() = InstrumentationRegistry.getInstrumentation()

/** One event of a key, as a keyboard gives it, to the window that has the focus. */
fun sendKey(event: KeyEvent) = device.sendKeySync(event)

/** Types [text] on a real keyboard. */
fun sendText(text: String) = device.sendStringSync(text)

/** A key of a real keyboard goes down and comes up. */
fun sendKeyDownUp(code: Int) = device.sendKeyDownUpSync(code)
