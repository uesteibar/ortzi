package com.uesteibar.ortzi

import android.app.Activity
import android.app.Instrumentation
import android.content.ContentUris
import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import android.provider.MediaStore
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.Item
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList

private const val CHAT = "s_mer366"
private const val WAIT_MS = 10_000L
private const val REPORT = "monday-load.pdf"
private const val ORDERS = "reorders.csv"
private const val SCRIPT = "clean-exports.sh"

/** Its first download breaks off. */
private const val APRIL = "orders-april.csv"
private const val GONE = "orders-may.csv"
private val BOARD = listOf("board-before.png", "board-after.png", "board-phone.png")

/** Names that no other file has, so that only what this class saved goes again. */
private val SAVED_NAMES = listOf("monday-load", "reorders", "clean-exports", "board-", "orders-april")

/** The files and pictures in the messages of a chat, and the pictures over the whole window. */
@RunWith(AndroidJUnit4::class)
class OrtziBotFilesTest {

    @get:Rule
    val rule = createDemoComposeRule()

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app = instrumentation.targetContext.applicationContext as OrtziApp

    /** What another app would get. */
    private data class Given(val name: String, val type: String, val start: String)

    /** The phone as it is, but that no other app comes up. */
    private class Phone(private val real: FileHost) : FileHost by real {
        val opened = CopyOnWriteArrayList<Given>()
        val shared = CopyOnWriteArrayList<Given>()
        var hasApp = true

        override fun open(file: File, type: String) = hasApp.also { if (it) opened += given(file, type) }
        override fun share(file: File, type: String) = hasApp.also { if (it) shared += given(file, type) }

        private fun given(file: File, type: String) =
            Given(file.name, type, file.inputStream().use { String(it.readNBytes(4), Charsets.ISO_8859_1) })
    }

    private val phone = Phone(AndroidFileHost(app))

    private fun onMain(block: () -> Unit) = instrumentation.runOnMainSync(block)

    @Before
    fun openTheChat() {
        onMain {
            app.ortziState.useFileHostForTest(phone)
            app.ortziState.openConversation(CHAT)
        }
        awaitTag("picture_${BOARD[0]}")
    }

    @After
    fun removeWhatWasSaved() {
        for ((id, _) in saved(MediaStore.Downloads.EXTERNAL_CONTENT_URI)) {
            app.contentResolver.delete(ContentUris.withAppendedId(MediaStore.Downloads.EXTERNAL_CONTENT_URI, id), null, null)
        }
        for ((id, _) in saved(MediaStore.Images.Media.EXTERNAL_CONTENT_URI)) {
            app.contentResolver.delete(ContentUris.withAppendedId(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, id), null, null)
        }
    }

