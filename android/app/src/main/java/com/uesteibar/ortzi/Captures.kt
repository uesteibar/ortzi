package com.uesteibar.ortzi

import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.TimeUnit

/** Where the camera writes a photo for a message: the app's cache, never the gallery. */
object Captures {
    const val DIRECTORY = "captures"

    private val KEPT_FOR_MS = TimeUnit.DAYS.toMillis(1)

    /** A name that no file has yet. The camera makes the file. */
    fun newFile(directory: File, now: Long): File {
        val stem = "Photo-" + SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date(now))
        return generateSequence(1) { it + 1 }
            .map { File(directory, if (it == 1) "$stem.jpg" else "$stem-$it.jpg") }
            .first { !it.exists() }
    }

    /** At app start. A younger one can be a photo that the camera still owes this start. */
    fun removeOld(directory: File, now: Long) {
        directory.listFiles()
            ?.filter { now - it.lastModified() > KEPT_FOR_MS }
            ?.forEach { it.delete() }
    }
}
