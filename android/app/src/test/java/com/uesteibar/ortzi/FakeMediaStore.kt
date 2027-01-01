package com.uesteibar.ortzi

import android.content.ContentProvider
import android.content.ContentUris
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import java.io.File

/** Robolectric has no MediaStore. This one keeps what is saved to the downloads and the pictures, no more. */
class FakeMediaStore : ContentProvider() {
    private class Row(val collection: String, val values: ContentValues, val file: File)

    private val rows = sortedMapOf<Long, Row>()
    private var next = 1L

    override fun onCreate() = true

    /** content://media/VOLUME/downloads[/ID] and content://media/VOLUME/images/media[/ID]. */
    private fun collection(uri: Uri) = uri.pathSegments[1]

    private fun id(uri: Uri) = uri.lastPathSegment?.toLongOrNull()

    override fun insert(uri: Uri, values: ContentValues?): Uri {
        val id = next++
        rows[id] = Row(collection(uri), ContentValues(values), File(context!!.cacheDir, "media-$id"))
        return ContentUris.withAppendedId(uri, id)
    }

    override fun query(uri: Uri, projection: Array<String>?, selection: String?, args: Array<String>?, order: String?): Cursor {
        val columns = projection ?: arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DISPLAY_NAME)
        val cursor = MatrixCursor(columns)
        for ((id, row) in rows) {
            if (row.collection != collection(uri) || id(uri)?.let { it != id } == true) continue
            cursor.addRow(columns.map { if (it == MediaStore.MediaColumns._ID) id else row.values.get(it) })
        }
        return cursor
    }

    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<String>?): Int {
        val row = rows[id(uri)] ?: return 0
        row.values.putAll(values)
        return 1
    }

    override fun delete(uri: Uri, selection: String?, args: Array<String>?): Int =
        if (rows.remove(id(uri)) != null) 1 else 0

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor =
        ParcelFileDescriptor.open(rows.getValue(id(uri)!!).file, ParcelFileDescriptor.parseMode(mode))

    override fun getType(uri: Uri): String? = rows[id(uri)]?.values?.getAsString(MediaStore.MediaColumns.MIME_TYPE)
}
