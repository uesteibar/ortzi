package com.uesteibar.ortzi

import android.os.Bundle
import android.text.InputType
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import androidx.compose.ui.autofill.ContentDataType
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.height
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

/** Made up. It stands for a key, a password and a code. */
private const val VALUE = "made-up-7f3a"
private const val CARD = "request_card"
private const val WITH_TASKS = "s_mer378"
private const val WITH_APPROVAL = "s_mer377"

/** A card of every kind that the gateway can put to him. The demo brings each on a message. */
@RunWith(AndroidJUnit4::class)
class OrtziRequestCardTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    private fun ask(what: String) {
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { shown("composer_input") }
        rule.onNodeWithTag("composer_input").performTextInput("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { shown(CARD) }
        Espresso.closeSoftKeyboard()
    }

    private val state get() = (rule.activity.application as OrtziApp).ortziState

    /** The same, in the chat that is open, once the turn of the last card is over. */
    private fun askHere(what: String) {
        rule.waitUntil(10_000) { state.conversation?.composer?.turnRunning == false }
        rule.onNodeWithTag("composer_input").performTextInput("ask $what")
        rule.onNodeWithContentDescription("Send").performClick()
        rule.waitUntil(5_000) { shown(CARD) }
        Espresso.closeSoftKeyboard()
    }

    private fun receipts(text: String) =
        state.conversation?.items.orEmpty().count { (it.body as? ItemBody.Receipt)?.text == text }

    private fun receipt(text: String) {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("$text ·", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    /** All that another app with access to the screen can read off it. */
    private fun everythingSaid(): String {
        fun words(node: AccessibilityNodeInfo?): String {
            if (node == null) return ""
            val own = listOf(node.text, node.contentDescription, node.hintText, node.stateDescription)
            return own.joinToString(" ") + (0 until node.childCount).joinToString(" ") { words(node.getChild(it)) }
        }
        val screen = InstrumentationRegistry.getInstrumentation().uiAutomation
        var said = ""
        // The tree follows the screen a moment later. The composer names the bot on every screen here.
        rule.waitUntil(10_000) {
            said = words(screen.rootInActiveWindow)
            said.contains("Civic")
        }
        return said
    }

    private fun aMaskedFieldTakes(title: String, label: String, receipt: String) {
        rule.onNodeWithText(title).assertIsDisplayed()
        val field = rule.onNodeWithTag("secret_input")
        assertTrue(
            "$label is masked",
            field.fetchSemanticsNode().config.getOrNull(SemanticsProperties.Password) != null,
        )
        assertEquals(
            listOf(label),
            field.fetchSemanticsNode().config[SemanticsProperties.ContentDescription],
        )
        field.performTextInput(VALUE)
        assertFalse("the value can be read off the screen", everythingSaid().contains(VALUE))
        assertEquals(
            "no password manager is offered the value",
            ContentDataType.None,
            field.fetchSemanticsNode().config.getOrNull(SemanticsProperties.ContentDataType),
        )
        val before = receipts(receipt)
        field.performImeAction()
        // Two cards leave the same receipt, so a new one is waited for.
        rule.waitUntil(5_000) { receipts(receipt) > before }
        receipt(receipt)
        assertFalse("the value can be read after it went", everythingSaid().contains(VALUE))
        assertFalse("the card has gone", shown(CARD))
    }

    private fun theKeyboardIsAskedForNoSuggestions() {
        rule.onNodeWithTag("secret_input").performClick()
        rule.waitForIdle()
        val info = EditorInfo()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            // `Activity.currentFocus` is a value a test sets on Robolectric, so the window is asked.
            rule.activity.window.decorView.findFocus().onCreateInputConnection(info)
        }
        assertEquals(
            InputType.TYPE_TEXT_VARIATION_PASSWORD,
            info.inputType and InputType.TYPE_MASK_VARIATION,
        )
        assertEquals(0, info.inputType and InputType.TYPE_TEXT_FLAG_AUTO_CORRECT)
        Espresso.closeSoftKeyboard()
    }

    @Test
    fun everyMaskedFieldSendsWhatIsTypedIntoIt_andAKeyCanBeSkipped() {
        ask("key")
        theKeyboardIsAskedForNoSuggestions()
        aMaskedFieldTakes("Civic needs an API key", "Value", "Key sent")
        for ((kind, title, label, receipt) in listOf(
            listOf("sudo", "Civic needs the sudo password", "Password", "Password sent"),
            listOf("unlock", "Unlock Bitwarden", "Master password", "Password sent"),
            listOf("code", "Civic needs a one-time code", "Code", "Code sent"),
        )) {
            askHere(kind)
            aMaskedFieldTakes(title, label, receipt)
        }
        askHere("key")
        rule.onNodeWithText("EXAMPLE_API_KEY").assertIsDisplayed()
        rule.onNodeWithText("Saved on the gateway. The bot does not see it.").assertIsDisplayed()
        rule.onNodeWithText("Skip").performClick()
        receipt("Skipped")
    }

    /** What the system saves of the screen must not hold the value, so it does not come back. */
    @Test
    fun maskedField_isNotSavedWithTheScreen() {
        ask("sudo")
        rule.onNodeWithTag("secret_input").performTextInput(VALUE)
        val saved = Bundle()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            InstrumentationRegistry.getInstrumentation().callActivityOnSaveInstanceState(rule.activity, saved)
        }
        val parcel = android.os.Parcel.obtain()
        parcel.writeBundle(saved)
        val bytes = parcel.marshall()
        parcel.recycle()
        assertFalse(String(bytes, Charsets.UTF_16LE).contains(VALUE))
        assertFalse(String(bytes, 1, bytes.size - 1, Charsets.UTF_16LE).contains(VALUE))
        assertFalse(String(bytes, Charsets.UTF_8).contains(VALUE))

        rule.activityRule.scenario.recreate()
        rule.waitUntil(5_000) { shown("secret_input") }
        assertFalse(everythingSaid().contains(VALUE))
        rule.onNodeWithText("Password").assertIsDisplayed()
    }

