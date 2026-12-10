package com.naviwealth.app

import java.io.File
import java.security.MessageDigest

/**
 * Bounded, app-private durable spool for automatically captured payment receipts.
 *
 * Files are written atomically inside `<filesDir>/naviwealth-auto-receipts/`
 * using an idempotent SHA-256 filename derived from `(source, reference)` so
 * repeated captures of the same payment screen never create duplicate files.
 * Rust validates the folder, reads and removes each file after staging it in
 * SQLite's `finance_receipt_queue`.
 */
internal class AccessibilityReceiptSpool(private val folder: File) {
    companion object {
        /** Must match `AUTO_FOLDER` in `src/data/accessibility.rs`. */
        const val DIR = "naviwealth-auto-receipts"
        const val MAX_FILES = 200
        const val MAX_BYTES = 4096
        // Accessibility, notification and SMS capture can write concurrently in the same process.
        private val lock = Any()
    }

    /**
     * Persists one canonical receipt text. Returns the saved file when newly
     * written, or `null` if an identical receipt is already spooled or invalid.
     */
    fun write(source: String, reference: String, canonicalText: String): File? = synchronized(lock) {
        val bytes = canonicalText.toByteArray(Charsets.UTF_8)
        if (bytes.isEmpty() || bytes.size > MAX_BYTES) return null
        if (!folder.exists() && !folder.mkdirs()) return null
        val name = "${hashKey("$source|$reference")}.txt"
        val target = File(folder, name)
        if (target.isFile) return null

        evictIfFull()
        val temp = File(folder, ".tmp-$name")
        return try {
            temp.writeBytes(bytes)
            if (temp.renameTo(target)) {
                target
            } else {
                temp.delete()
                null
            }
        } catch (_: Exception) {
            temp.delete()
            null
        }
    }

    /** Lists spooled receipt files oldest-first for handoff to NSH/Rust. */
    fun pendingFiles(): List<File> = synchronized(lock) {
        folder.listFiles()
            ?.filter { it.isFile && !it.name.startsWith(".") && it.name.endsWith(".txt") }
            ?.sortedBy { it.lastModified() }
            .orEmpty()
    }

    private fun evictIfFull() {
        val existing = folder.listFiles()
            ?.filter { it.isFile && !it.name.startsWith(".") && it.name.endsWith(".txt") }
            ?.sortedBy { it.lastModified() }
            .orEmpty()
        val excess = existing.size - MAX_FILES + 1
        if (excess > 0) {
            existing.take(excess).forEach { it.delete() }
        }
    }

    private fun hashKey(value: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(value.toByteArray(Charsets.UTF_8))
        return digest.take(16).joinToString("") { "%02x".format(it) }
    }
}
