package com.uesteibar.ortzi.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.delay

/** The longest wait before the day is read again, so a changed clock or time zone is noticed. */
private const val DAY_CHECK_MS = 60_000L

/** The day it is here, and the time zone that says so. */
internal data class DayClock(val today: LocalDate, val zone: ZoneId)

private fun readDayClock(nowMs: Long): DayClock {
    val zone = ZoneId.systemDefault()
    return DayClock(Formatting.localDay(nowMs, zone), zone)
}

/** Changes as local midnight passes, and is read again when the screen comes back. */
@Composable
internal fun rememberDayClock(now: () -> Long = System::currentTimeMillis): DayClock {
    val owner = LocalLifecycleOwner.current
    val first = remember { readDayClock(now()) }
    val clock by produceState(first, owner) {
        owner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                value = readDayClock(now())
                delay(Formatting.millisUntilNextDay(now(), value.zone).coerceAtMost(DAY_CHECK_MS))
            }
        }
    }
    return clock
}

/** Quiet centred words above the first message of a day. */
@Composable
internal fun DaySeparator(label: String, modifier: Modifier = Modifier) {
    Text(
        text = label,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = OrtziWeights.MediumStrong,
        color = OrtziColors.Ink3,
        textAlign = TextAlign.Center,
        modifier = modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 26.dp),
    )
}
