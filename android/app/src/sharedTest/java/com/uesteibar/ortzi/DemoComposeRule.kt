package com.uesteibar.ortzi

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
    startAsOnAPhone()
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    return AndroidComposeTestRule(
        activityRule = ActivityScenarioRule(MainActivity.demoIntent(context)),
        effectContext = appTime() + effectContext,
        activityProvider = { rule ->
            var activity: MainActivity? = null
            rule.scenario.onActivity { activity = it }
            checkNotNull(activity) { "Activity was not launched" }
        },
    )
}

/** What a row says of its pictures when it is read aloud: its sign is one of them. */
fun ComposeTestRule.spokenOn(rowTag: String): List<String> =
    onNodeWithTag(rowTag).fetchSemanticsNode().config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
