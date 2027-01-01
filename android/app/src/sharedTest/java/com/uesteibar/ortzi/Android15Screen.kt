package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule

/** What the tests of [OrtziAndroid15Test] share, on the JVM and on the emulator. */
abstract class Android15Screen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    protected fun captureShot(fileName: String) {
        val pfd = InstrumentationRegistry.getInstrumentation()
            .uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$fileName")
        pfd.use {
            ParcelFileDescriptor.AutoCloseInputStream(it).readBytes()
        }
    }
}
