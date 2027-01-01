package com.uesteibar.ortzi

import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * What the shell does around the roster that the core kept from the last run. The demo keeps
 * nothing, so the start itself is proven against a rig gateway, in [OrtziRigTest].
 */
@RunWith(AndroidJUnit4::class)
class OrtziKeptTest : KeptScreen() {
    @Test
    fun disconnectDeletesWhatWasKept() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val kept = File(context.noBackupFilesDir, KEPT_FILE)
        kept.writeText("{}")
        KeystoreCredentialsStore(context).save(
            StoredGateway("http://127.0.0.1:1", GatewayAuth.Password("owner", "test-password")),
        )
        onMain { app.recreateStateForRestart() }
        rule.activityRule.scenario.recreate()
        waitFor("home_list")

        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        waitFor("gateway_sheet")
        rule.onNodeWithTag("gateway_disconnect").performClick()
        waitFor("connect_screen")

        rule.waitUntil(5_000) { !kept.exists() }
    }

    @Test
    fun disconnectBeforeTheCoreIsThereDeletesWhatWasKept() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val kept = File(context.noBackupFilesDir, KEPT_FILE)
        kept.writeText("{}")
        KeystoreCredentialsStore(context).save(
            StoredGateway("http://127.0.0.1:1", GatewayAuth.Password("owner", "test-password")),
        )

        // In one turn of the main thread, so the core of this start cannot be posted back yet.
        onMain {
            app.recreateStateForRestart()
            appState().disconnect()
        }

        rule.waitUntil(5_000) { !kept.exists() }
    }
}
