package com.uesteibar.ortzi

import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertContentDescriptionContains
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Approval
import uniffi.ortzi_core.Attachment
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.VoiceNote
import java.util.concurrent.CopyOnWriteArrayList

/** The approvals of the composer's sheet and the crossed shield of Off, against the fixture backend. */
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
        rule.awaitShown("home_list")
        onMain { appState().openConversation(conversationId) }
        rule.awaitShown("chat_screen")
    }

    private fun openDraft() {
        rule.awaitShown("home_list")
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.awaitShown("project_plus_orbit:p_meridian")
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.awaitShown("draft_screen")
        Espresso.closeSoftKeyboard()
    }

    private fun row(choice: String) = rule.onNodeWithTag("controls_approval_$choice").performScrollTo()

    private fun detail() = rule.onNodeWithTag("controls_approval_detail").performScrollTo()

    private fun title(text: String) =
        rule.onNodeWithTag("controls_approval_title", useUnmergedTree = true).assertTextContains(text)

    private fun awaitSelected(choice: String) = rule.waitUntil(5_000) {
        rule.onAllNodes(hasTestTag("controls_approval_$choice") and androidx.compose.ui.test.isSelected())
            .fetchSemanticsNodes().isNotEmpty()
    }

    @Test
    fun aSessionOffersAskAndOffAndAPickIsSentForThatChat() {
        recordCalls()
        openById("s_mer378")

        rule.openComposer()
        rule.onNodeWithTag("composer_name")
            .assertContentDescriptionEquals("Model Opus 5.6, effort High, approvals Ask")
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
        assertFalse("Ask shows no mark", rule.shows("composer_name_off"))

        rule.openControls()
        title("Approvals · this chat")
        row("ask").assertIsSelected().assertTextEquals("Ask")
        detail().assertTextEquals("As Orbit is set: Smart")
        row("off").assertTextEquals("Off").assertHeightIsAtLeast(48.dp)
        captureScreenshot("approvals_session.png")

        row("off").performClick()
        awaitSelected("off")
        detail().assertTextEquals("Run without asking, in this chat only")
        assertEquals(listOf("s_mer378" to Approval.OFF), asked.toList())
        assertEquals("the sheet closed on a choice", true, rule.shows("controls_sheet"))
    }

    @Test
    fun theBotChatOffersTheThreeModesOfTheBot() {
        openById("c_orbit")

        rule.openControls()
        title("Approvals · every chat of Orbit")
        row("manual").assertTextEquals("Manual")
        row("smart").assertIsSelected()
        row("off").assertTextEquals("Off")
        detail().assertTextEquals("Judge each action, ask when in doubt")
        captureScreenshot("approvals_bot_chat.png")
    }

    @Test
    fun aSessionOfABotSetToOffShowsOffAndCannotAsk() {
        openById("s_q4")
        rule.awaitShown("composer_off")
        rule.onNodeWithTag("composer_off")
            .assertContentDescriptionEquals("Approvals: Off")
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)

        rule.onNodeWithTag("composer_off").performClick()
        rule.awaitShown("controls_sheet")

        row("ask").assertIsNotEnabled()
        row("off").assertIsSelected()
        detail().assertTextEquals("Ledger is set to Off. Change it in its bot chat.")
        captureScreenshot("approvals_off_bot.png")
    }

    @Test
    fun aDraftStartsOnAskAndItsChoiceGoesWithTheNewSession() {
        recordCalls()
        openDraft()

        rule.openControls()
        row("ask").assertIsSelected()
        row("off").performClick()
        awaitSelected("off")
        rule.closeControls()
        rule.openComposer()
        rule.onNodeWithTag("composer_name").assertContentDescriptionContains("approvals Off", substring = true)

        rule.onNodeWithTag("composer_input").performTextInput("Sweep the logs")
        rule.onNodeWithTag("composer_action").performClick()
        rule.awaitShown("chat_screen")
        rule.waitUntil(5_000) { made.isNotEmpty() }
        assertEquals(listOf<Approval?>(Approval.OFF), made.toList())
        assertEquals(emptyList<Pair<String, Approval>>(), asked.toList())
    }

    @Test
    fun approvalsThatAreNotReadYetAreSaidSoAndNothingReadsAsAsk() {
        openById("s_mer378")

        onMain {
            val state = appState()
            val conversation = checkNotNull(state.conversation)
            state.applyTestPatches(
                listOf(
                    ConversationPatch(
                        conversationId = conversation.id,
                        revision = conversation.revision + 1UL,
                        change = Change.ComposerChanged(conversation.composer.copy(approvals = null)),
                    ),
                ),
            )
        }
        rule.openControls()

        rule.onNodeWithTag("controls_approval_unknown").performScrollTo().assertTextEquals("Not read yet")
        title("Approvals")
        for (choice in listOf("ask", "off", "manual", "smart")) {
            rule.onAllNodes(hasTestTag("controls_approval_$choice")).assertCountEquals(0)
        }
        rule.closeControls()
        rule.openComposer()
        rule.onNodeWithTag("composer_name")
            .assertContentDescriptionEquals("Model Opus 5.6, effort High")
        assertFalse(rule.shows("composer_off"))
        assertFalse(rule.shows("composer_name_off"))
    }
}
