package com.uesteibar.ortzi

import android.accessibilityservice.AccessibilityServiceInfo
import android.app.Activity
import android.app.Instrumentation
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import kotlin.math.abs
import kotlin.math.roundToInt
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.junit.runners.model.Statement
import uniffi.ortzi_core.ItemBody

private const val IDLE = "c_civic"
private const val RUNNING = "s_mer378"
private const val INPUT = "composer_input"
private const val CLIP = "composer_attach"
private const val MENU = "attach_menu"
private const val PHOTOS = "attach_photos"
private const val CAMERA = "attach_camera"
private const val FILES = "attach_files"
private const val QUIET = "composer_attachment_error"

/**
 * The menu at the paperclip, over the fixture. The system's picker and camera are stand-ins: they
 * take the app's own intent and answer it.
 */
/** Taps the paperclip and then Files, which is what the paperclip alone used to do. */
internal fun ComposeTestRule.attachFromFiles() {
    onNodeWithTag("composer_attach").performClick()
    awaitShown("attach_files")
    onNodeWithTag("attach_files").performClick()
}

@RunWith(AndroidJUnit4::class)
class OrtziAttachMenuTest {

    private annotation class Phone(val height: Int, val fontScale: Float = 1f)

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext

    /** The screen takes the test's size before the activity starts, and is given back after. */
    @get:Rule(order = 0)
    val screen = TestRule { base, description ->
        val phone = description.getAnnotation(Phone::class.java) ?: return@TestRule base
        object : Statement() {
            override fun evaluate() {
                val density = context.resources.displayMetrics.density
                shell("wm size ${(360 * density).roundToInt()}x${(phone.height * density).roundToInt()}")
                shell("settings put system font_scale ${phone.fontScale}")
                try {
                    base.evaluate()
                } finally {
                    shell("wm size reset")
                    shell("settings put system font_scale 1.0")
                }
            }
        }
    }

    @get:Rule(order = 1)
    val rule = createDemoComposeRule()

    private val state get() = (rule.activity.application as OrtziApp).ortziState

    /** What the system was asked for, and what it answers. */
    private val asked = mutableListOf<Intent>()
    private var answer: (Intent) -> Instrumentation.ActivityResult = { cancelled() }

    private val system = object : Instrumentation.ActivityMonitor() {
        override fun onStartActivity(intent: Intent): Instrumentation.ActivityResult? {
            val outside = intent.action in listOf(
                MediaStore.ACTION_PICK_IMAGES,
                MediaStore.ACTION_IMAGE_CAPTURE,
                Intent.ACTION_OPEN_DOCUMENT,
            )
            if (!outside) return null
            asked.add(intent)
            return answer(intent)
        }
    }

    private val captures get() = File(context.cacheDir, "captures")

    @Before
    fun standIn() {
        instrumentation.addMonitor(system)
    }

    @After
    fun leave() {
        instrumentation.removeMonitor(system)
    }

    private fun shell(command: String) {
        val pfd = instrumentation.uiAutomation.executeShellCommand(command)
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
    }

    private fun keyboardIsOpen(): Boolean = rule.runOnUiThread {
        ViewCompat.getRootWindowInsets(rule.activity.window.decorView)!!
            .isVisible(WindowInsetsCompat.Type.ime())
    }

    private fun back() {
        shell("input keyevent KEYCODE_BACK")
        rule.waitForIdle()
    }

    private fun openById(conversationId: String) {
        rule.awaitShown("home_list")
        rule.runOnUiThread { state.openConversation(conversationId) }
        rule.awaitShown("chat_screen")
        rule.awaitShown(INPUT)
    }

    private fun openDraft() {
        rule.awaitShown("home_list")
        rule.onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_toggle_orbit"))
        rule.onNodeWithTag("bot_toggle_orbit").performClick()
        rule.awaitShown("project_plus_orbit:p_meridian")
        rule.onNodeWithTag("project_plus_orbit:p_meridian").performClick()
        rule.awaitShown("draft_screen")
    }

    private fun typeWithTheKeyboard(text: String) {
        rule.onNodeWithTag(INPUT).performClick()
        rule.waitUntil(5_000) { keyboardIsOpen() }
        rule.awaitStill()
        rule.onNodeWithTag(INPUT).performTextReplacement(text)
        rule.waitForIdle()
    }

