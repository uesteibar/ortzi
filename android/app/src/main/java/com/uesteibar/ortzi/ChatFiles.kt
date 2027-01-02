package com.uesteibar.ortzi

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.webkit.MimeTypeMap
import androidx.annotation.RequiresApi
import androidx.compose.runtime.mutableStateMapOf
import androidx.core.content.FileProvider
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ortzi_core.FileKind
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.nameToKeep
import java.io.File
import java.io.IOException
import java.util.Locale
import java.util.concurrent.atomic.AtomicInteger

/** What he wants with a file of a message. */
internal enum class FileAct { OPEN, SAVE, SHARE }

/** What goes on with a file of a message. */
internal sealed interface FileWork {
    class Getting(val act: FileAct) : FileWork

    /** [words] say where it is. */
    class Saved(val words: String) : FileWork
    class Failed(val act: FileAct, val reason: String) : FileWork
}

/** A file, and the message that shows it. */
internal data class FileOf(val conversationId: String, val itemId: String, val file: FileRef)

/** What the phone does with a file that is here. A test has its own: no other app comes up then. */
internal interface FileHost {
    /** The folder of the files that were got, where nothing else is. */
    val folder: File

    /** False when there is no app for it. */
    fun open(file: File, type: String): Boolean

    /** False when there is no app for it. */
    fun share(file: File, type: String): Boolean

    /** Puts a copy where he finds it, beside what is there, and says where that is. */
    fun keep(file: File, type: String, picture: Boolean): String
}

/**
 * Gets the files of messages, and opens, saves or shares them. What goes on is kept here and not in
 * the rows, as those out of sight are not drawn, and as the viewer saves the same files.
 */
internal class ChatFiles(private val host: FileHost, private val core: () -> CoreClient?) {
    private data class Key(val conversationId: String, val itemId: String, val fileId: String)

    private val FileOf.key get() = Key(conversationId, itemId, file.id)
    private val works = mutableStateMapOf<Key, FileWork>()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val made = AtomicInteger()

    /** What is over before a file is got: what an earlier run left goes, and so does a stop. */
    private var before: Job = scope.launch(Dispatchers.IO) { host.folder.deleteRecursively() }

    fun workOn(of: FileOf): FileWork? = works[of.key]

    fun start(act: FileAct, of: FileOf) {
        val core = core() ?: return
        val mine = FileWork.Getting(act)
        works[of.key] = mine
        scope.launch {
            val done = try {
                before.join()
                val file = withContext(Dispatchers.IO) { get(core, of) }
                // He stopped it, or wants something else with it by now.
                if (works[of.key] !== mine) return@launch
                finish(act, of.file, file)
            } catch (e: OrtziException) {
                FileWork.Failed(act, (e as? OrtziException.Refused)?.reason ?: NOT_HERE)
            } catch (_: IOException) {
                FileWork.Failed(act, NOT_SAVED)
            }
            if (works[of.key] !== mine) return@launch
            if (done == null) {
                works.remove(of.key)
                return@launch
            }
            works[of.key] = done
            if (done !is FileWork.Saved) return@launch
            delay(SAVED_MS)
            if (works[of.key] === done) works.remove(of.key)
        }
    }

    fun stop(of: FileOf) {
        works.remove(of.key)
        val core = core() ?: return
        before = scope.launch(Dispatchers.IO) {
            try {
                core.stopFile(of.file.id)
            } catch (_: IllegalStateException) {
                // A core that was closed gets nothing any more.
            }
        }
    }

    /** The files that play in the chat, got once into the cache. */
    private val played = mutableMapOf<Key, File>()
    private val gettingToPlay = mutableMapOf<Key, Deferred<File>>()

    /**
     * Gets a file that plays in the chat into the cache, once, and says where it is. On the main
     * thread. Throws [PlayFailed] with the words of why not.
     */
    suspend fun toPlay(of: FileOf): File {
        played[of.key]?.takeIf { it.exists() }?.let { return it }
        val core = core() ?: throw PlayFailed(NOT_CONNECTED)
        val got = gettingToPlay.getOrPut(of.key) {
            scope.async {
                before.join()
                withContext(Dispatchers.IO) { get(core, of) }
            }
        }
        return try {
            got.await().also { played[of.key] = it }
        } catch (e: OrtziException) {
            throw PlayFailed((e as? OrtziException.Refused)?.reason ?: NOT_HERE)
        } catch (_: IOException) {
            throw PlayFailed(NOT_LOADED)
        } finally {
            gettingToPlay.remove(of.key)
        }
    }

    /**
     * Gets a bot's HTML anew and reads it, no more than [most] bytes; nothing of it stays. On the
     * main thread. Throws [PlayFailed] with the words of why not.
     */
    suspend fun toShow(of: FileOf, most: Long): ByteArray {
        val core = core() ?: throw PlayFailed(NOT_CONNECTED)
        return try {
            before.join()
            withContext(Dispatchers.IO) {
                val file = get(core, of)
                try {
                    if (file.length() > most) throw PlayFailed(TOO_LARGE)
                    file.readBytes()
                } finally {
                    file.parentFile?.deleteRecursively()
                }
            }
        } catch (e: OrtziException) {
            throw PlayFailed((e as? OrtziException.Refused)?.reason ?: NOT_HERE)
        } catch (_: IOException) {
            throw PlayFailed(NOT_LOADED)
        }
    }

