package com.uesteibar.ortzi

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Intent
import android.provider.MediaStore
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

@RunWith(AndroidJUnit4::class)
class OrtziAttachMenuTest : AttachMenuScreen() {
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
