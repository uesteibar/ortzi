package com.uesteibar.ortzi

import android.os.Looper
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Approval
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.VoiceNote
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

@RunWith(AndroidJUnit4::class)
class OrtziAsyncCoreTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    @Test
    fun draftScreen_staysUsableWhileCreateSessionWaits_refusalKeepsDraftText_andSuccessOpensSession() {
        val entered = AtomicReference(CountDownLatch(1))
        val release = AtomicReference(CountDownLatch(1))
        val shouldRefuse = AtomicBoolean(true)
        val ranOnMainThread = AtomicBoolean(false)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun createSession(
                        place: PlaceRef,
                        text: String,
                        modelId: String?,
                        effort: Effort?,
                        voice: VoiceNote?,
                        attachments: List<Attachment>,
                        approval: Approval?,
                    ): String {
                        if (Looper.myLooper() == Looper.getMainLooper()) {
                            ranOnMainThread.set(true)
                        }
                        entered.get().countDown()
                        release.get().await(15, TimeUnit.SECONDS)
                        if (shouldRefuse.get()) {
                            throw OrtziException.Refused("The gateway did not answer")
                        }
                        return delegate.createSession(place, text, modelId, effort, voice, attachments, approval)
                    }
                }
            }
        }

        // Open a draft for Orbit › Meridian
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("project_plus_orbit:p_meridian")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        val prompt = "Check slow gateway session creation"
        rule.onNodeWithTag("composer_input").performTextInput(prompt)
        Espresso.closeSoftKeyboard()
        rule.onNodeWithTag("composer_action").performClick()

        // createSession runs off the main thread; send button shows work in progress
        assertTrue("Expected createSession to start", entered.get().await(5, TimeUnit.SECONDS))
        assertFalse("createSession must not run on the main thread", ranOnMainThread.get())
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("composer_sending_spinner"), useUnmergedTree = true)
                .fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("composer_action").assertIsNotEnabled()

        // Screen stays completely usable while createSession is waiting (e.g. open/close model sheet)
        rule.onNodeWithTag("model_chip").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("model_sheet")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithTag("composer_sending_spinner", useUnmergedTree = true).assertIsDisplayed()

        // Release refusal -> reason shows in snackbar and draft keeps its text
        release.get().countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_snackbar")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("composer_sending_spinner"), useUnmergedTree = true)
                    .fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("The gateway did not answer").assertIsDisplayed()
        rule.onNodeWithTag("draft_screen").assertIsDisplayed()
        rule.onNodeWithText(prompt).assertIsDisplayed()
        rule.onNodeWithTag("composer_action").assertIsEnabled()

        // Retry with success -> waits off-main, then opens the created session
        entered.set(CountDownLatch(1))
        release.set(CountDownLatch(1))
        shouldRefuse.set(false)
        rule.onNodeWithTag("composer_action").performClick()
        assertTrue("Expected second createSession to start", entered.get().await(5, TimeUnit.SECONDS))
        assertFalse("createSession must not run on the main thread", ranOnMainThread.get())
        rule.onNodeWithTag("composer_sending_spinner", useUnmergedTree = true).assertIsDisplayed()

        release.get().countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onAllNodes(hasText(prompt)).assertCountEquals(2)
    }

    @Test
    fun twoSendsInOrder_reachCoreInSameOrderOffMainThread() {
        val firstEntered = CountDownLatch(1)
        val releaseFirst = CountDownLatch(1)
        val allSent = CountDownLatch(2)
        val received = Collections.synchronizedList(mutableListOf<String>())
        val anyOnMain = AtomicBoolean(false)

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun send(
                        conversationId: String,
                        text: String,
                        voice: VoiceNote?,
                        attachments: List<Attachment>,
                    ) {
                        if (Looper.myLooper() == Looper.getMainLooper()) {
                            anyOnMain.set(true)
                        }
                        if (text == "First ordered message") {
                            firstEntered.countDown()
                            releaseFirst.await(10, TimeUnit.SECONDS)
                        }
                        received.add(text)
                        delegate.send(conversationId, text, voice, attachments)
                        allSent.countDown()
                    }
                }
            }
        }

        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("chat_screen")).fetchSemanticsNodes().isNotEmpty()
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.updateDraft("c_civic", "First ordered message")
            st.submitComposer("c_civic")
            st.updateDraft("c_civic", "Second ordered message")
            st.submitComposer("c_civic")
        }

        assertTrue("First send should reach core worker", firstEntered.await(5, TimeUnit.SECONDS))
        releaseFirst.countDown()
        assertTrue("Both sends should reach core", allSent.await(5, TimeUnit.SECONDS))
        assertFalse("send must never run on the main thread", anyOnMain.get())
        assertEquals(listOf("First ordered message", "Second ordered message"), received)

        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("Second ordered message")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("First ordered message").assertIsDisplayed()
        rule.onNodeWithText("Second ordered message").assertIsDisplayed()
    }
}
