package com.uesteibar.ortzi

import android.os.SystemClock
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction

/** How a test reaches the composer's name and the one sheet behind it, as he does: by taps. */

fun ComposeTestRule.shows(tag: String) =
    onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

fun ComposeTestRule.awaitShown(tag: String) = waitUntil(5_000) { shows(tag) }

fun ComposeTestRule.awaitNotShown(tag: String) = waitUntil(5_000) { !shows(tag) }

/**
 * The keyboard slides outside Compose's clock and moves the composer with it: waits until the
 * composer has stood in one place for a moment.
 */
fun ComposeTestRule.awaitStill() {
    var last = onNodeWithTag("composer_box").getUnclippedBoundsInRoot()
    waitUntil(5_000) {
        SystemClock.sleep(STILL_MILLIS)
        val now = onNodeWithTag("composer_box").getUnclippedBoundsInRoot()
        (now == last).also { last = now }
    }
}

private const val STILL_MILLIS = 300L

/** The name stands in the composer once it is open: a composer at rest opens with its field. */
fun AndroidComposeTestRule<*, MainActivity>.openComposer() {
    if (!shows("composer_name")) {
        onNodeWithTag("composer_input").performClick()
        awaitShown("composer_name")
        closeKeyboard()
    }
}

fun AndroidComposeTestRule<*, MainActivity>.openControls() {
    openComposer()
    onNodeWithTag("composer_name").performClick()
    awaitShown("controls_sheet")
}

fun ComposeTestRule.closeControls() {
    closeSheet("controls_sheet")
    awaitNotShown("controls_sheet")
}

/** The model sheet, with its search and "Edit list", over the one sheet. */
fun AndroidComposeTestRule<*, MainActivity>.openAllModels() {
    openControls()
    onNodeWithTag("controls_all_models").performScrollTo().performClick()
    awaitShown("model_sheet")
}

/** What the slider says it holds: the level as TalkBack reads it. */
fun ComposeTestRule.sliderLevel(): String? = onNodeWithTag("controls_effort_slider")
    .fetchSemanticsNode().config.getOrNull(SemanticsProperties.StateDescription)

/** Takes a stop of the slider as TalkBack does: one change, by its place. */
fun ComposeTestRule.takeStop(index: Int) {
    onNodeWithTag("controls_effort_slider")
        .performScrollTo()
        .performSemanticsAction(SemanticsActions.SetProgress) { it(index.toFloat()) }
    waitForIdle()
}
