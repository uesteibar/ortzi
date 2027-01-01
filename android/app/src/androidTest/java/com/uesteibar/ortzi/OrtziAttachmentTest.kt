package com.uesteibar.ortzi

import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAttachmentTest : AttachmentScreen() {
    @Test
    fun shareThatStartsTheApp_isHeld_andARecreationDoesNotBringItBack() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val share = textShare("https://example.org").setClass(context, MainActivity::class.java)

        ActivityScenario.launch<MainActivity>(share).use { started ->
            waitForText("1 link to send: choose a chat")
            rule.onNodeWithTag("share_discard").performClick()
            assertNothingHeld()

            started.recreate()

            assertNothingHeld()
        }
    }
}
