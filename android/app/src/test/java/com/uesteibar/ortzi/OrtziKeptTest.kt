package com.uesteibar.ortzi

import androidx.compose.ui.test.hasText
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.Roster

/**
 * What the shell does around the roster that the core kept from the last run. The demo keeps
 * nothing, so the start itself is proven against a rig gateway, in [OrtziRigTest].
 */
@RunWith(AndroidJUnit4::class)
class OrtziKeptTest : KeptScreen() {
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
}