    private fun saved(collection: Uri): List<Pair<Long, String>> {
        val columns = arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DISPLAY_NAME)
        return app.contentResolver.query(collection, columns, null, null, MediaStore.MediaColumns._ID)!!.use {
            generateSequence { if (it.moveToNext()) it.getLong(0) to it.getString(1) else null }.toList()
        }.filter { (_, name) -> SAVED_NAMES.any(name::startsWith) }
    }

    /**
     * What this test saved, without the number that a name gets when it is taken: an app that was
     * here before this one can have left files that this one does not see.
     */
    private fun savedNames(collection: Uri) = saved(collection).map { (_, name) -> name.replace(NUMBER, "") }

    private fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    private fun awaitTag(tag: String) = rule.waitUntil(WAIT_MS) { shown(tag) }

    private fun awaitOn(tag: String, words: String) = rule.waitUntil(WAIT_MS) { words in wordsOn(tag) }

    /** Everything that a screen reader says of it. */
    private fun wordsOn(tag: String): List<String> =
        rule.onAllNodes(hasTestTag(tag) or hasAnyAncestor(hasTestTag(tag))).fetchSemanticsNodes()
            .flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }.map { it.text }

    private fun clickLabel(tag: String): String? {
        val inside = hasTestTag(tag) or hasAnyAncestor(hasTestTag(tag))
        return rule.onAllNodes(inside).fetchSemanticsNodes()
            .firstNotNullOfOrNull { it.config.getOrNull(SemanticsActions.OnClick)?.label }
    }

    private fun scrollTo(tag: String) {
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasAnyDescendantWithTag(tag))
        rule.waitForIdle()
    }

    private fun hasAnyDescendantWithTag(tag: String) =
        hasTestTag(tag) or hasAnyDescendant(hasTestTag(tag))

    /** Presses the words of a chip, and not the icon at its end. */
    private fun press(name: String) =
        rule.onNode(hasAnyAncestor(hasTestTag("file_$name")) and hasText(name)).performClick()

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
    fun aPressOpensAFileInItsAppAndTheIconSavesIt() {
        scrollTo("file_$REPORT")
        press(REPORT)
        rule.waitUntil(WAIT_MS) { phone.opened.isNotEmpty() }
        assertEquals(listOf(Given(REPORT, "application/pdf", "%PDF")), phone.opened.toList())
        assertEquals(emptyList<String>(), savedNames(MediaStore.Downloads.EXTERNAL_CONTENT_URI))

        // Twice: the second one takes another name.
        for (count in 1..2) {
            rule.onNodeWithTag("save_$REPORT").performClick()
            rule.waitUntil(WAIT_MS) { saved(MediaStore.Downloads.EXTERNAL_CONTENT_URI).size == count }
            awaitOn("file_$REPORT", "Saved to Downloads")
        }
        assertEquals(2, saved(MediaStore.Downloads.EXTERNAL_CONTENT_URI).map { it.second }.toSet().size)
        assertEquals(listOf(REPORT, REPORT), savedNames(MediaStore.Downloads.EXTERNAL_CONTENT_URI))
        assertEquals(1, phone.opened.size)
        // It goes back to the size of the file.
        rule.waitUntil(WAIT_MS) { "783 B" in wordsOn("file_$REPORT") }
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
        scrollTo("file_$ORDERS")
        press(ORDERS)
        rule.waitUntil(WAIT_MS) { clickLabel("file_$ORDERS") == "Stop" }
        press(ORDERS)
        rule.waitUntil(WAIT_MS) { clickLabel("file_$ORDERS") == "Open" }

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

    // The viewer, with fingers on the glass.

    /** Each finger goes from one point to another. The events take the way of the system. */
    private fun touch(vararg ways: Pair<Offset, Offset>, steps: Int = 12) {
        val start = SystemClock.uptimeMillis()
        fun send(action: Int, fingers: Int, part: Float) {
            val who = Array(fingers) {
                MotionEvent.PointerProperties().apply {
                    id = it
                    toolType = MotionEvent.TOOL_TYPE_FINGER
                }
            }
            val where = Array(fingers) {
                val at = lerp(ways[it].first, ways[it].second, part)
                MotionEvent.PointerCoords().apply {
                    x = at.x
                    y = at.y
                    pressure = 1f
                    size = 1f
                }
            }
            val event = MotionEvent.obtain(
                start, SystemClock.uptimeMillis(), action, fingers, who, where,
                0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0,
            )
            assertTrue(instrumentation.uiAutomation.injectInputEvent(event, true))
            event.recycle()
        }
        fun of(finger: Int) = finger shl MotionEvent.ACTION_POINTER_INDEX_SHIFT
        send(MotionEvent.ACTION_DOWN, 1, 0f)
        for (finger in 1 until ways.size) send(MotionEvent.ACTION_POINTER_DOWN or of(finger), finger + 1, 0f)
        for (step in 1..steps) {
            SystemClock.sleep(16L)
            send(MotionEvent.ACTION_MOVE, ways.size, step.toFloat() / steps)
        }
        for (finger in ways.size - 1 downTo 1) send(MotionEvent.ACTION_POINTER_UP or of(finger), finger + 1, 1f)
        send(MotionEvent.ACTION_UP, 1, 1f)
        rule.waitForIdle()
    }

    private fun middle(tag: String): Offset {
        val node = rule.onNodeWithTag(tag).fetchSemanticsNode()
        return node.positionOnScreen + Offset(node.size.width / 2f, node.size.height / 2f)
    }

    private fun tap(at: Offset) = touch(at to at, steps = 1)

    private fun back() {
        for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
            val now = SystemClock.uptimeMillis()
            val event = KeyEvent(now, now, action, KeyEvent.KEYCODE_BACK, 0)
            assertTrue(instrumentation.uiAutomation.injectInputEvent(event, true))
        }
        rule.waitForIdle()
    }

    private fun openViewer(name: String) {
        // The row goes on past the edge of the screen.
        scrollTo("picture_${BOARD[0]}")
        val message = app.ortziState.conversation!!.items.first { item ->
            (item.body as? ItemBody.Reply)?.parts.orEmpty().filterIsInstance<Part.Pictures>()
                .any { part -> part.pictures.any { it.name == name } }
        }
        rule.onNodeWithTag("pictures_${message.id}").performScrollToNode(hasTestTag("picture_$name"))
        rule.waitForIdle()
        tap(middle("picture_$name"))
        awaitTag("viewer_picture_$name")
        rule.waitForIdle()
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

        back()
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
    fun aPictureIsSavedToPhotosAndShared() {
        openViewer(BOARD[2])
        rule.onNodeWithTag("viewer_save").performClick()
        awaitOn("viewer_save", "Saved to Photos")
        assertEquals(listOf(BOARD[2]), savedNames(MediaStore.Images.Media.EXTERNAL_CONTENT_URI))
        assertEquals(emptyList<String>(), savedNames(MediaStore.Downloads.EXTERNAL_CONTENT_URI))

        rule.onNodeWithTag("viewer_share").performClick()

        rule.waitUntil(WAIT_MS) { phone.shared.isNotEmpty() }
        val given = phone.shared.single()
        assertEquals(BOARD[2] to "image/png", given.name to given.type)
        assertEquals(listOf("Share"), wordsOn("viewer_share"))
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

    // What he reads stays where it is.

    private fun file(name: String, image: ImageRef?) =
        FileRef("made_$name", name, "image/png", FileKind.IMAGE, 1000uL, image, opens = true, gone = null)

    private val words = "A line that is long enough to take the whole width of a phone, and then some more of it.\n\n"

    private fun reply(id: String, parts: List<Part>) =
        Item(id, 0L, ItemBody.Reply("x", parts = parts, streaming = false, to = null))

    private fun made(image: ImageRef?) = reply(
        "made",
        listOf(Part.Markdown(words.repeat(2)), Part.Pictures(listOf(file("late.png", image))), Part.Markdown(words.repeat(2))),
    )

    private fun apply(changes: List<Change>) = onMain {
        val conv = app.ortziState.conversation!!
        app.ortziState.applyTestPatches(
            changes.mapIndexed { i, change -> ConversationPatch(conv.id, conv.revision + (i + 1).toULong(), change) },
        )
    }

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
        val before = top("msg_last")
        apply(listOf(Change.ItemReplaced(made(tall))))
        rule.waitForIdle()
        assertEquals(before, top("msg_last"), 1f)
        rule.onNodeWithTag("picture_late.png").assertHeightIsEqualTo(360.dp)
    }

    private companion object {
        const val WEB = "Picture from status.example.com"
        val NUMBER = Regex(""" \(\d+\)(?=\.)""")
    }
}
