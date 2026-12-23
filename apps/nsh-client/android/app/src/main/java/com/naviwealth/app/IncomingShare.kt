package com.naviwealth.app

import android.app.Activity
import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import com.longbridge.nsh.NshView
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors

/**
 * Files opened with NaviWealth and content shared from another app. Shared text and
 * up to four `content:` streams are copied off the main thread into the app's cache [DIR] and announced
 * once as `share.received`; NSH keeps the event until the Rust app subscribes. Rust validates, reads and
 * removes each copy. Only a complete owner-shared bank transaction notice is normalized locally;
 * nothing here uploads or saves a record.
 */
internal class IncomingShare(private val activity: Activity, private val nsh: NshView) {
    companion object {
        /** Must match `FOLDER` in `src/platform/incoming.rs`. */
        const val DIR = "naviwealth-incoming"
        private const val MAX_FILES = 4
        private const val MAX_BYTES = 25L * 1024 * 1024
        private const val MAX_TEXT = 4000
        private const val STALE_MS = 24L * 60 * 60 * 1000
    }

    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private val folder = File(activity.cacheDir, DIR)
    @Volatile private var destroyed = false

    init {
        worker.execute {
            // Earlier app versions staged copies in filesDir; this process uses cacheDir.
            clearCopies(File(activity.filesDir, DIR), Long.MAX_VALUE)
            clearCopies(folder, System.currentTimeMillis() - STALE_MS)
        }
    }

    fun receive(intent: Intent?) {
        if (intent?.action == Intent.ACTION_VIEW) {
            val uri = intent.data ?: return
            if (!acceptable(uri) || intent.flags and Intent.FLAG_GRANT_READ_URI_PERMISSION == 0) return
            worker.execute {
                if (destroyed) return@execute
                val file = copy(uri, opening = true)
                main.post {
                    if (destroyed) {
                        file?.let { File(it.getValue("path")).delete() }
                    } else {
                        nsh.send("share.received", mapOf("opening" to true, "files" to listOfNotNull(file)))
                    }
                }
            }
            return
        }
        val action = intent?.action
        if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return
        val original = intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
        val text = original.take(MAX_TEXT)
        val sharedUris = streams(intent)
        val uris = sharedUris.filter(::acceptable).take(MAX_FILES)
        worker.execute {
            if (destroyed) return@execute
            val files = uris.mapNotNull { copy(it) }
            val sharedText = if (sharedUris.isEmpty() && original.length <= MAX_TEXT) {
                BankSmsParser.fromShare(text) ?: text
            } else text
            main.post {
                if (destroyed) {
                    files.forEach { File(it.getValue("path")).delete() }
                } else if (files.isNotEmpty() || sharedText.isNotBlank()) {
                    nsh.send("share.received", mapOf("text" to sharedText, "files" to files))
                }
            }
        }
    }

    fun destroy() {
        destroyed = true
        worker.shutdown()
    }

    private fun clearCopies(directory: File, olderThan: Long) {
        directory.listFiles()?.forEach { file ->
            val generatedName = runCatching { UUID.fromString(file.name).toString() }.getOrNull()
            if (generatedName == file.name && file.isFile && file.lastModified() < olderThan) {
                file.delete()
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun streams(intent: Intent): List<Uri> =
        if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
            if (Build.VERSION.SDK_INT >= 33) {
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
            } else {
                intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty()
            }
        } else {
            listOfNotNull(
                if (Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM)
                },
            )
        }

    /** Only other apps' `content:` streams: never `file:` paths, never this app's own provider. */
    private fun acceptable(uri: Uri): Boolean =
        uri.scheme == ContentResolver.SCHEME_CONTENT && uri.authority?.startsWith(activity.packageName) != true

    private fun copy(uri: Uri, opening: Boolean = false): Map<String, String>? {
        val target = File(folder, UUID.randomUUID().toString())
        return try {
            folder.mkdirs()
            val resolver = activity.contentResolver
            val name = displayName(uri).takeLast(120)
            val mime = resolver.getType(uri).orEmpty()
            val info = mapOf("path" to target.absolutePath, "name" to name, "mime" to mime)
            val extension = name.substringAfterLast('.', "").lowercase()
            if (opening && extension == "nwbk") {
                copyBackup(activity, uri, target)
                return info
            }
            if (opening && extension !in setOf("csv", "xlsx", "nshpkg")) return null
            val limit = if (opening && extension == "nshpkg") 256L * 1024 else MAX_BYTES
            val input = resolver.openInputStream(uri) ?: return null
            input.use { source ->
                target.outputStream().use { sink ->
                    val buffer = ByteArray(64 * 1024)
                    var total = 0L
                    while (true) {
                        val read = source.read(buffer)
                        if (read < 0) break
                        total += read
                        if (total > limit) throw IllegalStateException("share_too_large")
                        sink.write(buffer, 0, read)
                    }
                }
            }
            info
        } catch (_: Exception) {
            target.delete()
            null
        }
    }

    private fun displayName(uri: Uri): String =
        try {
            activity.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            } ?: uri.lastPathSegment.orEmpty()
        } catch (_: Exception) {
            ""
        }
}