    @Test
    fun login_needsANameAndAPassword() {
        ask("login")
        rule.onNodeWithText("https://example.com").assertIsDisplayed()
        rule.onNodeWithText("Save login").performScrollTo().assertIsNotEnabled()
        rule.onNodeWithTag("login_name").performTextInput("someone@example.com")
        rule.onNodeWithText("Save login").assertIsNotEnabled()
        rule.onNodeWithTag("login_password").performTextInput(VALUE)
        val said = everythingSaid()
        assertTrue("the name is no secret", said.contains("someone@example.com"))
        assertFalse(said.contains(VALUE))
        Espresso.closeSoftKeyboard()
        rule.onNodeWithText("Save login").performScrollTo().assertIsEnabled().performClick()
        receipt("Login sent")
    }

    @Test
    fun longChoices_showAllTheirText() {
        ask("long")
        val choices = rule.onAllNodes(
            hasClickAction() and hasAnyAncestor(hasTestTag(CARD)) and hasText(" the ", substring = true),
        ).fetchSemanticsNodes()
        assertEquals(2, choices.size)
        for (node in choices) {
            val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            val text = rule.onNodeWithText(node.config[SemanticsProperties.Text].first().text, useUnmergedTree = true)
            text.fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult]
                .action!!.invoke(layouts)
            assertTrue("it wraps", layouts.single().lineCount > 1)
            assertFalse("nothing is cut", layouts.single().hasVisualOverflow)
        }
        rule.onNodeWithText("A redacted excerpt", substring = true).performClick()
        receipt("Answered: A redacted excerpt and the reason. This is faster to triage, but some private text can leave the store.")
    }

    @Test
    fun tallCard_scrollsInsideItselfAndLeavesTheComposer() {
        ask("tall")
        rule.onNodeWithTag("composer_input").assertIsDisplayed()
        rule.onNodeWithText("Which of these steps goes first?").assertIsDisplayed()
        rule.onNodeWithText("Step 9.", substring = true).performScrollTo().assertIsDisplayed()
        rule.onNodeWithTag("composer_input").assertIsDisplayed()
        rule.onNodeWithText("Step 9.", substring = true).performClick()
        receipt("Answered: Step 9. Move this part first, run its checks, and leave the other parts as they are until it is done.")
    }

    @Test
    fun closedTaskList_takesOnlyItsLineFromATallCard() {
        rule.runOnUiThread { state.openConversation(WITH_TASKS) }
        rule.waitUntil(5_000) { state.conversation?.id == WITH_TASKS }
        rule.onNodeWithContentDescription("Stop the turn").performClick()
        rule.waitUntil(5_000) { state.conversation?.composer?.turnRunning == false }
        rule.runOnUiThread {
            state.updateDraft(WITH_TASKS, "ask tall")
            state.submitComposer(WITH_TASKS)
        }
        rule.waitUntil(5_000) { shown(CARD) }

        rule.onNodeWithTag("tasks_toggle").assertIsDisplayed()
        rule.onNodeWithTag("composer_input").assertIsDisplayed()
        val card = rule.onNodeWithTag(CARD).getBoundsInRoot()
        val screen = rule.onNodeWithTag("chat_screen").getBoundsInRoot()
        assertTrue("the card has ${card.height} of ${screen.height}", card.height > screen.height / 2)
    }

    @Test
    fun severalChoices_goTogetherWithSend() {
        ask("many")
        val send = rule.onNodeWithText("Send")
        send.assertIsNotEnabled()
        rule.onNodeWithText("Linux").performClick().assertIsOn()
        rule.onNodeWithText("Android").performClick().assertIsOn()
        rule.onNodeWithText("Android").performClick().assertIsOff()
        rule.onNodeWithText("macOS").performClick()
        send.assertIsEnabled().performClick()
        receipt("Answered: macOS, Linux")
    }

    @Test
    fun severalQuestions_comeOneAfterAnother() {
        ask("three")
        rule.onNodeWithText("1 of 3", substring = true).assertIsDisplayed()
        // A day line of the chat can read "Tuesday" too: only the choice takes a click.
        rule.onNode(hasText("Tuesday") and hasClickAction()).performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("2 of 3", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("question_input").performTextInput("That we meet at ten")
        rule.onNodeWithTag("question_input").performImeAction()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasText("3 of 3", substring = true)).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.onNodeWithText("Juno").performClick()
        rule.onNodeWithText("Send").performClick()
        receipt("Answered: Juno")
    }

    /** What he can press or type into on the card, from the top. */
    private fun offered(): List<String> = rule.onAllNodes(hasClickAction() and hasAnyAncestor(hasTestTag(CARD)))
        .fetchSemanticsNodes().map { node ->
            node.config.getOrNull(SemanticsProperties.ContentDescription)?.first()
                ?: node.config[SemanticsProperties.Text].first().text
        }

    @Test
    fun everyKind_showsItsTitleAndWhatAnswersIt() {
        val kinds = listOf(
            Triple("key", "Civic needs an API key", listOf("Value", "Send the answer", "Skip")),
            Triple("sudo", "Civic needs the sudo password", listOf("Password", "Send the answer", "Skip")),
            Triple("unlock", "Unlock Bitwarden", listOf("Master password", "Send the answer", "Skip")),
            Triple("code", "Civic needs a one-time code", listOf("Code", "Send the answer", "Skip")),
            Triple("login", "Civic wants to save a login", listOf("Email or user name", "Password", "Save login", "Skip")),
            Triple(
                "many",
                "Which platforms get the change?",
                listOf("Android", "macOS", "Linux", "Another answer", "Send the answer", "Send"),
            ),
            Triple("edit", "Civic wants to edit a file", listOf("Allow once", "Deny")),
            Triple("other", "Civic is waiting for you", emptyList()),
        )
        for ((index, kind) in kinds.withIndex()) {
            val (what, title, actions) = kind
            if (index == 0) ask(what) else askHere(what)
            rule.onNodeWithText(title).assertIsDisplayed()
            rule.onNode(hasContentDescription("Needs you") and hasAnyAncestor(hasTestTag(CARD))).assertIsDisplayed()
            assertEquals(what, actions, offered())
            // The last of them ends the card, so that the next one can come.
            val last = actions.lastOrNull() ?: continue
            if (what == "many") rule.onNodeWithText("Linux").performClick()
            rule.onNodeWithText(last).performClick()
            rule.waitUntil(5_000) { !shown(CARD) }
        }
    }

    @Test
    fun approvalOfACommand_allowsOnceFirstAndDeniesLast_andEveryTargetIs48Dp() {
        rule.runOnUiThread { state.openConversation(WITH_APPROVAL) }
        rule.waitUntil(5_000) { shown(CARD) }
        assertEquals(listOf("Allow once", "Always in this session", "Deny"), offered())

        val density = rule.activity.resources.displayMetrics.density
        val small = rule.onAllNodes(hasClickAction() and !hasSetTextAction()).fetchSemanticsNodes()
            .filter { it.layoutInfo.width / density < 47.9f || it.layoutInfo.height / density < 47.9f }
        assertTrue("$small", small.isEmpty())
    }

    @Test
    fun approvalOfAnEditAndAnUnknownRequest_offerOnlyWhatCanBeAnswered() {
        ask("edit")
        rule.onNodeWithText("Civic wants to edit a file").assertIsDisplayed()
        rule.onNodeWithText("+ Ask before a release and before a tag.", substring = true).assertIsDisplayed()
        assertEquals(listOf("Allow once", "Deny"), offered())
        rule.onNodeWithText("Deny").performClick()
        receipt("Denied")

        // A request that Ortzi does not know says where to answer it, and offers nothing.
        askHere("other")
        rule.onNodeWithText("Civic is waiting for you").assertIsDisplayed()
        rule.onNodeWithText("Ortzi cannot show this request. Answer it in the official app.").assertIsDisplayed()
        assertEquals(emptyList<String>(), offered())
    }
}
