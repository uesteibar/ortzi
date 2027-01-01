package com.uesteibar.ortzi

import android.content.Intent
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import org.junit.Rule

/** What the tests of [OrtziAttachmentTest] share, on the JVM and on the emulator. */
abstract class AttachmentScreen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected fun textShare(text: String, title: String? = null): Intent =
        Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, text)
            title?.let { putExtra(Intent.EXTRA_SUBJECT, it) }
        }

    protected fun waitForText(text: String) {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText(text)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    protected fun assertNothingHeld() {
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("share_banner")).assertCountEquals(0)
    }
}
