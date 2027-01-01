package com.uesteibar.ortzi

import android.app.Activity
import android.app.Application
import android.app.Application.ActivityLifecycleCallbacks
import android.os.Bundle
import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import androidx.compose.ui.platform.ViewRootForTest
import androidx.core.content.FileProvider
import androidx.test.core.app.ApplicationProvider
import androidx.test.espresso.IdlingRegistry
import androidx.test.espresso.IdlingResource
import java.time.Duration
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import org.robolectric.Shadows.shadowOf
import org.robolectric.util.ReflectionHelpers
import org.robolectric.util.ReflectionHelpers.ClassParameter

private const val STEP_MS = 16L

/**
 * Robolectric lays a dialog with a text field out and leaves Compose's own layout of it pending, so a
 * wait for idle never ends. Espresso asks this after it has run what was posted, and it finishes that
 * layout.
 */
private object PendingLayouts : IdlingResource {
    override fun getName() = "compose-layouts"

    override fun isIdleNow(): Boolean {
        WindowInspector.getGlobalWindowViews().flatMap(::composeRoots)
            .filter { it.hasPendingMeasureOrLayout }
            .forEach { it.measureAndLayoutForTest() }
        return true
    }

    override fun registerIdleTransitionCallback(callback: IdlingResource.ResourceCallback) = Unit

    private fun composeRoots(view: View): List<ViewRootForTest> = when {
        view is ViewRootForTest -> listOf(view)
        view is ViewGroup -> (0 until view.childCount).flatMap { composeRoots(view.getChildAt(it)) }
        else -> emptyList()
    }
}

/**
 * On a phone the app runs while a test waits. Robolectric runs it only when a test asks, and its clock
 * does not move by itself. This runs the app and moves its clock as far as Compose's test clock goes,
 * so that `waitUntil` also brings what the app does later. It is the effect context of the rule.
 */
fun appTime(): CoroutineContext = UnconfinedTestDispatcher().also { dispatcher ->
    IdlingRegistry.getInstance().register(PendingLayouts)
    val clock = CoroutineScope(dispatcher).launch {
        while (true) {
            delay(STEP_MS)
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(STEP_MS))
        }
    }
    // Compose's test environment runs what is left of the scheduler, so the clock must end with the app.
    ApplicationProvider.getApplicationContext<Application>().registerActivityLifecycleCallbacks(
        object : ActivityLifecycleCallbacks {
            override fun onActivityDestroyed(activity: Activity) {
                // The activity that the rule runs: `MainActivity`, or the empty one of a Compose rule.
                if (!activity.isChangingConfigurations) clock.cancel()
            }

            override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = Unit
            override fun onActivityStarted(activity: Activity) = Unit
            override fun onActivityResumed(activity: Activity) = Unit
            override fun onActivityPaused(activity: Activity) = Unit
            override fun onActivityStopped(activity: Activity) = Unit
            override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit
        },
    )
}

/**
 * What a phone does by itself before the app starts. It starts every test in a new process, and the
 * tests of the JVM share one, so this forgets what the libraries keep from the test before:
 * `FileProvider` keeps that test's folders. It also reads `android:enableOnBackInvokedCallback` from
 * the manifest, which Robolectric does not, and without it no callback over the screen hears Back.
 */
fun startAsOnAPhone() {
    ReflectionHelpers.getStaticField<MutableMap<*, *>>(FileProvider::class.java, "sCache").clear()
    ReflectionHelpers.callInstanceMethod<Unit>(
        ApplicationProvider.getApplicationContext<Application>().applicationInfo,
        "setEnableOnBackInvokedCallback",
        ClassParameter.from(Boolean::class.javaPrimitiveType, true),
    )
}
