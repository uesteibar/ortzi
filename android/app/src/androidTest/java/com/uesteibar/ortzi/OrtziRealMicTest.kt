package com.uesteibar.ortzi

import android.Manifest
import android.util.Log
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The real recorder with real sound. It needs an emulator whose microphone the host feeds:
 * `just android-audio-test`. The host turns the sound on and off when the test logs
 * [SOUND_ON] and [SOUND_OFF].
 */
@RunWith(AndroidJUnit4::class)
class OrtziRealMicTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun levels(): List<Float> {
        var levels = emptyList<Float>()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val state = (rule.activity.application as OrtziApp).ortziState
            levels = state.voiceRecording?.levels.orEmpty()
        }
        return levels
    }

    @Test
    fun realRecorder_barsStayLowInSilenceAndFollowTheSound() {
        assumeTrue(
            "Needs the sound-enabled emulator: run `just android-audio-test`",
            InstrumentationRegistry.getArguments().getString("ortzi_real_mic") == "true",
        )
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        instrumentation.uiAutomation.grantRuntimePermission(
            instrumentation.targetContext.packageName,
            Manifest.permission.RECORD_AUDIO,
        )
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_mic").performClick()

        // The host starts this test with the sound off.
        rule.waitUntil(10_000) { levels().isNotEmpty() }
        Thread.sleep(2_000)
        val silence = levels().takeLast(RECENT)
        Log.i(TAG, "silence $silence")
        assertTrue("Silence is not low: $silence", silence.all { it <= LOW })

        Log.i(TAG, SOUND_ON)
        rule.waitUntil(15_000) { levels().takeLast(RECENT).any { it >= HIGH } }
        Thread.sleep(3_000)
        val sound = levels().takeLast(SOUND_BARS)
        Log.i(TAG, "sound $sound")
        assertTrue("Loud sound does not rise: $sound", sound.max() >= HIGH)
        // The test sound has syllables far softer than its loudest: the bars must show that.
        assertTrue("Soft and loud look alike: $sound", sound.min() <= SOFT)

        Log.i(TAG, SOUND_OFF)
        rule.waitUntil(15_000) { levels().takeLast(RECENT).all { it <= LOW } }
        Log.i(TAG, "silence again ${levels().takeLast(RECENT)}")
        rule.onNodeWithTag("voice_discard").performClick()
    }

    private companion object {
        const val TAG = "OrtziRealMicTest"
        const val SOUND_ON = "SOUND_ON"
        const val SOUND_OFF = "SOUND_OFF"
        const val RECENT = 8
        const val SOUND_BARS = 20
        const val LOW = 0.15f
        const val HIGH = 0.6f
        const val SOFT = 0.4f
    }
}
