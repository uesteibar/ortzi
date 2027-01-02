package com.uesteibar.ortzi

import android.accessibilityservice.AccessibilityServiceInfo
import android.app.UiAutomation
import android.graphics.Rect
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.test.platform.app.InstrumentationRegistry

/**
 * Presses an action of the system, such as "Copy" over selected text, and waits until the system no
 * longer offers it. The toolbar is on offer for a moment after a press: a press for the next
 * selection that comes then lands on the old one and does nothing.
 */
fun ComposeTestRule.pressSystemAction(label: String) {
    waitUntil(5_000) { systemActions(label).any { it.performAction(AccessibilityNodeInfo.ACTION_CLICK) } }
    waitUntil(5_000) { systemActions(label).isEmpty() }
}

/** Where on the screen the system offers [label]; null while it does not. */
fun placeOfSystemAction(label: String): Rect? =
    systemActions(label).firstOrNull()?.let { Rect().also(it::getBoundsInScreen) }

/** The test's view of the screen, with every window of the system in it. */
internal fun automationOfAllWindows(): UiAutomation =
    InstrumentationRegistry.getInstrumentation().uiAutomation.also { automation ->
        automation.serviceInfo = automation.serviceInfo?.apply {
            flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
        }
    }

/** What can be clicked that says [label], in every window of the system. */
private fun systemActions(label: String): List<AccessibilityNodeInfo> {
    val uiAuto = automationOfAllWindows()
    val roots = buildList {
        uiAuto.windows.mapNotNullTo(this) { it.root }
        uiAuto.rootInActiveWindow?.let { add(it) }
    }
    return roots
        .flatMap { it.findAccessibilityNodeInfosByText(label) }
        .filter { node ->
            node.text?.toString()?.equals(label, ignoreCase = true) == true ||
                node.contentDescription?.toString()?.equals(label, ignoreCase = true) == true
        }
        .mapNotNull { node -> generateSequence(node) { it.parent }.firstOrNull { it.isClickable } }
}
