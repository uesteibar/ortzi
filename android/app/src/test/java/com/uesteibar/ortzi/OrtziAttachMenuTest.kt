package com.uesteibar.ortzi

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.provider.MediaStore
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.getUnclippedBoundsInRoot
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
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.robolectric.Shadows.shadowOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class OrtziAttachMenuTest : AttachMenuScreen() {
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
        rule.awaitKeyboard(INPUT)
        rule.awaitStill()
        rule.onNodeWithTag(INPUT).performTextReplacement(text)
        rule.waitForIdle()
    }

    private fun written(): String = rule.onNodeWithTag(INPUT).fetchSemanticsNode()
        .config.getOrNull(SemanticsProperties.EditableText)?.text.orEmpty()

    private fun bounds(tag: String) =
        rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot()

    private fun assertQuietly(line: String) {
        rule.waitUntil(5_000) { rule.shows(QUIET) }
        rule.onNodeWithText(line).assertIsDisplayed()
    }

    @Test
    fun thePaperclipOpensThreeRowsOverTheFieldAndTheKeyboardStays() {
        openById(IDLE)
        typeWithTheKeyboard("look at this")

        openMenu()

        // The keyboard stays: OrtziSlashTest.inASmallWindowTheFieldStaysInSight, on the emulator, with the
        // list of skills over the field.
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

        openMenu()
        rule.onNodeWithTag(CLIP).performClick()
        rule.waitUntil(5_000) { !rule.shows(MENU) }

        // Back closes the menu first. The keyboard under Back:
        // OrtziSlashTest.backClosesTheListFirstAndThenTheKeyboard, on the emulator, with the list of skills.
        openMenu()
        back()
        rule.waitUntil(5_000) { !rule.shows(MENU) }
        assertTrue(rule.shows("chat_screen"))

        assertEquals("look at this", written())
        assertTrue(asked.isEmpty())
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
        // The camera stays open. Robolectric sends an answer only to the screen that asked, so the test
        // gives it to the screen that is there then, under the request's code, as a phone does.
        answer = { null }

        openMenu()
        rule.onNodeWithTag(CAMERA).performClick()
        val camera = shadowOf(before).nextStartedActivityForResult
        rule.activityRule.scenario.recreate()
        val photo = photographed(camera.intent)
        rule.runOnUiThread {
            rule.activity.activityResultRegistry.dispatchResult(camera.requestCode, photo.resultCode, photo.resultData)
        }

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
}
