package com.uesteibar.ortzi

import android.accessibilityservice.AccessibilityServiceInfo
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.test.ext.junit.rules.ActivityScenarioRule
import androidx.test.platform.app.InstrumentationRegistry
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext

/** [effectContext] can hold a `MotionDurationScale`, as the system's setting for animations does. */
@OptIn(ExperimentalTestApi::class)
fun createDemoComposeRule(
    effectContext: CoroutineContext = EmptyCoroutineContext,
): AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    return AndroidComposeTestRule(
        activityRule = ActivityScenarioRule(MainActivity.demoIntent(context)),
        effectContext = effectContext,
        activityProvider = { rule ->
            var activity: MainActivity? = null
            rule.scenario.onActivity { activity = it }
            checkNotNull(activity) { "Activity was not launched" }
        },
    )
}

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

/** What a row says of its pictures when it is read aloud: its sign is one of them. */
fun ComposeTestRule.spokenOn(rowTag: String): List<String> =
    onNodeWithTag(rowTag).fetchSemanticsNode().config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
