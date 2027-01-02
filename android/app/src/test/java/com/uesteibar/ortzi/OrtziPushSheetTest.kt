package com.uesteibar.ortzi

import android.os.Looper
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.BotPushSetting
import uniffi.ortzi_core.PushSettingsView

@RunWith(AndroidJUnit4::class)
class OrtziPushSheetTest {
    @get:Rule
    val rule = createDemoComposeRule()

    private fun state(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun openSettings() {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_title")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun fakeEnv(
        availability: PushAvailability = PushAvailability.READY,
        permitted: Boolean = true,
    ): PushEnvironment = object : PushEnvironment {
        override fun relayUrl(): String = "https://relay.example"
        override fun availability(): PushAvailability = availability
        override fun notificationsPermitted(): Boolean = permitted
        override fun needsRuntimePermission(): Boolean = true
        override fun deviceModel(): String = "Pixel 9"
        override fun fetchFcmToken(onResult: (String?) -> Unit) = onResult("test-fcm-token")
    }

    @Test
    fun settingsRowAndNotificationsSheetAllowedToggleLongNameFailedPatchAndAddress() {
        rule.runOnUiThread { state().setPushEnvironmentForTest(fakeEnv(), InMemoryPushKeyStore()) }
        openSettings()
        rule.onNodeWithTag("settings_notifications").assertIsDisplayed()
        rule.onNodeWithTag("settings_notifications_value", useUnmergedTree = true).assertTextEquals("On")

        // Open Notifications sheet
        rule.onNodeWithTag("settings_notifications").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("notifications_sheet")).fetchSemanticsNodes().isNotEmpty()
        }

        // "On this phone" checked by default; toggling turns it off and back on.
        rule.onNodeWithTag("notifications_on_this_phone").assertIsOn()
        rule.onNodeWithTag("notifications_on_this_phone").performClick()
        rule.onNodeWithTag("notifications_on_this_phone").assertIsOff()
        rule.onNodeWithTag("notifications_on_this_phone").performClick()
        rule.onNodeWithTag("notifications_on_this_phone").assertIsOn()

        // Fixture bot states match demo defaults, and pressing toggles sentinel's bot chat.
        rule.onNodeWithTag("notif_chat_sentinel").assertIsOff()
        rule.onNodeWithTag("notif_sessions_sentinel").assertIsOn()
        rule.onNodeWithTag("notif_chat_ledger").assertIsOff()
        rule.onNodeWithTag("notif_sessions_ledger").assertIsOff()

        rule.onNodeWithTag("notif_chat_sentinel").performClick()
        rule.waitUntil(5_000) {
            state().pushSettings?.bots?.firstOrNull { it.botId == "sentinel" }?.botChat == true
        }
        rule.onNodeWithTag("notif_chat_sentinel").assertIsOn()

        // Inject a long bot name and a failed patch error to verify layout bounds and error line.
        val current = state().pushSettings!!
        val withLongAndError = PushSettingsView(
            bots = current.bots.map { bot ->
                when (bot.botId) {
                    "vesta" -> bot.copy(name = "Household paperwork and taxes")
                    "ledger" -> bot.copy(error = "Could not reach the push daemon")
                    else -> bot
                }
            },
            error = null,
        )
        rule.runOnUiThread { state().setPushSettingsForTest(withLongAndError) }
        rule.waitForIdle()

        rule.onNodeWithTag("notif_bot_vesta").performScrollTo().assertIsDisplayed()
        rule.onNodeWithText("Household paperwork and taxes").assertIsDisplayed()
        val density = rule.activity.resources.displayMetrics.density
        val cellNode = rule.onNodeWithTag("notif_sessions_vesta").fetchSemanticsNode()
        assertTrue(
            "Sessions checkbox must remain at least 48dp wide with a long bot name",
            cellNode.layoutInfo.width / density >= 47.9f,
        )
        assertTrue(
            "Sessions checkbox must stay on screen",
            cellNode.boundsInRoot.right <= rule.activity.resources.displayMetrics.widthPixels + 1f,
        )

        // Failed patch keeps ledger off and shows the grey error line.
        rule.onNodeWithTag("notif_bot_error_ledger").performScrollTo().assertIsDisplayed()
        rule.onNodeWithText("Could not reach the push daemon").assertIsDisplayed()
        rule.onNodeWithTag("notif_chat_ledger").assertIsOff()

