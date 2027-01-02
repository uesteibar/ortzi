package com.uesteibar.ortzi

import android.content.ContentUris
import android.net.Uri
import android.os.SystemClock
import android.provider.MediaStore
import android.view.InputDevice
import android.view.MotionEvent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import uniffi.ortzi_core.Change
import uniffi.ortzi_core.ConversationPatch
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.ImageRef
import uniffi.ortzi_core.ItemBody
import uniffi.ortzi_core.Part
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList

/** What the tests of [OrtziBotFilesTest] share, on the JVM and on the emulator. */

abstract class BotFilesScreen {
    @get:Rule
    val rule = createDemoComposeRule()

    protected val instrumentation = InstrumentationRegistry.getInstrumentation()

    protected val app = instrumentation.targetContext.applicationContext as OrtziApp

    /** What another app would get. */
    internal data class Given(val name: String, val type: String, val start: String)

    /** The phone as it is, but that no other app comes up. */
    internal class Phone(private val real: FileHost) : FileHost by real {
        val opened = CopyOnWriteArrayList<Given>()
        val shared = CopyOnWriteArrayList<Given>()
        var hasApp = true

        override fun open(file: File, type: String) = hasApp.also { if (it) opened += given(file, type) }
        override fun share(file: File, type: String) = hasApp.also { if (it) shared += given(file, type) }

        private fun given(file: File, type: String) =
            Given(file.name, type, file.inputStream().use { String(it.readNBytes(4), Charsets.ISO_8859_1) })
    }

    internal val phone = Phone(AndroidFileHost(app))

    protected fun onMain(block: () -> Unit) = instrumentation.runOnMainSync(block)

    @Before
    fun openTheChat() {
        onMain {
            app.ortziState.useFileHostForTest(phone)
            app.ortziState.openConversation(CHAT)
        }
        // Newer turns stand under the pictures: the list goes up to them.
        rule.waitUntil(WAIT_MS) { runCatching { scrollTo("picture_${BOARD[0]}") }.isSuccess }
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

    protected fun saved(collection: Uri): List<Pair<Long, String>> {
        val columns = arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DISPLAY_NAME)
        return app.contentResolver.query(collection, columns, null, null, MediaStore.MediaColumns._ID)!!.use {
            generateSequence { if (it.moveToNext()) it.getLong(0) to it.getString(1) else null }.toList()
        }.filter { (_, name) -> SAVED_NAMES.any(name::startsWith) }
    }

    /**
     * What this test saved, without the number that a name gets when it is taken: an app that was
     * here before this one can have left files that this one does not see.
     */
    protected fun savedNames(collection: Uri) = saved(collection).map { (_, name) -> name.replace(NUMBER, "") }

    protected fun shown(tag: String) = rule.onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

    protected fun awaitTag(tag: String) = rule.waitUntil(WAIT_MS) { shown(tag) }

    protected fun awaitOn(tag: String, words: String) = rule.waitUntil(WAIT_MS) { words in wordsOn(tag) }

    /** Everything that a screen reader says of it. */
    protected fun wordsOn(tag: String): List<String> =
        rule.onAllNodes(hasTestTag(tag) or hasAnyAncestor(hasTestTag(tag))).fetchSemanticsNodes()
            .flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }.map { it.text }

    protected fun scrollTo(tag: String) {
        rule.onNodeWithTag("transcript_list").performScrollToNode(hasAnyDescendantWithTag(tag))
        rule.waitForIdle()
    }

    protected fun hasAnyDescendantWithTag(tag: String) =
        hasTestTag(tag) or hasAnyDescendant(hasTestTag(tag))

    /** Presses the words of a chip, and not the icon at its end. */
    protected fun press(name: String) =
        rule.onNode(hasAnyAncestor(hasTestTag("file_$name")) and hasText(name)).performClick()

    // The viewer, with fingers on the glass.
    /** Each finger goes from one point to another. The events take the way of the system. */
    protected fun touch(vararg ways: Pair<Offset, Offset>, steps: Int = 12) {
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

    protected fun middle(tag: String): Offset {
        val node = rule.onNodeWithTag(tag).fetchSemanticsNode()
        return node.positionOnScreen + Offset(node.size.width / 2f, node.size.height / 2f)
    }

    protected fun tap(at: Offset) = touch(at to at, steps = 1)

    protected fun openViewer(name: String) {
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

    // What he reads stays where it is.
    protected fun file(name: String, image: ImageRef?) =
        FileRef("made_$name", name, "image/png", FileKind.IMAGE, 1000uL, image, opens = true, gone = null)

    protected val words = "A line that is long enough to take the whole width of a phone, and then some more of it.\n\n"

    protected fun apply(changes: List<Change>) = onMain {
        val conv = app.ortziState.conversation!!
        app.ortziState.applyTestPatches(
            changes.mapIndexed { i, change -> ConversationPatch(conv.id, conv.revision + (i + 1).toULong(), change) },
        )
    }

    companion object {
        const val CHAT = "s_mer366"
        const val WAIT_MS = 10_000L
        const val REPORT = "monday-load.pdf"
        const val ORDERS = "reorders.csv"
        const val SCRIPT = "clean-exports.sh"
        /** Its first download breaks off. */
        const val APRIL = "orders-april.csv"
        const val GONE = "orders-may.csv"
        val BOARD = listOf("board-before.png", "board-after.png", "board-phone.png")
        /** Names that no other file has, so that only what this class saved goes again. */
        val SAVED_NAMES = listOf("monday-load", "reorders", "clean-exports", "board-", "orders-april")
        const val WEB = "Picture from status.example.com"
        val NUMBER = Regex(""" \(\d+\)(?=\.)""")
    }
}
