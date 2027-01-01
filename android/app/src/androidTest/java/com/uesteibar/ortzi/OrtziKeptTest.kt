package com.uesteibar.ortzi

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.Roster
import java.io.File

/**
 * What the shell does around the roster that the core kept from the last run. The demo keeps
 * nothing, so the start itself is proven against a rig gateway, in [OrtziRigTest].
 */
@RunWith(AndroidJUnit4::class)
class OrtziKeptTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val app: OrtziApp get() = rule.activity.application as OrtziApp

    private fun appState(): OrtziState = app.ortziState

    private fun onMain(block: () -> Unit) =
        InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

    private fun shows(tag: String) =
        rule.onAllNodes(hasTestTag(tag), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    private fun waitFor(tag: String, shown: Boolean = true) =
        rule.waitUntil(5_000) { shows(tag) == shown }

    private fun waitForText(text: String) = rule.waitUntil(5_000) {
        rule.onAllNodes(hasText(text), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()
    }

    private fun deliver(change: (Roster) -> Roster) {
        rule.runOnIdle {
            appState().deliverRosterAsCoreForTest(change(checkNotNull(appState().roster)))
        }
    }

    private fun say(state: ConnectionState) =
        deliver { it.copy(connection = Connection(state = state, message = null)) }

    /** The core answers no open with a chat, and refuses it once [gone] says so. */
    private fun holdChats(gone: () -> Boolean = { false }) {
        onMain {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun openConversation(conversationId: String) {
                        if (gone()) throw OrtziException.NotFound(conversationId)
                    }
                }
            }
        }
    }

    @Test
    fun aChatThatWaitsForTheGatewaySaysSoWhileOffline() {
        waitFor("home_list")
        holdChats()
        rule.runOnIdle { appState().openConversation(SESSION) }
        waitFor("chat_loading")

        say(ConnectionState.RETURNING)
        waitFor("return_sign")
        waitForText(LOADING)

        say(ConnectionState.OFFLINE)
        waitForText(WAITS)

        say(ConnectionState.ONLINE)
        waitForText(LOADING)
    }

    @Test
    fun aChatThatTheGatewayNoLongerHasGivesWayToTheList() {
        waitFor("home_list")
        var gone = false
        holdChats { gone }
        rule.runOnIdle { appState().openConversation(SESSION) }
        waitFor("chat_loading")

        gone = true
        deliver { roster ->
            roster.copy(
                bots = roster.bots.map { bot ->
                    bot.copy(
                        projects = bot.projects.map { project ->
                            project.copy(sessions = project.sessions.filter { it.conversationId != SESSION })
                        },
                    )
                },
            )
        }

        waitFor("home_list")
        rule.runOnIdle { assertNull(appState().openConversationId) }
    }

    @Test
    fun disconnectDeletesWhatWasKept() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val kept = File(context.noBackupFilesDir, KEPT_FILE)
        kept.writeText("{}")
        KeystoreCredentialsStore(context).save(
            StoredGateway("http://127.0.0.1:1", GatewayAuth.Password("owner", "test-password")),
        )
        onMain { app.recreateStateForRestart() }
        rule.activityRule.scenario.recreate()
        waitFor("home_list")

        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        waitFor("gateway_sheet")
        rule.onNodeWithTag("gateway_disconnect").performClick()
        waitFor("connect_screen")

        rule.waitUntil(5_000) { !kept.exists() }
    }

    @Test
    fun disconnectBeforeTheCoreIsThereDeletesWhatWasKept() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val kept = File(context.noBackupFilesDir, KEPT_FILE)
        kept.writeText("{}")
        KeystoreCredentialsStore(context).save(
            StoredGateway("http://127.0.0.1:1", GatewayAuth.Password("owner", "test-password")),
        )

        // In one turn of the main thread, so the core of this start cannot be posted back yet.
        onMain {
            app.recreateStateForRestart()
            appState().disconnect()
        }

        rule.waitUntil(5_000) { !kept.exists() }
    }

    private companion object {
        /** A session of the fixture. */
        const val SESSION = "s_mer378"
        const val LOADING = "Loading messages…"
        const val WAITS = "This chat opens when the gateway answers."

        /** The core's own name for it. */
        const val KEPT_FILE = "roster.json"
    }
}
