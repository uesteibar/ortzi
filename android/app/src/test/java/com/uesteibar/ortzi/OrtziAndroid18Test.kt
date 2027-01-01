package com.uesteibar.ortzi

import android.os.Looper
import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelGroup
import uniffi.ortzi_core.ModelList
import uniffi.ortzi_core.ModelOption
import uniffi.ortzi_core.OrtziException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

@RunWith(AndroidJUnit4::class)
class OrtziAndroid18Test {

    @get:Rule
    val rule = createDemoComposeRule()

    private fun appState(): OrtziState = (rule.activity.application as OrtziApp).ortziState

    private fun captureScreenshot(name: String) {
        rule.waitForIdle()
        val pfd = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("screencap -p /data/local/tmp/$name")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    @Test
    fun runningTasks_countAndLiveUpdate_stopRefusalShowsReason_andStoppingTheLastRemovesTheControl() {
        val refuseFirst = AtomicBoolean(true)
        val ranOnMain = AtomicBoolean(false)
        val stopGate = CountDownLatch(1)
        val tellTheCore = AtomicReference<() -> Unit>()

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    // The chat shows as the core has it, but the core is told only when the test
                    // says: the fixture's task ends on a timer from that moment.
                    override fun openConversation(conversationId: String) {
                        tellTheCore.set { delegate.openConversation(conversationId) }
                        st.deliverOpenedAsCoreForTest(delegate.conversation(conversationId))
                    }

                    override fun stopTask(conversationId: String, taskId: String) {
                        if (Looper.myLooper() == Looper.getMainLooper()) {
                            ranOnMain.set(true)
                        }
                        if (refuseFirst.getAndSet(false)) {
                            throw OrtziException.Refused("The task could not be stopped")
                        }
                        delegate.stopTask(conversationId, taskId)
                    }
                }
            }
        }

        // Open Orbit › Meridian › MER-378 (task_tests has canStop=false, task_review has canStop=true)
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("session_s_mer378")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("session_s_mer378").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_toggle")).fetchSemanticsNodes().isNotEmpty()
        }

        // Closed by default, with the count in the header
        rule.onNodeWithContentDescription("2 tasks running").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("tasks_list")).assertCountEquals(0)

        // A press opens the list in a sheet
        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_row_task_review")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("tasks_list").assertIsDisplayed()
        rule.onNodeWithTag("task_row_task_review").assertIsDisplayed()
        rule.onNodeWithText("cargo test --workspace").assertIsDisplayed()
        rule.onNodeWithText("Check the migration against the old filters").assertIsDisplayed()

        // canStop=false row is shown with NO Stop control; canStop=true row has 48 dp Stop control
        rule.onNodeWithTag("task_row_task_tests").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("task_stop_task_tests")).assertCountEquals(0)
        rule.onNodeWithTag("task_stop_task_review")
            .assertIsDisplayed()
            .assertHeightIsAtLeast(48.dp)
        rule.onNodeWithContentDescription("Stop Check the migration against the old filters")
            .assertIsDisplayed()

        captureScreenshot("i3-android-18-tasks-stop.png")

        // Fixture ends task_tests ~4 seconds after this -> updates live to "1 task running"
        tellTheCore.get().invoke()
        rule.waitUntil(8_000) {
            rule.onAllNodes(hasText("1 task running")).fetchSemanticsNodes().isNotEmpty() &&
                rule.onAllNodes(hasTestTag("task_row_task_tests")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithText("1 task running").assertIsDisplayed()
        rule.onNodeWithTag("task_row_task_review").assertIsDisplayed()

        // Back closes the sheet, a press opens it again
        rule.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_list")).fetchSemanticsNodes().isEmpty()
        }
        rule.onNodeWithTag("tasks_toggle").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_stop_task_review")).fetchSemanticsNodes().isNotEmpty()
        }

        // First attempt is refused -> reason shows on the row and Stop control comes back
        rule.onNodeWithTag("task_stop_task_review").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_error_task_review")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("The task could not be stopped").assertIsDisplayed()
        rule.onNodeWithTag("task_stop_task_review").assertIsDisplayed()

        // Second attempt holds behind a gate -> shows "Stopping…" with Stop off, then leaves list on tasksChanged
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().stopTaskGateForTest = { stopGate.await(10, TimeUnit.SECONDS) }
        }
        rule.onNodeWithTag("task_stop_task_review").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_stopping_task_review")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Stopping…").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("task_stop_task_review")).assertCountEquals(0)

        stopGate.countDown()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("task_row_task_review")).fetchSemanticsNodes().isEmpty()
        }
        assertFalse("stopTask must not run on the main thread", ranOnMain.get())
        assertTrue(appState().conversation?.tasks?.none { it.id == "task_review" } == true)

        // With no task left, the control is gone
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("tasks_toggle")).fetchSemanticsNodes().isEmpty()
        }
    }

    @Test
    fun modelPicker_scopesToConversationOrDraftBotAndHidesOtherBotsModels() {
        val civicOnly = ModelOption(
            id = "civic/civic-only",
            name = "Civic Exclusive",
            provider = "CivicCloud",
            sign = uniffi.ortzi_core.ProviderSign(name = "CivicCloud", mark = null, letter = "C"),
            kept = false,
            efforts = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH),
            lastEffort = null,
            startEffort = Effort.MEDIUM,
            price = null,
        )
        val orbitOnly = ModelOption(
            id = "orbit/orbit-only",
            name = "Orbit Exclusive",
            provider = "OrbitCloud",
            sign = uniffi.ortzi_core.ProviderSign(name = "OrbitCloud", mark = null, letter = "O"),
            kept = false,
            efforts = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH),
            lastEffort = null,
            startEffort = Effort.MEDIUM,
            price = null,
        )
        val seenScopes = java.util.Collections.synchronizedList(mutableListOf<Pair<String?, String?>>())

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().wrapCoreForTest { delegate ->
                object : CoreClient by delegate {
                    override fun models(
                        query: String,
                        botId: String?,
                        conversationId: String?,
                        all: Boolean,
                        inUse: String?,
                    ): ModelList {
                        seenScopes.add(botId to conversationId)
                        val chosen = when {
                            conversationId == "c_civic" || botId == "civic" -> civicOnly
                            conversationId == "c_orbit" || botId == "orbit" -> orbitOnly
                            else -> return delegate.models(query, botId, conversationId, all, inUse)
                        }
                        return ModelList(
                            groups = listOf(ModelGroup(id = chosen.provider, provider = chosen.provider, models = listOf(chosen))),
                            matches = if (query.isBlank()) emptyList() else listOf(chosen),
                            efforts = listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH),
                        )
                    }
                }
            }
        }

        // Open Civic's bot chat -> model picker receives conversationId="c_civic" and shows Civic's model only
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.awaitShown("composer_input")
        rule.openAllModels()
        rule.onNodeWithText("Civic Exclusive").assertIsDisplayed()
        rule.onAllNodes(hasText("Orbit Exclusive")).assertCountEquals(0)
        assertTrue("Expected conversationId=c_civic scope, got $seenScopes", (null to "c_civic") in seenScopes)

        // Close sheet, return home, open draft for Orbit -> model picker receives botId="orbit" and shows Orbit's model only
        rule.pressBack()
        rule.awaitNotShown("model_sheet")
        rule.closeControls()
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_plus")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("home_plus").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("draft_screen")).fetchSemanticsNodes().isNotEmpty()
        }
        Espresso.closeSoftKeyboard()
        rule.openAllModels()
        rule.onNodeWithText("Orbit Exclusive").assertIsDisplayed()
        rule.onAllNodes(hasText("Civic Exclusive")).assertCountEquals(0)
        assertTrue("Expected botId=orbit scope, got $seenScopes", ("orbit" to null) in seenScopes)
    }

    @Test
    fun updates_settingsNotesLineSheetLaterFailedDownloadInstallAndWhatsNewOnce() {
        val releasesJson = """
            [
              {
                "tag_name": "desktop-v9.9.9",
                "draft": false,
                "prerelease": false,
                "assets": [
                  { "name": "Ortzi-9.9.9.apk", "browser_download_url": "https://example.invalid/desktop.apk" }
                ]
              },
              {
                "tag_name": "android-v0.4.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                  { "name": "Ortzi-0.4.0.apk", "browser_download_url": "https://example.invalid/Ortzi-0.4.0.apk" },
                  { "name": "changelog.json", "browser_download_url": "https://example.invalid/changelog.json" }
                ]
              }
            ]
        """.trimIndent()
        val changelogJson = """
            {
              "releases": [
                {
                  "version": "0.4.0",
                  "date": "2027-01-05",
                  "changes": [
                    { "title": "Stop running tasks", "text": "Stop a task directly from the running-tasks tray." }
                  ]
                },
                {
                  "version": "0.3.0",
                  "date": "2027-01-02",
                  "changes": [
                    { "title": "Bot-scoped models", "text": "The model picker now shows each bot's own models." }
                  ]
                },
                {
                  "version": "0.2.0",
                  "date": "2026-12-30",
                  "changes": [
                    { "title": "Installed release", "text": "Already on the phone." }
                  ]
                }
              ]
            }
        """.trimIndent()

        val failDownload = AtomicBoolean(true)
        val ranNetworkOnMain = AtomicBoolean(false)
        val installedFiles = java.util.Collections.synchronizedList(mutableListOf<String>())
        val permissionAllowed = AtomicBoolean(false)

        // A debug build shows What's new in settings, never Check for updates
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("gateway_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("settings_whats_new").assertIsDisplayed()
        rule.onAllNodes(hasTestTag("settings_check_updates")).assertCountEquals(0)

        rule.onNodeWithTag("settings_whats_new").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("whats_new_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("What's new").assertIsDisplayed()
        // The newest release of the changelog in the APK is the one at the top of the sheet.
        val changelog = InstrumentationRegistry.getInstrumentation().targetContext.assets
            .open("changelog.json").bufferedReader().use { it.readText() }
        val newest = UpdatePolicy.parseChangelog(changelog).first()
        rule.onNode(
            hasText(newest.changes.first().title) and
                hasAnyAncestor(hasTestTag("changelog_release_${newest.version}")),
            useUnmergedTree = true,
        ).assertIsDisplayed()
        rule.onNodeWithTag("whats_new_done").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("whats_new_sheet")).fetchSemanticsNodes().isEmpty()
        }

        val fakeTransport = object : UpdateTransport {
            override fun fetchText(url: String): String {
                if (Looper.myLooper() == Looper.getMainLooper()) ranNetworkOnMain.set(true)
                return if (url.endsWith("changelog.json")) changelogJson else releasesJson
            }

            override fun downloadFile(
                url: String,
                destination: java.io.File,
                onProgress: (Long, Long) -> Unit,
            ) {
                if (Looper.myLooper() == Looper.getMainLooper()) ranNetworkOnMain.set(true)
                if (failDownload.get()) {
                    throw java.io.IOException("Connection timed out while downloading")
                }
                destination.parentFile?.mkdirs()
                onProgress(512L, 1024L)
                destination.writeBytes("fake-apk-bytes".toByteArray())
                onProgress(1024L, 1024L)
            }
        }
        val fakeInstaller = object : UpdateInstaller {
            override fun canRequestPackageInstalls(): Boolean = permissionAllowed.get()
            override fun requestInstallPermission(): Boolean = true
            override fun launchInstaller(apkFile: java.io.File): String? {
                installedFiles.add(apkFile.name)
                return null
            }
        }

        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.configureUpdatesForTest(
                enabled = true,
                installedVersion = "0.2.0",
                transport = fakeTransport,
                installer = fakeInstaller,
                lastSeenVersion = "0.2.0",
            )
            st.checkForUpdates(userInitiated = false)
        }

        // Home foot shows quiet "Update available · 0.4.0" (ignoring desktop-v9.9.9)
        rule.waitUntil(5_000) {
            appState().visibleHomeUpdate?.version == SemVer(0, 4, 0)
        }
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("home_update_line"))
        rule.onNodeWithTag("home_update_line").assertIsDisplayed()
        rule.onNodeWithText("Update available · 0.4.0").assertIsDisplayed()

        // Tap opens update sheet with notes for 0.4.0 and 0.3.0 (not 0.2.0) and permission hint
        rule.onNodeWithTag("home_update_line").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("update_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Stop running tasks").assertIsDisplayed()
        rule.onNodeWithText("Bot-scoped models").assertIsDisplayed()
        rule.onAllNodes(hasText("Installed release")).assertCountEquals(0)
        rule.onNodeWithTag("update_install_permission_note").assertIsDisplayed()

        captureScreenshot("i3-android-18-update-sheet.png")

        // Failed download shows reason and leaves app as it was
        rule.onNodeWithTag("update_install").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("update_error")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Connection timed out while downloading").assertIsDisplayed()
        assertTrue(installedFiles.isEmpty())

        // "Later" closes sheet and hides the Home line until next start
        rule.onNodeWithTag("update_later").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("update_sheet")).fetchSemanticsNodes().isEmpty()
        }
        rule.onAllNodes(hasTestTag("home_update_line")).assertCountEquals(0)

        // Manual "Check for updates" in Settings re-opens the update sheet and succeeds on download + install
        failDownload.set(false)
        permissionAllowed.set(true)
        rule.onNodeWithTag("home_title").performTouchInput { longClick() }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("settings_check_updates")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("settings_check_updates").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("update_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("update_install").performClick()
        rule.waitUntil(5_000) { installedFiles.isNotEmpty() }
        assertEquals(listOf("Ortzi-0.4.0.apk"), installedFiles)
        assertFalse("Update checks/downloads must never run on the main thread", ranNetworkOnMain.get())
        rule.pressBack()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("update_sheet")).fetchSemanticsNodes().isEmpty()
        }

        // First start after version change shows What's new once, and not on the next start
        val bundled = UpdatePolicy.parseChangelog(changelogJson)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val st = appState()
            st.configureUpdatesForTest(
                enabled = false,
                installedVersion = "0.4.0",
                bundledChangelog = bundled,
                lastSeenVersion = "0.3.0",
            )
            st.runStartupWhatsNewCheckForTest()
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("whats_new_sheet")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithText("Stop running tasks").assertIsDisplayed()
        rule.onAllNodes(hasText("Bot-scoped models")).assertCountEquals(0)
        rule.onNodeWithTag("whats_new_done").performClick()
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("whats_new_sheet")).fetchSemanticsNodes().isEmpty()
        }

        // Second start on same version does NOT show What's new again
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            appState().runStartupWhatsNewCheckForTest()
        }
        rule.waitForIdle()
        rule.onAllNodes(hasTestTag("whats_new_sheet")).assertCountEquals(0)
    }
}