    fun close() = scope.cancel()

    /** Gets a file into a folder of its own, so that it keeps its name. */
    private fun get(core: CoreClient, of: FileOf): File {
        val folder = File(host.folder, made.incrementAndGet().toString())
        folder.mkdirs()
        val file = File(folder, nameToKeep(of.file.name))
        try {
            core.getFile(of.conversationId, of.itemId, of.file.id, file.path)
        } catch (e: OrtziException) {
            folder.delete()
            throw e
        } catch (e: IllegalStateException) {
            // The core was closed: he went to another gateway.
            throw IOException(e)
        }
        return file
    }

    private suspend fun finish(act: FileAct, of: FileRef, file: File): FileWork? {
        val type = typeOf(of)
        return when (act) {
            FileAct.OPEN -> if (host.open(file, type)) null else FileWork.Failed(act, NO_APP)
            FileAct.SHARE -> if (host.share(file, type)) null else FileWork.Failed(act, NO_APP)
            FileAct.SAVE -> withContext(Dispatchers.IO) {
                try {
                    FileWork.Saved(host.keep(file, type, picture = of.kind == FileKind.IMAGE))
                } finally {
                    file.parentFile?.deleteRecursively()
                }
            }
        }
    }

    private companion object {
        /** How long it says that a file is saved. */
        const val SAVED_MS = 2_500L
        const val NOT_HERE = "It is not in this chat"
        const val NOT_SAVED = "It could not be saved"
        const val NO_APP = "No app here opens it"
        const val NOT_CONNECTED = "Not connected"
        const val NOT_LOADED = "It did not load"
        const val TOO_LARGE = "It is larger than 2 MB"
    }
}

/** A file that plays could not be got. [reason] can be shown. */
internal class PlayFailed(val reason: String) : Exception(reason)

/** The type that goes with the ending of a file, as other apps read it, or else what the core says. */
private fun typeOf(file: FileRef): String {
    val ending = file.name.substringAfterLast('.', "").lowercase(Locale.ROOT)
    val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ending)
    val fits = type != null && (file.kind != FileKind.IMAGE || type.startsWith("image/"))
    return if (fits) type else file.mimeType
}

internal const val SAVED_TO_PHOTOS = "Saved to Photos"
internal const val SAVED_TO_DOWNLOADS = "Saved to Downloads"

internal class AndroidFileHost(context: Context) : FileHost {
    private val app = context.applicationContext

    /** The folder "opened" of res/xml/file_paths.xml. */
    override val folder = File(app.cacheDir, "opened")

    private fun uriOf(file: File): Uri =
        FileProvider.getUriForFile(app, "${app.packageName}.fileprovider", file)

    override fun open(file: File, type: String): Boolean = start(
        Intent(Intent.ACTION_VIEW)
            .setDataAndType(uriOf(file), type)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
    )

    override fun share(file: File, type: String): Boolean {
        val uri = uriOf(file)
        val send = Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, uri)
        // The sheet of the system shows the picture, and passes the permission on.
        send.clipData = ClipData.newRawUri(null, uri)
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return start(Intent.createChooser(send, null))
    }

    private fun start(intent: Intent): Boolean = try {
        app.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        true
    } catch (_: ActivityNotFoundException) {
        false
    }

    override fun keep(file: File, type: String, picture: Boolean): String {
        // Before, it takes the permission to write everywhere.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) throw OrtziException.Refused(TOO_OLD)
        if (picture) {
            val photos = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            put(file, type, photos, Environment.DIRECTORY_PICTURES)
            return SAVED_TO_PHOTOS
        }
        val downloads = MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        put(file, type, downloads, Environment.DIRECTORY_DOWNLOADS)
        return SAVED_TO_DOWNLOADS
    }

    /** The system gives it a number when its name is taken. */
    @RequiresApi(Build.VERSION_CODES.Q)
    private fun put(file: File, type: String, collection: Uri, folder: String) {
        val resolver = app.contentResolver
        val row = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
            put(MediaStore.MediaColumns.MIME_TYPE, type)
            put(MediaStore.MediaColumns.RELATIVE_PATH, folder)
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        var uri: Uri? = null
        try {
            uri = resolver.insert(collection, row) ?: throw IOException(file.name)
            val out = resolver.openOutputStream(uri) ?: throw IOException(file.name)
            out.use { file.inputStream().use { from -> from.copyTo(it) } }
            resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            uri?.let { resolver.delete(it, null, null) }
            // The store of the system says no with many kinds of exceptions.
            throw IOException(e)
        }
    }

    private companion object {
        const val TOO_OLD = "Saving needs Android 10"
    }
}
