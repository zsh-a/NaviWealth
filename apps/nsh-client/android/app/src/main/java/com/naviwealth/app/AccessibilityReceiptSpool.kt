package com.naviwealth.app

import java.io.File
import java.security.MessageDigest

/**
 * Bounded, app-private durable spool for automatically captured payment receipts.
 *
 * Files are written atomically inside `<filesDir>/naviwealth-auto-receipts/`
 * using an idempotent SHA-256 filename derived from `(source, reference)` so
 * repeated captures of the same payment screen never create duplicate files.
 * A versioned trace header precedes the original canonical text, and both
 * become visible together on rename. Rust accepts older headerless receipts.
 */
internal class AccessibilityReceiptSpool(private val folder: File) {
    companion object {
        /** Must match `AUTO_FOLDER` in `src/platform/accessibility.rs`. */
        const val DIR = "naviwealth-auto-receipts"
        const val MAX_FILES = 200
        const val MAX_BYTES = 4096
        const val TRACE_PREFIX = "NAVI-TRACE/1 "
        private val TRACE_ID = Regex("^[0-9a-f]{32}$")
        // Accessibility, notification and SMS capture can write concurrently in the same process.
        private val lock = Any()
    }

    enum class Failure(val code: String) {
        DUPLICATE("already_spooled"),
        INVALID_RECEIPT("invalid_receipt"),
        STORAGE_FAILED("storage_failed"),
    }

    sealed class WriteResult {
        data class Written(val file: File, val evicted: Int) : WriteResult()
        data class Skipped(val failure: Failure, val evicted: Int = 0) : WriteResult()
    }

    /** Writes both evidence and its diagnostic identity atomically. */
    fun write(source: String, reference: String, canonicalText: String, traceId: String): WriteResult = synchronized(lock) {
        val bytes = canonicalText.toByteArray(Charsets.UTF_8)
        if (bytes.isEmpty() || bytes.size > MAX_BYTES || !TRACE_ID.matches(traceId)) {
            return WriteResult.Skipped(Failure.INVALID_RECEIPT)
        }
        if ((!folder.exists() && !folder.mkdirs()) || !folder.isDirectory) {
            return WriteResult.Skipped(Failure.STORAGE_FAILED)
        }
        val name = "${hashKey("$source|$reference")}.txt"
        val target = File(folder, name)
        if (target.isFile) return WriteResult.Skipped(Failure.DUPLICATE)

        val evicted = evictIfFull()
        val temp = File(folder, ".tmp-$name")
        return try {
            temp.outputStream().use {
                it.write("$TRACE_PREFIX$traceId\n".toByteArray(Charsets.UTF_8))
                it.write(bytes)
            }
            if (temp.renameTo(target)) {
                WriteResult.Written(target, evicted)
            } else {
                temp.delete()
                WriteResult.Skipped(Failure.STORAGE_FAILED, evicted)
            }
        } catch (_: Exception) {
            temp.delete()
            WriteResult.Skipped(Failure.STORAGE_FAILED, evicted)
        }
    }

    /** Lists spooled receipt files oldest-first for handoff to NSH/Rust. */
    fun pendingFiles(): List<File> = synchronized(lock) {
        folder.listFiles()
            ?.filter { it.isFile && !it.name.startsWith(".") && it.name.endsWith(".txt") }
            ?.sortedBy { it.lastModified() }
            .orEmpty()
    }

    private fun evictIfFull(): Int {
        val existing = folder.listFiles()
            ?.filter { it.isFile && !it.name.startsWith(".") && it.name.endsWith(".txt") }
            ?.sortedBy { it.lastModified() }
            .orEmpty()
        val excess = existing.size - MAX_FILES + 1
        return existing.take(excess.coerceAtLeast(0)).count { it.delete() }
    }

    private fun hashKey(value: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(value.toByteArray(Charsets.UTF_8))
        return digest.take(16).joinToString("") { "%02x".format(it) }
    }
}
