package com.uesteibar.ortzi

import android.app.Activity
import android.content.Intent
import android.os.Looper
import android.view.ViewGroup
import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleCallback
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import com.uesteibar.ortzi.theme.OrtziTheme
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** A start with a stored sign-in, whose read takes as long as the key store takes. */
@RunWith(AndroidJUnit4::class)
class OrtziStartTest {

    @get:Rule
    val rule = createComposeRule()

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

    /** The system's splash stays up until the activity draws its first frame. */
    @Test
    fun theActivityDrawsNothingUntilTheSignInIsReadAndThenHome() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        val app = context.applicationContext as OrtziApp
        // A start of the activity can take seconds on a busy machine: the read waits for the test.
        val store = SlowStore(StoredGateway("http://127.0.0.1:1", GatewayAuth.Token("test-token")), patience = 30)
        rule.runOnUiThread { app.useStateForTest(OrtziState(context, credentialsStore = store)) }

        val created = CountDownLatch(1)
        var activity: Activity? = null
        val frames = CopyOnWriteArrayList<Set<String>>()
        val watch = ActivityLifecycleCallback { started, stage ->
            if (started is MainActivity && stage == Stage.CREATED) {
                activity = started
                started.window.decorView.viewTreeObserver.addOnDrawListener { frames.add(tagsOn(started)) }
                created.countDown()
            }
        }
        ActivityLifecycleMonitorRegistry.getInstance().addLifecycleCallback(watch)
        try {
            context.startActivity(Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            assertTrue(created.await(20, TimeUnit.SECONDS))
            // Long enough for many frames.
            Thread.sleep(1_000)
            assertEquals("frames drawn during the read", emptyList<Set<String>>(), frames.toList())

            store.answer.countDown()
            rule.waitUntil(10_000) { frames.isNotEmpty() }
            val first = frames.first()
            assertTrue("the first frame: $first", "home_list" in first && "connect_screen" !in first)
        } finally {
            store.answer.countDown()
            ActivityLifecycleMonitorRegistry.getInstance().removeLifecycleCallback(watch)
            rule.runOnUiThread {
                activity?.finish()
                app.recreateStateForRestart()
            }
        }
    }

    /** The test tags that a frame of [activity] holds. */
    private fun tagsOn(activity: Activity): Set<String> {
        val compose = activity.findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as ViewGroup
        val owner = (compose.getChildAt(0) as RootForTest).semanticsOwner
        return owner.getAllSemanticsNodes(mergingEnabled = false)
            .mapNotNull { it.config.getOrNull(SemanticsProperties.TestTag) }
            .toSet()
    }

    /** The splash waits for the read, so a read that fails has to end it too. */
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
