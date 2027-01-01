package com.uesteibar.ortzi.baselineprofile

import android.content.Intent
import androidx.benchmark.macro.MacrobenchmarkScope
import androidx.benchmark.macro.junit4.BaselineProfileRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

private const val PACKAGE = "com.uesteibar.ortzi"

/**
 * The journeys that the profile covers: a start, a scroll of the home screen and a chat whose reply
 * streams in. All on the fixture backend (demo mode): no gateway and no real data.
 */
@RunWith(AndroidJUnit4::class)
class BaselineProfileGenerator {
    @get:Rule
    val rule = BaselineProfileRule()

    @Test
    fun start() = rule.collect(PACKAGE) {
        startDemo()
    }

    @Test
    fun scrollAndChat() = rule.collect(PACKAGE) {
        startDemo()

        val home = await(By.scrollable(true))
        home.setGestureMargin(device.displayWidth / 5)
        home.fling(Direction.DOWN)
        // Twice: back to the top even when the way up is shorter than the way down.
        home.fling(Direction.UP)
        home.fling(Direction.UP)
        device.waitForIdle()

        // The bot row of Orbit, by its last line. Its name is also on the "Needs you" card.
        await(By.textStartsWith("Both research reports")).click()
        await(By.clazz("android.widget.EditText")).text = "Give me a short status."
        await(By.desc("Send")).click()
        // The last words of the reply of the fixture, which comes in small chunks.
        await(By.textContains("screens can be built against it"))
        device.waitForIdle()
    }

    private fun MacrobenchmarkScope.startDemo() {
        pressHome()
        startActivityAndWait(
            Intent(Intent.ACTION_MAIN)
                .setClassName(PACKAGE, "$PACKAGE.MainActivity")
                .putExtra("$PACKAGE.DEMO_MODE", true),
        )
        await(By.text("Orbit"))
    }

    private fun MacrobenchmarkScope.await(selector: BySelector): UiObject2 =
        checkNotNull(device.wait(Until.findObject(selector), 15_000)) { "Not on the screen: $selector" }
}
