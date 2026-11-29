package com.r914studio.unidown

// Saves downloads straight into the gallery (Pictures/UniDown and
// Movies/UniDown), as the iPad saves them to Photos. Falls back to the share
// sheet. Port of PhotoSaver.swift.

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.media.MediaScannerConnection
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import java.io.File

object MediaSaver {
    private fun mime(file: File, kind: SavedKind): String =
        MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase())
            ?: if (kind == SavedKind.Video) "video/mp4" else "image/jpeg"

    fun save(context: Context, files: List<DownloadedFile>) {
        for (f in files) saveOne(context, f)
    }

    private fun saveOne(context: Context, f: DownloadedFile) {
        val video = f.kind == SavedKind.Video
        if (Build.VERSION.SDK_INT >= 29) {
            val collection = if (video) MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            else MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, f.file.name)
                put(MediaStore.MediaColumns.MIME_TYPE, mime(f.file, f.kind))
                put(MediaStore.MediaColumns.RELATIVE_PATH, (if (video) Environment.DIRECTORY_MOVIES else Environment.DIRECTORY_PICTURES) + "/UniDown")
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(collection, values) ?: throw EngineError("Couldn't save to the gallery.")
            try {
                resolver.openOutputStream(uri)!!.use { out -> f.file.inputStream().use { it.copyTo(out) } }
                resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
            } catch (e: Exception) {
                resolver.delete(uri, null, null)
                throw EngineError("Couldn't save to the gallery.")
            }
        } else {
            // Android 8–9: write into the public folder (needs the storage permission) and index it.
            val base = Environment.getExternalStoragePublicDirectory(if (video) Environment.DIRECTORY_MOVIES else Environment.DIRECTORY_PICTURES)
            val dir = File(base, "UniDown").apply { mkdirs() }
            var target = File(dir, f.file.name)
            var n = 1
            while (target.exists()) target = File(dir, "${f.file.nameWithoutExtension}_${n++}.${f.file.extension}")
            try {
                f.file.copyTo(target)
            } catch (e: Exception) {
                throw EngineError("Storage access is off. Allow it in Settings › Apps › UniDown › Permissions.")
            }
            MediaScannerConnection.scanFile(context, arrayOf(target.path), arrayOf(mime(f.file, f.kind)), null)
        }
    }

    /** The system share sheet (Save to Files, Drive, Nearby Share, …) for the given files. */
    fun share(context: Context, files: List<DownloadedFile>) {
        val uris = ArrayList(files.map { FileProvider.getUriForFile(context, "${context.packageName}.files", it.file) })
        val intent = if (uris.size == 1) Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris[0])
        else Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
        intent.type = if (files.all { it.kind == SavedKind.Video }) "video/*" else if (files.all { it.kind == SavedKind.Image }) "image/*" else "*/*"
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        context.startActivity(Intent.createChooser(intent, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
