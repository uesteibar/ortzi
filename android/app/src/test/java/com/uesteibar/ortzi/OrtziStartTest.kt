package com.uesteibar.ortzi

import android.os.Looper
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.uesteibar.ortzi.theme.OrtziTheme
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** A start with a stored sign-in, whose read takes as long as the key store takes. */
@RunWith(AndroidJUnit4::class)
class OrtziStartTest {

    /** With the app's time: the sign-in and a picked file are read on threads, and come to the app later. */
    @OptIn(ExperimentalTestApi::class)
    @get:Rule
    val rule = createComposeRule(effectContext = appTime())

    /** It answers when the test lets it, or after [patience] seconds, so that no test hangs. */
    private class SlowStore(
        private val stored: StoredGateway?,
        private val patience: Long = PATIENCE_S,
    ) : CredentialsStore {
        val answer = CountDownLatch(1)

        @Volatile
        var readOn: Thread? = null

        @Volatile
        var answered = false

        override fun hasStored(): Boolean = true

        override fun load(): StoredGateway? {
            readOn = Thread.currentThread()
            answer.await(patience, TimeUnit.SECONDS)
            answered = true
            return stored
        }

        override fun save(gateway: StoredGateway) = Unit

        override fun clear() = Unit
    }

    /** A file that the system takes its time to tell about. */
    private class SlowReader : AttachmentReader {
        val answer = CountDownLatch(1)

        override fun inspect(uriString: String): AttachmentMetadata {
            answer.await(PATIENCE_S, TimeUnit.SECONDS)
            return AttachmentMetadata("notes.txt", "text/plain", 3)
        }

        override fun readBytes(uriString: String, maxBytes: Long): AttachmentReadResult =
            AttachmentReadResult.Ready(ByteArray(3))
    }

    private var state: OrtziState? = null

    @After
    fun shutDown() {
        rule.runOnUiThread { state?.shutdown() }
    }

    private fun start(store: CredentialsStore): OrtziState {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        rule.runOnUiThread { state = OrtziState(context, credentialsStore = store) }
        val started = checkNotNull(state)
        rule.setContent { OrtziTheme { OrtziRoot(started) } }
        return started
    }

    private fun waitFor(tag: String) = rule.waitUntil(5_000) {
        rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()
    }

    @Test
    fun aSignedInStartShowsNoScreenUntilTheSignInIsRead() {
        val store = SlowStore(StoredGateway("http://127.0.0.1:1", GatewayAuth.Token("test-token")))
        start(store)

        rule.onNodeWithTag("connect_screen").assertDoesNotExist()
        rule.onNodeWithTag("home_list").assertDoesNotExist()

        store.answer.countDown()
        waitFor("home_list")
        rule.onNodeWithTag("connect_screen").assertDoesNotExist()
        assertNotEquals(Looper.getMainLooper().thread, store.readOn)
    }

    /** The main thread is busy with the first screen then: the kept roster does not wait for it. */
    @Test
    fun theCoreStartsWhileTheMainThreadIsBusy() {
        val store = SlowStore(StoredGateway("http://127.0.0.1:1", GatewayAuth.Token("test-token")), patience = 30)
        val started = start(store)
        val coreStarted = CountDownLatch(1)
        started.storedCoreGateForTest = { coreStarted.countDown() }

        rule.runOnUiThread {
            store.answer.countDown()
            assertTrue(coreStarted.await(PATIENCE_S, TimeUnit.SECONDS))
        }
    }

    /** The plain background waits for the read, so a read that fails has to end it too. */
    @Test
    fun aReadThatThrowsGivesTheConnectScreen() {
        val broken = object : CredentialsStore {
            override fun hasStored(): Boolean = true
            override fun load(): StoredGateway? = error("the key store is broken")
            override fun save(gateway: StoredGateway) = Unit
            override fun clear() = Unit
        }
        start(broken)

        waitFor("connect_screen")
    }

    @Test
    fun aStoredSignInThatCannotBeReadGivesTheConnectScreen() {
        val store = SlowStore(stored = null)
        start(store)

        rule.onNodeWithTag("connect_screen").assertDoesNotExist()

        store.answer.countDown()
        waitFor("connect_screen")
    }

    @Test
    fun theDemoThatIsOpenedFirstStays() {
        val store = SlowStore(StoredGateway("http://127.0.0.1:1", GatewayAuth.Token("test-token")))
        val started = start(store)

        rule.runOnUiThread { started.enterDemoMode() }
        store.answer.countDown()
        waitFor("bot_row_orbit")
        rule.waitUntil(5_000) { store.answered }
        // Nothing shows that an answer was dropped, so it gets the time it would take to act.
        Thread.sleep(300)
        rule.waitForIdle()

        rule.runOnUiThread { check(started.sessionMode == SessionMode.Demo) { "${started.sessionMode}" } }
    }

    /** A camera or a picker can end the app while it is open: what it brings comes with the new start. */
    @Test
    fun aFileThatComesWhileTheSignInIsReadStaysOnItsMessage() {
        val store = SlowStore(StoredGateway("http://127.0.0.1:1", GatewayAuth.Token("test-token")))
        val started = start(store)
        val reader = SlowReader()

        rule.runOnUiThread {
            started.setAttachmentReaderForTest(reader)
            started.attachUris("c_civic", listOf("content://ortzi.test/notes.txt"), PickSource.FILES)
        }
        store.answer.countDown()
        waitFor("home_list")
        reader.answer.countDown()

        rule.waitUntil(5_000) { started.attachedFilesFor("c_civic").isNotEmpty() }
    }

    private companion object {
        const val PATIENCE_S = 3L
    }
}
