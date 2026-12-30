package com.uesteibar.ortzi.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.OrtziColors

/** The gateway's question on a change of the model, in its own words, with one quiet yes. */
@Composable
internal fun ConfirmLine(text: String, onUse: () -> Unit) {
    Row(
        verticalAlignment = Alignment.Bottom,
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 4.dp, top = 8.dp),
    ) {
        // A long sentence of terms is scrolled: all of it can be read before the yes.
        Column(
            modifier = Modifier
                .weight(1f)
                .heightIn(max = 144.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            Text(
                text = text,
                fontSize = 13.sp,
                lineHeight = 18.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.testTag("composer_model_question"),
            )
        }
        QuietButton("Use it", onUse, Modifier.testTag("composer_model_confirm"), horizontalPadding = 12.dp)
    }
}
