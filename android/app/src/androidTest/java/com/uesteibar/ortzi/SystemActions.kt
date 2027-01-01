package com.uesteibar.ortzi

import android.accessibilityservice.AccessibilityServiceInfo
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.platform.app.InstrumentationRegistry

/** Presses an action of the system, such as "Copy" over selected text. False when it is not there. */
fun clickSystemAction(label: String): Boolean {
    val uiAuto = InstrumentationRegistry.getInstrumentation().uiAutomation
    uiAuto.serviceInfo = uiAuto.serviceInfo?.apply {
        flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
    }
    val roots = buildList {
        uiAuto.windows.mapNotNullTo(this) { it.root }
        uiAuto.rootInActiveWindow?.let { add(it) }
    }
    for (root in roots) {
        val matches = root.findAccessibilityNodeInfosByText(label)
        for (node in matches) {
            val textMatches = node.text?.toString()?.equals(label, ignoreCase = true) == true
            val descMatches = node.contentDescription?.toString()?.equals(label, ignoreCase = true) == true
            if (textMatches || descMatches) {
                var target: AccessibilityNodeInfo? = node
                while (target != null && !target.isClickable) {
                    target = target.parent
                }
                if (target != null && target.performAction(AccessibilityNodeInfo.ACTION_CLICK)) {
                    return true
                }
            }
        }
    }
    return false
}
