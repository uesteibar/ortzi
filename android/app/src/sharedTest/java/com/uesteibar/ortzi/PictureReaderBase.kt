package com.uesteibar.ortzi

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File

/** What the tests of [PictureReaderTest] share, on the JVM and on the emulator. */

abstract class PictureReaderBase {
    protected val context = InstrumentationRegistry.getInstrumentation().targetContext

    protected val reader = AndroidAttachmentReader(context)

    protected fun file(name: String, bytes: ByteArray): File =
        File(context.cacheDir, "pictures-test").apply { mkdirs() }.resolve(name).apply { writeBytes(bytes) }

    protected fun asset(name: String): File = file(name, testPicture(name))

    protected fun read(file: File, source: PickSource): AttachmentReadResult.Ready {
        val uri = Uri.fromFile(file).toString()
        val accepted = AttachmentValidator.inspectAndAccept(reader, uri, "att_1")
        val picked = (accepted as AttachmentInspectOutcome.Accepted).file.copy(source = source)
        return reader.read(picked) as AttachmentReadResult.Ready
    }

    protected fun decode(bytes: ByteArray): Bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)!!
}