        // Push address field sits at the end and saves on Save click.
        rule.onNodeWithTag("notifications_push_address_input").performScrollTo().assertIsDisplayed()
        rule.onNodeWithTag("notifications_push_address_input").performTextClearance()
        rule.onNodeWithTag("notifications_push_address_input")
            .performTextInput("http://push.example.ts.net:8788")
        rule.onNodeWithTag("notifications_push_address_save").performScrollTo().performClick()
        assertEquals("http://push.example.ts.net:8788", state().pushAddress)
    }

    @Test
    fun notificationsSheetRefusedNoPlayServicesAndNotBuiltIn() {
        // 1. Refused by Android
        rule.runOnUiThread {
            state().setPushEnvironmentForTest(fakeEnv(permitted = false), InMemoryPushKeyStore())
        }
        openSettings()
        rule.onNodeWithTag("settings_notifications_value", useUnmergedTree = true).assertTextEquals("Off")
        rule.onNodeWithTag("settings_notifications").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("notifications_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("notifications_here_off").assertIsDisplayed()
        rule.onNodeWithTag("notifications_refused_note").assertIsDisplayed()
        rule.onNodeWithTag("notifications_open_android_settings").assertIsDisplayed()

        // 2. No Google Play services
        rule.runOnUiThread {
            state().setPushEnvironmentForTest(
                fakeEnv(availability = PushAvailability.NO_PLAY_SERVICES, permitted = true),
                InMemoryPushKeyStore(),
            )
        }
        rule.waitForIdle()
        rule.onNodeWithTag("notifications_no_play_services").assertIsDisplayed()

        // 3. Not built with push
        rule.runOnUiThread {
            state().setPushEnvironmentForTest(
                fakeEnv(availability = PushAvailability.NOT_BUILT_IN, permitted = true),
                InMemoryPushKeyStore(),
            )
        }
        rule.waitForIdle()
        rule.onNodeWithTag("notifications_not_built_in").assertIsDisplayed()
    }

    @Test
    fun permissionCardShowsOnHomeAndNotNowDismissesIt() {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.runOnUiThread { state().showPushPermissionCardForTest(true) }
        rule.waitForIdle()

        rule.onNodeWithTag("push_permission_card").assertIsDisplayed()
        rule.onNodeWithText("Get a push when a bot needs you").assertIsDisplayed()
        rule.onNodeWithTag("push_permission_turn_on").assertIsDisplayed()
        rule.onNodeWithTag("push_permission_not_now").performClick()
        rule.waitForIdle()
        assertEquals(false, state().showPushPermissionCard)
    }

    @Test
    fun presenceAndRosterPushSettingsNeverBlockMainThreadOrCoreWorker() {
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }
        val reportInputEntered = CountDownLatch(1)
        val releaseReportInput = CountDownLatch(1)
        val retryCompleted = CountDownLatch(1)
        val pushSettingsCalledOnMain = AtomicBoolean(false)

        rule.runOnUiThread {
            state().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun reportInput() {
                        reportInputEntered.countDown()
                        releaseReportInput.await(5, TimeUnit.SECONDS)
                        delegate.reportInput()
                    }

                    override fun retryConnection() {
                        delegate.retryConnection()
                        retryCompleted.countDown()
                    }

                    override fun pushSettings(): PushSettingsView {
                        if (Looper.myLooper() == Looper.getMainLooper()) {
                            pushSettingsCalledOnMain.set(true)
                        }
                        return delegate.pushSettings()
                    }
                }
            }
            // Trigger presence input; it must run on pushWorker and never stall coreWorker.
            state().onUserInput()
        }

        try {
            assertTrue("reportInput should start on background worker", reportInputEntered.await(2, TimeUnit.SECONDS))
            // While reportInput() is blocked, a coreWorker command must still run immediately.
            rule.runOnUiThread { state().retryConnection() }
            assertTrue(
                "coreWorker must not be blocked behind presence reportInput()",
                retryCompleted.await(1, TimeUnit.SECONDS),
            )
        } finally {
            releaseReportInput.countDown()
        }

        // Roster updates while pushSettings is populated must not call core.pushSettings() on the main thread.
        val roster = state().roster!!
        rule.runOnUiThread { state().deliverRosterAsCoreForTest(roster) }
        rule.waitForIdle()
        assertFalse(
            "rosterChanged must not call core.pushSettings() synchronously on the main thread",
            pushSettingsCalledOnMain.get(),
        )
    }
}
