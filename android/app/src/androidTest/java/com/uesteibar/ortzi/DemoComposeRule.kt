package com.uesteibar.ortzi

import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.test.ext.junit.rules.ActivityScenarioRule
import androidx.test.platform.app.InstrumentationRegistry

fun createDemoComposeRule(): AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    return AndroidComposeTestRule(
        activityRule = ActivityScenarioRule(MainActivity.demoIntent(context)),
        activityProvider = { rule ->
            var activity: MainActivity? = null
            rule.scenario.onActivity { activity = it }
            checkNotNull(activity) { "Activity was not launched" }
        },
    )
}
