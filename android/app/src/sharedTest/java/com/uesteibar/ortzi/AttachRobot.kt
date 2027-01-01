package com.uesteibar.ortzi

import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick

/** Taps the paperclip and then Files, which is what the paperclip alone used to do. */
internal fun ComposeTestRule.attachFromFiles() {
    onNodeWithTag("composer_attach").performClick()
    awaitShown("attach_files")
    onNodeWithTag("attach_files").performClick()
}
