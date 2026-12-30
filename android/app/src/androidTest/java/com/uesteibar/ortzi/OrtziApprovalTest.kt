package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Approval
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.VoiceNote
import java.util.concurrent.CopyOnWriteArrayList

/** The shield of the composer and its sheet, against the fixture backend. */
@RunWith(AndroidJUnit4::class)
class OrtziApprovalTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val asked = CopyOnWriteArrayList<Pair<String, Approval>>()
    private val made = CopyOnWriteArrayList<Approval?>()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun onMain(block: () -> Unit) {
        InstrumentationRegistry.getInstrumentation().runOnMainSync(block)
    }

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun exists(tag: String) =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    private fun await(tag: String) = rule.waitUntil(5_000) { exists(tag) }

    private fun awaitGone(tag: String) = rule.waitUntil(5_000) { !exists(tag) }

    private fun awaitShield(spoken: String) = rule.waitUntil(5_000) {
        rule.onAllNodes(hasTestTag("approval_chip") and hasContentDescription(spoken))
            .fetchSemanticsNodes().isNotEmpty()
    }

    private fun recordCalls() = onMain {
        appState().wrapCoreForTest { delegate ->
            object : CoreClient by delegate {
                override fun setApproval(conversationId: String, approval: Approval) {
                    asked.add(conversationId to approval)
                    delegate.setApproval(conversationId, approval)
                }

                override fun createSession(
                    place: PlaceRef,
                    text: String,
                    modelId: String?,
                    effort: Effort?,
                    voice: VoiceNote?,
                    attachments: List<Attachment>,
                    approval: Approval?,
                ): String {
                    made.add(approval)
                    return delegate.createSession(place, text, modelId, effort, voice, attachments, approval)
                }
            }
        }
    }

    private fun openById(conversationId: String) {
        await("home_list")
        onMain { appState().openConversation(conversationId) }
        await("chat_screen")
    }

    private fun openDraft() {
        await("home_list")
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        await("project_plus_orbit:p_meridian")
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        await("draft_screen")
        Espresso.closeSoftKeyboard()
    }

    private fun openApprovals() {
        rule.onNodeWithTag("approval_chip").performClick()
        await("approval_sheet")
    }

    private fun take(choice: String) {
        rule.onNodeWithTag("approval_$choice").performClick()
        awaitGone("approval_sheet")
    }

    private fun title(text: String) =
        rule.onNodeWithTag("approval_title", useUnmergedTree = true).assertTextContains(text)

    @Test
    fun aSessionOffersAskAndOffAndAPickIsSentForThatChat() {
        recordCalls()
        openById("s_mer378")
        awaitShield("Approvals: Ask")
        rule.onNodeWithTag("approval_chip")
            .assertContentDescriptionEquals("Approvals: Ask")
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)

        openApprovals()
        title("Approvals · this chat")
        rule.onNodeWithTag("approval_ask").assertIsSelected().assertTextContains("As Orbit is set: Smart")
        rule.onNodeWithTag("approval_off").assertTextContains("Run without asking, in this chat only")
        captureScreenshot("approvals_session.png")
        take("off")

        rule.waitUntil(5_000) { asked.isNotEmpty() }
        assertEquals(listOf("s_mer378" to Approval.OFF), asked.toList())
    }

    @Test
    fun theBotChatOffersTheThreeModesOfTheBot() {
        openById("c_orbit")
        awaitShield("Approvals: Smart")

        openApprovals()
        title("Approvals · every chat of Orbit")
        rule.onNodeWithTag("approval_manual").assertTextContains("Ask before every risky action")
        rule.onNodeWithTag("approval_smart").assertIsSelected()
        rule.onNodeWithTag("approval_off").assertTextContains("Run without asking")
        captureScreenshot("approvals_bot_chat.png")
    }

    @Test
    fun aSessionOfABotSetToOffShowsOffAndCannotAsk() {
        openById("s_q4")
        awaitShield("Approvals: Off")

        openApprovals()
        rule.onNodeWithTag("approval_ask")
            .assertIsNotEnabled()
            .assertTextContains("Ledger is set to Off. Change it in its bot chat.")
        rule.onNodeWithTag("approval_off").assertIsSelected()
        captureScreenshot("approvals_off_bot.png")
    }

    @Test
    fun aDraftStartsOnAskAndItsChoiceGoesWithTheNewSession() {
        recordCalls()
        openDraft()
        awaitShield("Approvals: Ask")

        openApprovals()
        take("off")
        awaitShield("Approvals: Off")

        rule.onNodeWithTag("composer_input").performTextInput("Sweep the logs")
        rule.onNodeWithTag("composer_action").performClick()
        await("chat_screen")
        rule.waitUntil(5_000) { made.isNotEmpty() }
        assertEquals(listOf<Approval?>(Approval.OFF), made.toList())
        assertEquals(emptyList<Pair<String, Approval>>(), asked.toList())
    }
}
