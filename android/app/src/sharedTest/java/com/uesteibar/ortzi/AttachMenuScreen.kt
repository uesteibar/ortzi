package com.uesteibar.ortzi

import android.app.Activity
import android.app.Instrumentation
import android.content.ClipData
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.provider.MediaStore
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.height
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.rules.TestRule
import org.junit.runners.model.Statement

/**
 * The menu at the paperclip, over the fixture. The system's picker and camera are stand-ins: they
 * take the app's own intent and answer it.
 */

/** What the tests of [OrtziAttachMenuTest] share, on the JVM and on the emulator. */
abstract class AttachMenuScreen {

    companion object {
        const val IDLE = "c_civic"
        const val RUNNING = "s_mer378"
        const val INPUT = "composer_input"
        const val CLIP = "composer_attach"
        const val MENU = "attach_menu"
        const val PHOTOS = "attach_photos"
        const val CAMERA = "attach_camera"
        const val FILES = "attach_files"
        const val QUIET = "composer_attachment_error"
    }
    protected annotation class Phone(val height: Int, val fontScale: Float = 1f)

    protected val instrumentation = InstrumentationRegistry.getInstrumentation()

    protected val context = instrumentation.targetContext

    /** The screen takes the test's size before the activity starts, and is given back after. */
    @get:Rule(order = 0)
    val screen = TestRule { base, description ->
        val phone = description.getAnnotation(Phone::class.java) ?: return@TestRule base
        object : Statement() {
            override fun evaluate() = onScreen(360, phone.height, phone.fontScale) { base.evaluate() }
        }
    }

    @get:Rule(order = 1)
    val rule = createDemoComposeRule()

    protected val state get() = (rule.activity.application as OrtziApp).ortziState

    /** What the system was asked for, and what it answers. */
    protected val asked = mutableListOf<Intent>()

    protected var answer: (Intent) -> Instrumentation.ActivityResult? = { cancelled() }

    protected val system = object : Instrumentation.ActivityMonitor() {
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

    protected val captures get() = File(context.cacheDir, "captures")

    @Before
    fun standIn() {
        instrumentation.addMonitor(system)
    }

    @After
    fun leave() {
        instrumentation.removeMonitor(system)
    }

    protected fun back() {
        pressSystemBack()
        rule.waitForIdle()
    }

    protected fun openById(conversationId: String) {
        rule.awaitShown("home_list")
        rule.runOnUiThread { state.openConversation(conversationId) }
        rule.awaitShown("chat_screen")
        rule.awaitShown(INPUT)
    }

    protected fun openMenu() {
        rule.onNodeWithTag(CLIP).performClick()
        rule.awaitShown(MENU)
        rule.waitForIdle()
    }

    protected fun names(conversationId: String = IDLE) = state.attachedFilesFor(conversationId).map { it.name }

    protected fun picture(name: String, format: Bitmap.CompressFormat = Bitmap.CompressFormat.PNG): File {
        val bitmap = Bitmap.createBitmap(320, 240, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(Color.rgb(90, 130, 170))
        val file = File(context.cacheDir, name)
        file.outputStream().use { bitmap.compress(format, 90, it) }
        return file
    }

    protected fun cancelled() = Instrumentation.ActivityResult(Activity.RESULT_CANCELED, null)

    protected fun picked(files: List<File>): Instrumentation.ActivityResult {
        val uris = files.map { Uri.fromFile(it) }
        val data = Intent()
        data.clipData = ClipData.newRawUri(null, uris.first()).apply {
            uris.drop(1).forEach { addItem(ClipData.Item(it)) }
        }
        return Instrumentation.ActivityResult(Activity.RESULT_OK, data)
    }

    protected fun photographed(intent: Intent): Instrumentation.ActivityResult {
        @Suppress("DEPRECATION")
        val into = intent.getParcelableExtra<Uri>(MediaStore.EXTRA_OUTPUT)!!
        val shot = picture("shot.jpg", Bitmap.CompressFormat.JPEG)
        context.contentResolver.openOutputStream(into)!!.use { it.write(shot.readBytes()) }
        return Instrumentation.ActivityResult(Activity.RESULT_OK, null)
    }

    protected fun choose(row: String) {
        openMenu()
        rule.onNodeWithTag(row).performClick()
        rule.waitUntil(5_000) { !rule.shows(MENU) }
        rule.waitForIdle()
    }
}
