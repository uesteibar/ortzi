package com.uesteibar.ortzi

import org.robolectric.Robolectric
import org.robolectric.Shadows.shadowOf
import org.junit.Before
import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.os.SystemClock
import android.provider.MediaStore
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/** The files and pictures in the messages of a chat, and the pictures over the whole window. */
@RunWith(AndroidJUnit4::class)
class OrtziBotFilesTest : BotFilesScreen() {

    @Before
    fun mediaStore() {
        Robolectric.buildContentProvider(FakeMediaStore::class.java).create(MediaStore.AUTHORITY)
    }
    private fun clickLabel(tag: String): String? {
        val inside = hasTestTag(tag) or hasAnyAncestor(hasTestTag(tag))
        return rule.onAllNodes(inside).fetchSemanticsNodes()
            .firstNotNullOfOrNull { it.config.getOrNull(SemanticsActions.OnClick)?.label }
    }

    @Test
    fun whatABotSendsShowsInItsPlaceAndNoPathIsEverSeen() {
        scrollTo("file_$SCRIPT")
        rule.onNodeWithTag("file_$GONE").assertHeightIsAtLeast(48.dp)
        assertEquals(listOf(GONE, "No longer on the gateway"), wordsOn("file_$GONE"))
        assertEquals("a gone file does nothing", null, clickLabel("file_$GONE"))

        scrollTo("file_$REPORT")
        rule.onNodeWithTag("file_$REPORT").assertHeightIsAtLeast(48.dp)
        rule.onNodeWithTag("save_$REPORT").assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        assertEquals("Open", clickLabel("file_$REPORT"))

        // Every row, as it is drawn.
        for (item in app.ortziState.conversation!!.items) {
            rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("msg_${item.id}"))
            rule.onAllNodes(hasText("/srv/", substring = true)).assertCountEquals(0)
            rule.onAllNodes(hasText("MEDIA:", substring = true)).assertCountEquals(0)
        }
    }

    @Test
    fun aScriptIsOnlySaved() {
        scrollTo("file_$SCRIPT")
        assertFalse(shown("save_$SCRIPT"))
        assertEquals("Save", clickLabel("file_$SCRIPT"))

        press(SCRIPT)

        awaitOn("file_$SCRIPT", "Saved to Downloads")
        assertEquals(listOf(SCRIPT), savedNames(MediaStore.Downloads.EXTERNAL_CONTENT_URI))
        assertTrue(phone.opened.isEmpty())
    }

    @Test
    fun withoutAnAppForItItSaysSoAndCanBeSaved() {
        phone.hasApp = false
        scrollTo("file_$ORDERS")
        press(ORDERS)
        awaitOn("file_$ORDERS", "No app here opens it")

        rule.onNodeWithTag("save_$ORDERS").performClick()

        awaitOn("file_$ORDERS", "Saved to Downloads")
        assertEquals(listOf(ORDERS), savedNames(MediaStore.Downloads.EXTERNAL_CONTENT_URI))
    }

    @Test
    fun aDownloadThatBreaksOffIsTriedAgainWithAPress() {
        scrollTo("file_$APRIL")
        press(APRIL)
        awaitOn("file_$APRIL", "The connection broke off")
        assertTrue(phone.opened.isEmpty())

        press(APRIL)

        rule.waitUntil(WAIT_MS) { phone.opened.isNotEmpty() }
        assertEquals(APRIL, phone.opened.single().name)
        assertFalse("The connection broke off" in wordsOn("file_$APRIL"))
    }

    @Test
    fun aPressWhileItComesStopsIt() {
        // The fixture sends a file in under a second: the first one waits here until it is stopped.
        val gets = AtomicInteger()
        val stopped = CountDownLatch(1)
        onMain {
            app.ortziState.wrapCoreForTest { real ->
                object : CoreClient by real {
                    override fun getFile(conversationId: String, itemId: String, fileId: String, path: String) {
                        real.getFile(conversationId, itemId, fileId, path)
                        if (gets.getAndIncrement() == 0) stopped.await(WAIT_MS, TimeUnit.MILLISECONDS)
                    }

                    override fun stopFile(fileId: String) {
                        real.stopFile(fileId)
                        stopped.countDown()
                    }
                }
            }
        }
        scrollTo("file_$ORDERS")
        press(ORDERS)
        rule.waitUntil(WAIT_MS) { clickLabel("file_$ORDERS") == "Stop" }
        press(ORDERS)
        rule.waitUntil(WAIT_MS) { clickLabel("file_$ORDERS") == "Open" }
        assertTrue("the core is told to stop", stopped.await(WAIT_MS, TimeUnit.MILLISECONDS))

        // It is got anew, and only that is opened.
        press(ORDERS)
        rule.waitUntil(WAIT_MS) { phone.opened.isNotEmpty() }
        rule.waitForIdle()
        assertEquals(listOf(ORDERS), phone.opened.map { it.name })
    }

    @Test
    fun aPictureOfTheWebComesWhenHeWantsIt() {
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasAnyDescendantWithTag("unloaded_$WEB"))
        assertEquals(listOf(WEB, "Show"), wordsOn("unloaded_$WEB"))
        rule.onNode(hasAnyAncestor(hasTestTag("unloaded_$WEB")) and hasText(WEB)).performClick()
        awaitTag("picture_uptime.png")
        assertFalse(shown("unloaded_$WEB"))
    }

    @Test
    fun theSystemGetsOnlyTheOneFile() {
        val host = AndroidFileHost(app)
        val seen = CopyOnWriteArrayList<Intent>()
        val monitor = object : Instrumentation.ActivityMonitor() {
            override fun onStartActivity(intent: Intent): Instrumentation.ActivityResult {
                seen += intent
                return Instrumentation.ActivityResult(Activity.RESULT_OK, null)
            }
        }
        val file = File(host.folder, "7/a report.pdf")
        file.parentFile!!.mkdirs()
        file.writeText("%PDF made up")
        instrumentation.addMonitor(monitor)
        try {
            onMain {
                assertTrue(host.open(file, "application/pdf"))
                assertTrue(host.share(file, "application/pdf"))
            }
        } finally {
            instrumentation.removeMonitor(monitor)
        }

        val (view, chooser) = seen
        assertEquals(Intent.ACTION_VIEW, view.action)
        assertEquals("application/pdf", view.type)
        assertNotEquals(0, view.flags and Intent.FLAG_GRANT_READ_URI_PERMISSION)
        assertEquals(0, view.flags and Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        assertEquals("content", view.data!!.scheme)
        assertEquals("a report.pdf", view.data!!.lastPathSegment)
        val read = app.contentResolver.openInputStream(view.data!!)!!.use { String(it.readBytes()) }
        assertEquals("%PDF made up", read)
        @Suppress("DEPRECATION")
        val send = chooser.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)!!
        assertEquals(view.data, send.clipData!!.getItemAt(0).uri)
    }

    @Test
    fun aTypeThatNoAppTakesIsNotOpened() {
        val host = AndroidFileHost(app)
        val file = File(host.folder, "8/made.up")
        file.parentFile!!.mkdirs()
        file.writeText("x")
        // A phone refuses an intent that no app takes. Robolectric does only when told to.
        shadowOf(app).checkActivities(true)
        onMain { assertFalse(host.open(file, "application/x-ortzi-no-app-has-this")) }
    }

    @Test
    fun whatAnEarlierRunGotIsGoneAtTheStart() {
        val old = File(phone.folder, "3/old.pdf")
        old.parentFile!!.mkdirs()
        old.writeText("old")
        onMain { app.recreateStateForRestart() }
        rule.waitUntil(WAIT_MS) { app.ortziState.let { !old.exists() } }
    }

    private fun place() = wordsOn("viewer_name").last().substringAfter("· ")

    private fun isLarge(name: String) = clickLabel("viewer_picture_$name") == "Show all of it"

    @Test
    fun aSwipeGoesToTheNextPictureOfTheMessageAndBackClosesIt() {
        openViewer(BOARD[0])
        assertEquals(BOARD[0], wordsOn("viewer_name").first())
        assertEquals("1 of 3", place())
        // What is under it is not there for a screen reader.
        assertFalse(shown("chat_screen"))
        for (tag in listOf("viewer_close", "viewer_save", "viewer_share")) {
            rule.onNodeWithTag(tag).assertHasClickAction().assertHeightIsAtLeast(48.dp).assertWidthIsAtLeast(48.dp)
        }

        val at = middle("viewer_pager")
        val side = Offset(300f, 0f)
        touch(at + side to at - side)
        assertEquals("2 of 3", place())
        assertEquals(BOARD[1], wordsOn("viewer_name").first())
        touch(at - side to at + side)
        assertEquals("1 of 3", place())

        rule.pressBack()
        rule.waitUntil(WAIT_MS) { !shown("viewer") }
        rule.onNodeWithTag("chat_screen").assertIsDisplayed()
        rule.onNodeWithTag("picture_${BOARD[0]}").assertIsDisplayed()
    }

    @Test
    fun twoFingersMakeAPictureLargerAndThenOneMovesIt() {
        openViewer(BOARD[1])
        val at = middle("viewer_pager")
        fun apart(from: Float, to: Float) = touch(
            at - Offset(from, 0f) to at - Offset(to, 0f),
            at + Offset(from, 0f) to at + Offset(to, 0f),
        )
        assertFalse(isLarge(BOARD[1]))
        apart(100f, 300f)
        assertTrue(isLarge(BOARD[1]))

        // A swipe over a large picture moves it, down as well.
        touch(at + Offset(300f, 0f) to at - Offset(300f, 0f))
        touch(at to at + Offset(0f, 500f))
        assertTrue(shown("viewer"))
        assertEquals("2 of 3", place())

        apart(300f, 50f)
        assertFalse(isLarge(BOARD[1]))
        touch(at + Offset(300f, 0f) to at - Offset(300f, 0f))
        assertEquals("3 of 3", place())
    }

    @Test
    fun twoTapsMakeItLargeAndWholeAgain() {
        openViewer(BOARD[0])
        val at = middle("viewer_pager")
        for (large in listOf(true, false)) {
            tap(at)
            SystemClock.sleep(60L)
            tap(at)
            rule.waitUntil(WAIT_MS) { isLarge(BOARD[0]) == large }
        }
        assertTrue(shown("viewer"))
    }

    @Test
    fun aDragDownClosesItAndAShortOneDoesNot() {
        openViewer(BOARD[0])
        val at = middle("viewer_pager")
        touch(at to at + Offset(0f, 90f), steps = 30)
        rule.waitForIdle()
        assertTrue(shown("viewer"))

        touch(at to at + Offset(0f, 700f))

        rule.waitUntil(WAIT_MS) { !shown("viewer") }
        rule.onNodeWithTag("chat_screen").assertIsDisplayed()
    }

    @Test
    fun hisOwnPictureOpensToo() {
        val his = app.ortziState.conversation!!.items.first { item ->
            (item.body as? ItemBody.User)?.files?.any { it.image != null } == true
        }
        val tag = "transcript_file_image_${his.id}_0"
        scrollTo(tag)
        tap(middle(tag))
        awaitTag("viewer")
        assertEquals("Screenshot 09.41.png", wordsOn("viewer_name").first())
        rule.onNodeWithTag("viewer_close").performClick()
        rule.waitForIdle()
        assertFalse(shown("viewer"))
    }

    private fun reply(id: String, parts: List<Part>) =
        Item(id, 0L, ItemBody.Reply("x", parts = parts, streaming = false, to = null))

    private fun made(image: ImageRef?) = reply(
        "made",
        listOf(Part.Markdown(words.repeat(2)), Part.Pictures(listOf(file("late.png", image))), Part.Markdown(words.repeat(2))),
    )

    private fun staged() {
        val after = (1..6).map { reply("after_$it", listOf(Part.Markdown(words.repeat(3)))) }
        apply((listOf(made(null)) + after).map { Change.ItemAdded(it) })
        rule.waitForIdle()
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("msg_made"))
        rule.waitForIdle()
    }

    private fun top(tag: String) = rule.onNodeWithTag(tag).fetchSemanticsNode().positionInRoot.y

    private fun drag(dy: Float, hold: Boolean = false) = rule.onNodeWithTag("transcript_list").performTouchInput {
        down(center)
        moveBy(Offset(0f, viewConfiguration.touchSlop * if (dy > 0) 1 else -1))
        repeat(4) { moveBy(Offset(0f, dy / 4), delayMillis = 40L) }
        advanceEventTime(400L)
        if (!hold) up()
    }

    /** The places after the change: that of the first frame that shows it, and that in the end. */
    private fun placesAfter(image: ImageRef, tag: String): List<Float> {
        rule.mainClock.autoAdvance = false
        apply(listOf(Change.ItemReplaced(made(image))))
        val height = rule.onNodeWithTag("picture_late.png").fetchSemanticsNode().size.height
        val places = mutableListOf<Float>()
        repeat(6) {
            rule.mainClock.advanceTimeByFrame()
            val now = rule.onNodeWithTag("picture_late.png").fetchSemanticsNode().size.height
            if (now != height) places += top(tag)
        }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()
        return places + top(tag)
    }

    private fun staysAt(before: Float, places: List<Float>) {
        assertTrue("the picture got no other height", places.size > 1)
        for (place in places) assertEquals(places.toString(), before, place, 2f)
    }

    /** A picture that the core has, said to be high. */
    private val tall by lazy {
        val parts = app.ortziState.conversation!!.items.mapNotNull { (it.body as? ItemBody.Reply)?.parts }.flatten()
        val held = parts.filterIsInstance<Part.Pictures>().first().pictures.first().image!!
        ImageRef(held.id, 900u, 1600u)
    }

    @Test
    fun aPictureInSightThatGetsItsSizeLeavesWhatIsOverIt() {
        staged()
        drag(top("transcript_list") + 300f - top("msg_made"))
        rule.waitForIdle()
        val before = top("msg_made")
        staysAt(before, placesAfter(tall, "msg_made"))
    }

    @Test
    fun aPictureOverTheViewThatGetsItsSizeLeavesWhatIsUnderIt() {
        staged()
        drag(top("transcript_list") - 300f - top("picture_late.png"))
        rule.waitForIdle()
        assertTrue(top("picture_late.png") < top("transcript_list"))
        val before = top("msg_after_1")
        staysAt(before, placesAfter(tall, "msg_after_1"))
    }

    @Test
    fun whatIsUnderHisFingerStaysThereToo() {
        staged()
        drag(top("transcript_list") + 300f - top("msg_made"), hold = true)
        rule.waitForIdle()
        val before = top("msg_made")
        staysAt(before, placesAfter(tall, "msg_made"))
        rule.onNodeWithTag("transcript_list").performTouchInput { up() }
    }

    @Test
    fun atTheEndOfTheChatTheEndStays() {
        apply(listOf(Change.ItemAdded(made(null)), Change.ItemAdded(reply("last", listOf(Part.Markdown(words))))))
        rule.waitForIdle()
        // The chat opened further up, at its pictures: back to its end.
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasTestTag("msg_last"))
        rule.onNodeWithTag("transcript_list").performTouchInput { swipeUp() }
        rule.waitForIdle()
        val before = top("msg_last")
        apply(listOf(Change.ItemReplaced(made(tall))))
        rule.waitForIdle()
        assertEquals(before, top("msg_last"), 1f)
        rule.onNodeWithTag("picture_late.png").assertHeightIsEqualTo(360.dp)
    }
}
