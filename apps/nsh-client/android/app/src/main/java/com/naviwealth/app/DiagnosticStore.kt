package com.naviwealth.app

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.OutputStream
import java.io.RandomAccessFile

/** Single worker owns these files, independent of NSH startup and of the business SQLite DB. */
internal class DiagnosticStore(
    private val folder: File,
    private val maxFileBytes: Long = 2L * 1024L * 1024L,
    private val keptFiles: Int = 5,
    private val retentionMs: Long = 7L * 24L * 60L * 60L * 1000L,
) {
    private var nextMaintenanceMs = 0L
    private fun file(index: Int) = File(folder, if (index == 0) "events.jsonl" else "events.$index.jsonl")
    private val temp get() = File(folder, ".compact.tmp")

    init {
        require(maxFileBytes > 0 && keptFiles > 0 && retentionMs > 0)
    }

    private fun ensureFolder() {
        if (!folder.isDirectory && !folder.mkdirs()) throw IOException("diagnostic_storage_unavailable")
    }

    private fun delete(target: File) {
        if (target.exists() && !target.delete()) throw IOException("diagnostic_storage_unavailable")
    }

    private fun rotate() {
        delete(file(keptFiles - 1))
        for (index in keptFiles - 2 downTo 0) {
            val source = file(index)
            if (source.isFile && !source.renameTo(file(index + 1))) throw IOException("diagnostic_rotation_failed")
        }
    }

    private fun appendSeparatorIfNeeded(target: File): Long {
        val size = target.length()
        if (size == 0L) return 0L
        return RandomAccessFile(target, "r").use {
            it.seek(size - 1)
            if (it.read() == '\n'.code) 0L else 1L
        }
    }

    /** Returns the count that could not be written, including oversized records. */
    fun append(records: List<DiagnosticRecord>, now: Long): Int {
        if (records.isEmpty()) return 0
        ensureFolder()
        maintain(now)
        var output: OutputStream? = null
        var size = file(0).length()
        var separator = appendSeparatorIfNeeded(file(0))
        var dropped = 0
        try {
            for (record in records) {
                if (record.timestampMs < now - retentionMs) {
                    dropped++
                    continue
                }
                val bytes = (record.encode() + "\n").toByteArray(Charsets.UTF_8)
                if (bytes.size > maxFileBytes) {
                    dropped++
                    continue
                }
                if (size + separator + bytes.size > maxFileBytes) {
                    output?.close()
                    output = null
                    rotate()
                    size = 0
                    separator = 0
                }
                if (output == null) output = FileOutputStream(file(0), true).buffered()
                if (separator != 0L) {
                    output.write('\n'.code)
                    size += separator
                    separator = 0
                }
                output.write(bytes)
                size += bytes.size
            }
        } finally {
            output?.close()
        }
        return dropped
    }

    /** Visits valid, nonexpired records in disk order without retaining the complete log. */
    private fun visitFile(target: File, now: Long, visit: (DiagnosticRecord) -> Unit) {
        if (!target.isFile || target.length() > maxFileBytes) return
        target.forEachLine(Charsets.UTF_8) { line ->
            DiagnosticRecord.decode(line)?.takeIf { it.timestampMs >= now - retentionMs }?.let(visit)
        }
    }

    private fun maintain(now: Long) {
        // No periodic wakeups: compact at most hourly during actual use. Reads independently
        // filter by timestamp so an expired record cannot be returned between compactions.
        if (now in (nextMaintenanceMs - MAINTENANCE_INTERVAL_MS) until nextMaintenanceMs) return
        delete(temp)
        for (index in 0 until keptFiles) {
            val target = file(index)
            if (!target.isFile) continue
            if (target.length() > maxFileBytes) {
                delete(target)
                continue
            }
            val needsCompaction = target.useLines(Charsets.UTF_8) { lines ->
                lines.any { line -> DiagnosticRecord.decode(line)?.timestampMs?.let { it < now - retentionMs } ?: true }
            }
            if (!needsCompaction) continue
            temp.bufferedWriter(Charsets.UTF_8).use { writer ->
                visitFile(target, now) { record ->
                    writer.write(record.encode())
                    writer.newLine()
                }
            }
            if (temp.length() == 0L) {
                delete(target)
                delete(temp)
            } else if (!temp.renameTo(target)) {
                delete(temp)
                throw IOException("diagnostic_compaction_failed")
            }
        }
        nextMaintenanceMs = now + MAINTENANCE_INTERVAL_MS
    }

    fun query(now: Long, module: String?, traceId: String?, level: String?, limit: Int): List<DiagnosticRecord> {
        maintain(now)
        val records = ArrayList<DiagnosticRecord>(limit)
        for (index in 0 until keptFiles) {
            val tail = ArrayDeque<DiagnosticRecord>(limit)
            visitFile(file(index), now) { record ->
                if (DiagnosticVocabulary.matches(module, record.fields.module) &&
                    (traceId == null || record.fields.traceId == traceId) && (level == null || record.level == level)) {
                    if (tail.size == limit) tail.removeFirst()
                    tail.addLast(record)
                }
            }
            records.addAll(tail.reversed().take(limit - records.size))
            if (records.size == limit) break
        }
        return records
    }

    fun export(target: File, now: Long, summary: List<DiagnosticRecord> = emptyList()) {
        maintain(now)
        target.bufferedWriter(Charsets.UTF_8).use { writer ->
            for (index in keptFiles - 1 downTo 0) {
                // Re-encode through the whitelist, including on export. Never copy malformed or raw lines.
                visitFile(file(index), now) { record ->
                    writer.write(record.encode())
                    writer.newLine()
                }
            }
            for (record in summary) {
                writer.write(record.encode())
                writer.newLine()
            }
        }
    }

    fun clear() {
        for (index in 0 until keptFiles) delete(file(index))
        delete(temp)
        nextMaintenanceMs = 0L
    }

    private companion object {
        const val MAINTENANCE_INTERVAL_MS = 60L * 60L * 1000L
    }
}
