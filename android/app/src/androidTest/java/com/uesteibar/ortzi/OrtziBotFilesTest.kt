package com.uesteibar.ortzi

import android.provider.MediaStore
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** The files and pictures in the messages of a chat, and the pictures over the whole window. */
@RunWith(AndroidJUnit4::class)
class OrtziBotFilesTest : BotFilesScreen() {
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
}
