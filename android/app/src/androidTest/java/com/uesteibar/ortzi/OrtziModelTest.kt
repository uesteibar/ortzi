package com.uesteibar.ortzi

import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.runner.RunWith

/** The composer's name and the model and effort of its one sheet, against the fixture backend. */
@RunWith(AndroidJUnit4::class)
class OrtziModelTest : ModelScreen() {
    @Test
    fun aTapOnAModelOfTheSheetUsesItAndTheEffortFollows() {
        openSession()
        rule.openControls()

        rule.onNodeWithTag("controls_model_$FABLE").performClick()

        rule.waitUntil(5_000) { rule.sliderLevel() == "X-high" }
        rule.onNodeWithTag("controls_model_$FABLE").assertIsSelected()
        rule.closeControls()
        awaitName("Fable 5.2", "X-high")
    }
}
