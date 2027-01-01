package com.uesteibar.ortzi

import androidx.compose.ui.test.junit4.createAndroidComposeRule
import org.junit.Rule

/** What the tests of [OrtziConnectTest] share, on the JVM and on the emulator. */
abstract class ConnectScreen {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()
}
