package com.uesteibar.ortzi

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.ImageRef
import java.io.ByteArrayOutputStream
import java.io.File

/** What the tests of [OrtziLargePictureTest] share, on the JVM and on the emulator. */

abstract class LargePictureScreen {

    companion object {
        const val WAIT_MS = 30_000L
        const val WIDTH = 8000
        const val HEIGHT = 6000
        /** Lines so thin that they are one grey when the whole picture is on a phone. */
        const val LINE = 6
    }
    @get:Rule
    val rule = createComposeRule()

    protected object NoPhone : FileHost {
        override val folder = File("none")
        override fun open(file: File, type: String) = false
        override fun share(file: File, type: String) = false
        override fun keep(file: File, type: String, picture: Boolean) = ""
    }

    internal val files = ChatFiles(NoPhone) { null }

    protected fun jpeg(width: Int, height: Int, draw: (Canvas) -> Unit): ByteArray {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.RGB_565)
        draw(Canvas(bitmap))
        val out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, 90, out)
        bitmap.recycle()
        return out.toByteArray()
    }

    protected fun photo() = jpeg(WIDTH, HEIGHT) { canvas ->
        canvas.drawColor(Color.WHITE)
        val ink = Paint().apply { color = Color.BLACK }
        for (x in 0 until WIDTH step LINE * 2) {
            canvas.drawRect(x.toFloat(), 0f, (x + LINE).toFloat(), HEIGHT.toFloat(), ink)
        }
    }

    protected fun file(name: String, image: ImageRef?, gone: String? = null) =
        FileRef("id_$name", name, "image/jpeg", FileKind.IMAGE, 4_000_000uL, image, opens = true, gone)
}
