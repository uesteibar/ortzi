package com.uesteibar.ortzi

import android.net.Uri
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.hasTestTag
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.uesteibar.ortzi.ui.Door
import com.uesteibar.ortzi.ui.LockedWebView
import com.uesteibar.ortzi.ui.NOT_PRESSED
import com.uesteibar.ortzi.ui.PRESS_MS
import com.uesteibar.ortzi.ui.Said
import com.uesteibar.ortzi.ui.ShownPage
import com.uesteibar.ortzi.ui.TOO_LONG
import com.uesteibar.ortzi.ui.WIDGET_ORIGIN
import com.uesteibar.ortzi.ui.answer
import com.uesteibar.ortzi.ui.lock
import com.uesteibar.ortzi.ui.theme
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part
import uniffi.ortzi_core.lockedPage

/** A bot's HTML on the phone: its door, what its web view may load, and the chat that has it. */
@RunWith(AndroidJUnit4::class)
class OrtziLockedTest {
    @get:Rule
    val rule = createDemoComposeRule()

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app = instrumentation.targetContext.applicationContext as OrtziApp

    @Test
    fun theDoorTakesThreeMessagesFromThePageItselfAndAsksOnlyRightAfterHisPress() {
        var now = 10_000L
        val door = Door { now }
        assertEquals(Said.Size(1200), door.read("""{"ortzi":"size","height":5000}""", mainFrame = true))
        assertEquals(Said.Size(120), door.read("""{"ortzi":"size","height":3}""", mainFrame = true))
        assertEquals(Said.Send(7, "Why?"), door.read("""{"ortzi":"send","id":7,"text":"Why?"}""", mainFrame = true))
        assertEquals(Said.Blocked("cdn.jsdelivr.net", true), door.read("""{"ortzi":"blocked","host":"CDN.jsdelivr.net","secure":true}""", true))
        for (other in listOf(
            """{"ortzi":"blocked","host":"evil.example; script-src *","secure":true}""",
            """{"ortzi":"link","href":"https://example.com"}""",
            """{"ortzi":"send","id":"x","text":"Why?"}""",
            "not json",
        )) {
            assertNull(other, door.read(other, mainFrame = true))
        }
        // A frame inside the page has no door.
        assertNull(door.read("""{"ortzi":"send","id":7,"text":"Why?"}""", mainFrame = false))

        assertEquals("a script alone", NOT_PRESSED, door.refusal("Why?"))
        door.press()
        assertEquals(TOO_LONG, door.refusal("x".repeat(501)))
        assertNull(door.refusal("Why?"))
        assertEquals("one ask a press", NOT_PRESSED, door.refusal("Why?"))
        door.press()
        now += PRESS_MS + 1
        assertEquals("too long after it", NOT_PRESSED, door.refusal("Why?"))
    }

    @Test
    fun itsWebViewServesThePageLockedAndLoadsNothingElseButWhatHeAllowed() {
        instrumentation.runOnMainSync {
            val web = LockedWebView(ApplicationProvider.getApplicationContext(), Door())
            web.lock(openOutside = {}) { _, _ -> }
            assertFalse(web.settings.allowFileAccess)
            assertFalse(web.settings.allowContentAccess)
            assertFalse(web.settings.domStorageEnabled)
            assertFalse(web.settings.javaScriptCanOpenWindowsAutomatically)
            assertTrue(web.settings.blockNetworkLoads)

            val page = lockedPage("<p>Runs</p>", theme(), listOf("cdn.jsdelivr.net"))
            web.show(ShownPage(page, "d", listOf("cdn.jsdelivr.net")))
            assertFalse("a host that he allowed loads", web.settings.blockNetworkLoads)
            val served = answer(web, Uri.parse("$WIDGET_ORIGIN/1"))!!
            assertEquals(200, served.statusCode)
            assertTrue(served.responseHeaders["Content-Security-Policy"]!!.startsWith("default-src 'none';"))
            assertTrue(served.data.bufferedReader().readText().endsWith("<p>Runs</p>"))
            assertNull(answer(web, Uri.parse("https://cdn.jsdelivr.net/chart.js")))
            for (kept in listOf("http://cdn.jsdelivr.net/chart.js", "https://example.com/x", "file:///etc/hosts", "content://x/y")) {
                assertEquals(kept, 403, answer(web, Uri.parse(kept))!!.statusCode)
            }
            web.destroy()
        }
    }

    @Test
    fun aWidgetRunsOnlyOnceTheWebViewsReachNothingButTheHostsThatHeAllowed() {
        val state = app.ortziState
        val sealed = mutableListOf<Set<String>>()
        state.widgets.seal = { sealed += it }
        instrumentation.runOnMainSync { state.openConversation(SHAPED) }
        rule.waitUntil(WAIT_MS) { state.conversation?.id == SHAPED }
        val (reply, widget) = state.conversation!!.items.firstNotNullOf { item ->
            (item.body as? ItemBody.Reply)?.parts?.filterIsInstance<Part.Widget>()?.firstOrNull()?.let { item to it }
        }
        val of = FileOf(SHAPED, reply.id, widget.file)

        runBlocking { state.widgets.show(of, emptyList()) }
        assertEquals(emptySet<String>(), sealed.last())
        state.widgets.allow("another file", "cdn.jsdelivr.net")
        runBlocking { state.widgets.show(of, emptyList()) }
        assertEquals(setOf("cdn.jsdelivr.net"), sealed.last())

        // A web view that cannot be sealed runs nothing: the widget stays a file.
        state.widgets.seal = { throw PlayFailed("not sealed") }
        state.widgets.allow("another file", "cdn.example.net")
        assertEquals("not sealed", runCatching { runBlocking { state.widgets.show(of, emptyList()) } }.exceptionOrNull()?.message)
    }

    @Test
    fun aWidgetRunsInItsReplyAPageIsACardAndTheWidgetAsksTheBotWithNoBubble() {
        val state = app.ortziState
        state.widgets.seal = {}
        instrumentation.runOnMainSync { state.openConversation(SHAPED) }
        rule.waitUntil(WAIT_MS) { state.conversation?.id == SHAPED }
        val list = rule.onNodeWithTag("transcript_list")
        list.performScrollToNode(hasTestTag("page_Dashboard mockup"))
        rule.onNodeWithTag("page_Dashboard mockup").performClick()
        rule.waitUntil(WAIT_MS) { state.paged != null }
        rule.onNodeWithTag("page_viewer").assertExists()
        instrumentation.runOnMainSync { app.ortziState.paged = null }
        list.performScrollToNode(hasTestTag("widget_runs.html"))

        val reply = state.conversation!!.items.first { item ->
            (item.body as? ItemBody.Reply)?.parts?.any { it is Part.Widget } == true
        }
        val users = state.conversation!!.items.count { it.body is ItemBody.User }
        val refused = runBlocking { state.widgets.ask(SHAPED, reply.id, "Why was Thursday high?") }
        assertNull(refused)
        rule.waitUntil(WAIT_MS) {
            state.conversation!!.items.any { (it.body as? ItemBody.Reply)?.markdown?.startsWith("Thursday: 31 runs") == true }
        }
        assertEquals("no bubble of his", users, state.conversation!!.items.count { it.body is ItemBody.User })
    }

    private companion object {
        const val SHAPED = "s_ortzi_shape"
        const val WAIT_MS = 10_000L
    }
}
