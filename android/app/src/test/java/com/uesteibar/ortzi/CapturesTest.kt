package com.uesteibar.ortzi

import java.io.File
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class CapturesTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val now = 1_800_000_000_000L

    private fun capture(name: String, hoursAgo: Long): File =
        folder.newFile(name).apply { setLastModified(now - TimeUnit.HOURS.toMillis(hoursAgo)) }

    /** The app can be ended while the camera is in front: its photo comes to the next start. */
    @Test
    fun aStartRemovesTheOldPhotosAndKeepsTheOneStillOnItsWay() {
        capture("old.jpg", hoursAgo = 25)
        capture("fresh.jpg", hoursAgo = 1)

        Captures.removeOld(folder.root, now)

        assertEquals(listOf("fresh.jpg"), folder.root.list()!!.toList())
    }

    @Test
    fun twoPhotosOfOneSecondHaveTwoFiles() {
        val first = Captures.newFile(folder.root, now)
        first.writeText("one")

        val second = Captures.newFile(folder.root, now)

        assertEquals(first.nameWithoutExtension + "-2.jpg", second.name)
    }
}
