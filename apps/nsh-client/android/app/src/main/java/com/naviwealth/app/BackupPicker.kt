package com.naviwealth.app

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.os.storage.StorageManager
import com.longbridge.nsh.NshHostReply
import com.longbridge.nsh.NshView
import java.io.File
import java.util.concurrent.Executors

/** Keep encrypted backups out of Binder, the JS bridge and the JVM heap. */
internal class BackupPicker(private val activity: Activity, nsh: NshView) {
    private val worker = Executors.newSingleThreadExecutor()
    private val directory = File(activity.cacheDir, "naviwealth-imports")
    private var pending: NshHostReply? = null

    init {
        worker.execute {
            directory.listFiles()?.forEach { file ->
                if (file.lastModified() < System.currentTimeMillis() - 86_400_000L) file.delete()
            }
        }
        nsh.handle("storage.pickBackup") { _, reply ->
            activity.runOnUiThread {
                if (pending != null) {
                    reply.reject("busy")
                } else {
                    pending = reply
                    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("*/*")
                    @Suppress("DEPRECATION")
                    runCatching { activity.startActivityForResult(intent, REQUEST) }.onFailure {
                        pending = null
                        reply.reject("picker_unavailable")
                    }
                }
            }
        }
    }

    fun result(result: Int, data: Intent?) {
        val reply = pending ?: return
        pending = null
        val uri = data?.data
        if (result != Activity.RESULT_OK || uri == null) {
            reply.resolve(false)
            return
        }
        if (uri.scheme != "content") {
            reply.reject("invalid_backup_uri")
            return
        }
        worker.execute {
            val resolver = activity.contentResolver
            var partial: File? = null
            runCatching {
                val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                    ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "NaviWealth.nwbk"
                directory.mkdirs()
                val target = File.createTempFile("picked-", ".nwbk", directory)
                partial = target
                copyBackup(activity, uri, target)
                mapOf("path" to target.absolutePath, "name" to name)
            }.onSuccess { info ->
                activity.runOnUiThread { if (!activity.isDestroyed) reply.resolve(info) }
            }.onFailure {
                partial?.delete()
                activity.runOnUiThread { if (!activity.isDestroyed) reply.reject("backup_read_failed") }
            }
        }
    }

    fun destroy() {
        pending = null
        worker.shutdownNow()
    }

    companion object {
        const val REQUEST = 0x4e57
    }
}

/** Both Android file entry points stage encrypted backups without loading them into memory. */
internal fun copyBackup(activity: Activity, uri: Uri, target: File) {
    requireNotNull(activity.contentResolver.openInputStream(uri)).use { input ->
        target.outputStream().buffered().use { output ->
            val buffer = ByteArray(128 * 1024)
            val storage = requireNotNull(activity.getSystemService(StorageManager::class.java))
            val volume = storage.getUuidForPath(requireNotNull(target.parentFile))
            var remaining = (storage.getAllocatableBytes(volume) - 32L * 1024 * 1024).coerceAtLeast(0)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                remaining -= n
                check(remaining >= 0)
                output.write(buffer, 0, n)
            }
        }
    }
}