    private fun written(): String = rule.onNodeWithTag(INPUT).fetchSemanticsNode()
        .config.getOrNull(SemanticsProperties.EditableText)?.text.orEmpty()

    private fun openMenu() {
        rule.onNodeWithTag(CLIP).performClick()
        rule.awaitShown(MENU)
        rule.waitForIdle()
    }

    private fun bounds(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot()

    private fun names(conversationId: String = IDLE) = state.attachedFilesFor(conversationId).map { it.name }

    private fun picture(name: String, format: Bitmap.CompressFormat = Bitmap.CompressFormat.PNG): File {
        val bitmap = Bitmap.createBitmap(320, 240, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(Color.rgb(90, 130, 170))
        val file = File(context.cacheDir, name)
        file.outputStream().use { bitmap.compress(format, 90, it) }
        return file
    }

    private fun cancelled() = Instrumentation.ActivityResult(Activity.RESULT_CANCELED, null)

    private fun picked(files: List<File>): Instrumentation.ActivityResult {
        val uris = files.map { Uri.fromFile(it) }
        val data = Intent()
        data.clipData = ClipData.newRawUri(null, uris.first()).apply {
            uris.drop(1).forEach { addItem(ClipData.Item(it)) }
        }
        return Instrumentation.ActivityResult(Activity.RESULT_OK, data)
    }

    private fun photographed(intent: Intent): Instrumentation.ActivityResult {
        @Suppress("DEPRECATION")
        val into = intent.getParcelableExtra<Uri>(MediaStore.EXTRA_OUTPUT)!!
        val shot = picture("shot.jpg", Bitmap.CompressFormat.JPEG)
        context.contentResolver.openOutputStream(into)!!.use { it.write(shot.readBytes()) }
        return Instrumentation.ActivityResult(Activity.RESULT_OK, null)
    }

    private fun choose(row: String) {
        openMenu()
        rule.onNodeWithTag(row).performClick()
        rule.waitUntil(5_000) { !rule.shows(MENU) }
        rule.waitForIdle()
    }

    private fun assertQuietly(line: String) {
        rule.waitUntil(5_000) { rule.shows(QUIET) }
        rule.onNodeWithText(line).assertIsDisplayed()
    }

    @Test
    fun thePaperclipOpensThreeRowsOverTheFieldAndTheKeyboardStays() {
        openById(IDLE)
        typeWithTheKeyboard("look at this")

        openMenu()

        assertTrue("the keyboard stays", keyboardIsOpen())
        rule.onNodeWithTag(INPUT).assertIsFocused()
        assertEquals("look at this", written())

        val rows = listOf(PHOTOS to "Photos", CAMERA to "Camera", FILES to "Files")
        for ((tag, label) in rows) {
            val said = rule.onNodeWithTag(tag).assertIsDisplayed().fetchSemanticsNode().config
            assertEquals(listOf(label), said[SemanticsProperties.Text].map { it.text })
            assertEquals(Role.Button, said.getOrNull(SemanticsProperties.Role))
            assertEquals(48f, bounds(tag).height.value, 1f)
        }
        assertEquals("the order", rows.map { it.first }, rows.map { it.first }.sortedBy { bounds(it).top })

        val menu = bounds(MENU)
        val clip = bounds(CLIP)
        assertEquals(196f, menu.width.value, 1f)
        assertEquals("inside the composer", 2f, (menu.left - bounds("composer_box").left).value, 1f)
        // The circle of the paperclip stands 4 dp inside its 48 dp target.
        // As the demo draws it: 10 dp over the closed composer.
        assertEquals("over the circle", 18f, (clip.top + 4.dp - menu.bottom).value, 1f)
        assertTrue("it lies over the field", menu.bottom > bounds(INPUT).top)
    }

    @Test
    fun aPressOutsideBackAndASecondPressCloseItAndDoNothingElse() {
        openById(IDLE)
        typeWithTheKeyboard("look at this")

        // Outside: the press on the chat's way back only closes the menu.
        openMenu()
        rule.onNodeWithTag("chat_up").performClick()
        rule.waitUntil(5_000) { !rule.shows(MENU) }
        rule.waitForIdle()
        assertTrue(rule.shows("chat_screen"))
        assertTrue("the keyboard stays", keyboardIsOpen())

        openMenu()
        rule.onNodeWithTag(CLIP).performClick()
        rule.waitUntil(5_000) { !rule.shows(MENU) }
        assertTrue("the keyboard stays", keyboardIsOpen())

        // Back closes the menu first, and the keyboard after it.
        openMenu()
        back()
        rule.waitUntil(5_000) { !rule.shows(MENU) }
        Thread.sleep(500) // A keyboard that closes needs a moment.
        assertTrue("the keyboard is still open", keyboardIsOpen())
        back()
        rule.waitUntil(5_000) { !keyboardIsOpen() }
        assertTrue(rule.shows("chat_screen"))

        assertEquals("look at this", written())
        assertTrue(asked.isEmpty())
    }

    @Test
    fun eachRowBringsItsPictureToTheMessageAndItGoes() {
        openById(IDLE)

        answer = { picked(listOf(picture("beach.png"))) }
        choose(PHOTOS)
        rule.waitUntil(5_000) { names().size == 1 }
        assertEquals(MediaStore.ACTION_PICK_IMAGES, asked.last().action)
        assertEquals("pictures only", "image/*", asked.last().type)
        assertEquals(10, asked.last().getIntExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, 0))

        answer = ::photographed
        choose(CAMERA)
        rule.waitUntil(5_000) { names().size == 2 }
        val photo = state.attachedFilesFor(IDLE).last()
        assertTrue(photo.name, Regex("Photo-\\d{8}-\\d{6}.*\\.jpg").matches(photo.name))
        assertEquals("image/jpeg", photo.mimeType)
        assertEquals(PickSource.CAMERA, photo.source)
        assertEquals(1, captures.listFiles()!!.size)

        val notes = File(context.cacheDir, "notes.txt").apply { writeText("made up") }
        answer = { picked(listOf(notes)) }
        choose(FILES)
        rule.waitUntil(5_000) { names().size == 3 }
        assertEquals(Intent.ACTION_OPEN_DOCUMENT, asked.last().action)
        assertEquals("beach.png", names().first())
        assertEquals("notes.txt", names().last())

        val sent = names()
        rule.onNodeWithTag("composer_action").performClick()
        rule.waitUntil(10_000) {
            state.conversation?.items.orEmpty().any { item ->
                (item.body as? ItemBody.User)?.files?.map { it.name } == sent
            }
        }
    }

    @Test
    fun aCameraThatIsLeftBringsNothingAndNoneSaysSo() {
        openById(IDLE)

        answer = { cancelled() }
        choose(CAMERA)
        assertEquals(1, asked.size)
        rule.waitUntil(5_000) { captures.listFiles().orEmpty().isEmpty() }
        assertTrue(names().isEmpty())
        assertFalse(rule.shows(QUIET))

        answer = { throw ActivityNotFoundException() }
        choose(CAMERA)
        assertQuietly("No camera app on this phone")
        assertTrue(captures.listFiles().orEmpty().isEmpty())
        assertTrue(names().isEmpty())
    }

    @Test
    fun thePhotoArrivesWhenTheScreenIsMadeAnewUnderTheCamera() {
        openById(IDLE)
        val before = rule.activity
        answer = { intent ->
            before.recreate()
            photographed(intent)
        }

        openMenu()
        rule.onNodeWithTag(CAMERA).performClick()

        rule.waitUntil(10_000) { names().size == 1 }
        assertTrue("the screen was made anew", rule.activity !== before)
    }

    @Test
    fun aMessageNeverHasMoreThanTenFiles() {
        openById(IDLE)
        val many = (1..12).map { picture("p$it.png") }

        answer = { picked(many) }
        choose(FILES)
        rule.waitUntil(10_000) { names().size == 10 }
        assertQuietly("A message takes at most 10 files")

        // Full: no row opens anything.
        for (row in listOf(PHOTOS, CAMERA, FILES)) {
            choose(row)
            assertQuietly("A message takes at most 10 files")
        }
        assertEquals(1, asked.size)

        // With one place left, the picker takes one.
        rule.runOnUiThread { state.removeAttachedFile(IDLE, state.attachedFilesFor(IDLE).last().id) }
        answer = { picked(many.takeLast(2)) }
        choose(PHOTOS)
        assertFalse(asked.last().hasExtra(MediaStore.EXTRA_PICK_IMAGES_MAX))
        rule.waitUntil(5_000) { names().size == 10 }
        assertQuietly("A message takes at most 10 files")
    }

    @Test
    fun aShareOfTwelveFilesPutsTenOnTheMessage() {
        rule.awaitShown("home_list")
        val many = (1..12).map { Uri.fromFile(picture("s$it.png")) }
        val share = Intent(Intent.ACTION_SEND_MULTIPLE).apply {
            type = "image/png"
            putParcelableArrayListExtra(Intent.EXTRA_STREAM, ArrayList(many))
        }
        rule.runOnUiThread { rule.activity.deliverNewIntentForTest(share) }
        rule.waitUntil(10_000) { state.sharedIncomingFiles.isNotEmpty() }

        openById(IDLE)

        rule.waitUntil(5_000) { names().size == 10 }
        assertQuietly("A message takes at most 10 files")
    }

    @Test
    fun aDraftHasTheMenuToo() {
        openDraft()
        answer = { picked(listOf(picture("beach.png"))) }

        choose(PHOTOS)

        val place = state.activeDraft!!.draft.place
        rule.waitUntil(5_000) { state.attachedFilesForPlace(place).map { it.name } == listOf("beach.png") }
        rule.awaitShown("composer_attachments")
    }

    @Test
    fun whileHeEditsAQueuedMessageThereIsNoMenu() {
        openById(RUNNING)
        openMenu()
        val queued = state.conversation!!.queue.messages.first()

        rule.runOnUiThread { state.beginEditQueued(RUNNING, queued.id, queued.text) }

        rule.waitUntil(5_000) { !rule.shows(MENU) }
        rule.onNodeWithTag(CLIP).performClick()
        rule.waitForIdle()
        assertFalse(rule.shows(MENU))
    }

    @Test
    @Phone(height = 760, fontScale = 2f)
    fun atTwiceTheTextNoLabelIsCut() {
        openById(IDLE)
        openMenu()

        for (label in listOf("Photos", "Camera", "Files")) {
            val layouts = mutableListOf<TextLayoutResult>()
            rule.onNodeWithText(label, useUnmergedTree = true)
                .assertIsDisplayed()
                .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
            // Not hasVisualOverflow: the result that semantics gives back is laid out again in
            // the widest space there was, so it calls every short label cut.
            val laid = layouts.single()
            assertTrue("$label is cut", laid.multiParagraph.maxIntrinsicWidth <= laid.size.width)
            assertTrue("$label is cut", laid.multiParagraph.height <= laid.size.height)
            assertEquals("$label is broken", 1, laid.lineCount)
        }
        val menu = bounds(MENU)
        val root = rule.onRoot().getUnclippedBoundsInRoot()
        assertTrue("the menu leaves the screen", menu.top >= 0.dp && menu.right <= root.right)
    }

    @Test
    fun theFocusOfTalkBackComesBackToThePaperclip() {
        openById(IDLE)
        val automation = instrumentation.uiAutomation
        val flags = automation.serviceInfo.flags
        automation.serviceInfo = automation.serviceInfo.apply {
            this.flags = flags or AccessibilityServiceInfo.FLAG_REQUEST_TOUCH_EXPLORATION_MODE
        }
        try {
            val manager = context.getSystemService(AccessibilityManager::class.java)
            rule.waitUntil(5_000) { manager.isTouchExplorationEnabled }
            fun spoken(node: AccessibilityNodeInfo?): List<String> {
                if (node == null) return emptyList()
                val own = listOfNotNull(node.contentDescription?.toString(), node.text?.toString())
                return own + (0 until node.childCount).flatMap { spoken(node.getChild(it)) }
            }
            // Each node says whether the reader's focus is on it. The system's own record of the
            // focus stays empty here, since Compose tells it only when a screen reader runs.
            fun holder(node: AccessibilityNodeInfo?): AccessibilityNodeInfo? {
                if (node == null) return null
                node.refresh()
                if (node.isAccessibilityFocused) return node
                return (0 until node.childCount).firstNotNullOfOrNull { holder(node.getChild(it)) }
            }
            fun focused() = spoken(holder(automation.rootInActiveWindow))

            openMenu()
            back()
            rule.waitUntil(5_000) { !rule.shows(MENU) }

            rule.waitUntil(5_000) { "Attach a file" in focused() }
        } finally {
            automation.serviceInfo = automation.serviceInfo.apply { this.flags = flags }
        }
    }
}
