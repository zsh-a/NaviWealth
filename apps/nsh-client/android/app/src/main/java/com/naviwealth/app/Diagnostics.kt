package com.naviwealth.app

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import android.os.SystemClock
import java.io.File
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.Semaphore
import java.util.concurrent.atomic.AtomicLong

/** The app-private sink is independent of both an Activity and the NSH engine. */
internal object Diagnostics {
    @Volatile private var recorder: DiagnosticRecorder? = null

    fun newTrace(): String = DiagnosticVocabulary.newTrace()

    fun forContext(context: Context): DiagnosticRecorder = recorder ?: synchronized(this) {
        recorder ?: DiagnosticRecorder(context.applicationContext).also { recorder = it }
    }

    fun detailed(context: Context, module: String): Boolean = runCatching {
        forContext(context).detailed(module)
    }.getOrDefault(false)

    fun record(context: Context, module: String, event: String, outcome: String, reason: String? = null,
        traceId: String? = null, durationMs: Long? = null, count: Int? = null, source: String? = null,
        details: Map<String, Any> = emptyMap(), engineId: String? = null) {
        // Diagnostics must never prevent a business operation or a system callback.
        try {
            forContext(context).record(DiagnosticFields(module, event, outcome, reason, traceId, durationMs, count, source, details), "kotlin", engineId)
        } catch (_: Exception) {
            // No fallback to logcat: even an unexpected exception may contain private data.
        }
    }
}

internal class DiagnosticRecorder(context: Context) {
    private val store = DiagnosticStore(File(context.filesDir, "naviwealth-diagnostics"))
    private val exports = File(context.cacheDir, "naviwealth-diagnostics-exports")
    private val preferences = context.getSharedPreferences("naviwealth-diagnostics", Context.MODE_PRIVATE)
    private val appVersion = appVersion(context)
    private val osApi = Build.VERSION.SDK_INT
    private val session = Diagnostics.newTrace()
    private val worker = Executors.newSingleThreadExecutor { task -> Thread(task, "NaviDiagnostics") }
    private val lock = Any()
    private val pending = ArrayList<DiagnosticRecord>(MAX_PENDING)
    private val commands = Semaphore(MAX_COMMANDS)
    private val dropped = AtomicLong()
    private val suppressed = AtomicLong()
    private val lastRoutineScan = LinkedHashMap<String, Long>()
    private var drainScheduled = false
    private var detailModule = preferences.getString("module", null)?.takeIf { it in DiagnosticVocabulary.moduleFilters }
    private var detailDeadline = SystemClock.elapsedRealtime() +
        (preferences.getLong("until", 0L) - System.currentTimeMillis()).coerceIn(0L, DETAIL_DURATION_MS)

    init {
        // Query only this app's last process exit, without a description or stack trace.
        // It survives a crash even when a buffered diagnostic could not be flushed.
        worker.execute { recordPreviousExit(context) }
        record(DiagnosticFields("app", "app.process_initialized", "success", details = mapOf(
            "build_number" to BuildConfig.VERSION_CODE.toLong(), "nsh_version" to BuildConfig.NSH_VERSION,
        )), "kotlin")
    }

    private fun recordPreviousExit(context: Context) {
        if (Build.VERSION.SDK_INT < 30) return
        try {
            val manager = context.getSystemService(ActivityManager::class.java) ?: return
            val exit = manager.getHistoricalProcessExitReasons(context.packageName, 0, 1).firstOrNull() ?: return
            if (exit.timestamp <= preferences.getLong("last_exit", 0L)) return
            val (reason, outcome) = when (exit.reason) {
                ApplicationExitInfo.REASON_CRASH -> "app.exit_crash" to "failed"
                ApplicationExitInfo.REASON_CRASH_NATIVE -> "app.exit_native_crash" to "failed"
                ApplicationExitInfo.REASON_ANR -> "app.exit_anr" to "failed"
                ApplicationExitInfo.REASON_LOW_MEMORY -> "app.exit_low_memory" to "failed"
                ApplicationExitInfo.REASON_EXCESSIVE_RESOURCE_USAGE -> "app.exit_resource_limit" to "failed"
                ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> "app.exit_initialization_failed" to "failed"
                ApplicationExitInfo.REASON_USER_REQUESTED, ApplicationExitInfo.REASON_USER_STOPPED -> "app.exit_user" to "skipped"
                ApplicationExitInfo.REASON_EXIT_SELF -> "app.exit_self" to "success"
                else -> "app.exit_other" to "skipped"
            }
            val fields = DiagnosticFields("app", "app.previous_exit", outcome, reason)
            val record = DiagnosticRecord(exit.timestamp, session, "kotlin", fields, appVersion = appVersion, osApi = osApi)
            store.append(listOf(record), System.currentTimeMillis())
            preferences.edit().putLong("last_exit", exit.timestamp).apply()
        } catch (_: Exception) {
            // Not all Android builds retain historical exits. Diagnostic startup is best effort.
        }
    }

    fun record(fields: DiagnosticFields, runtime: String, engineId: String? = null): Boolean {
        if (!fields.valid() || runtime !in setOf("kotlin", "rust")) return false
        if (engineId != null && !DiagnosticVocabulary.validTrace(engineId)) return false
        val timestamp = System.currentTimeMillis()
        val elapsed = SystemClock.elapsedRealtime()
        synchronized(lock) {
            val detailed = detailDeadline > elapsed && DiagnosticVocabulary.matches(detailModule, fields.module)
            if (!detailed && fields.detailedOnly()) return true
            if (!detailed) {
                val key = fields.hotScanKey()
                if (key != null) {
                    val previous = lastRoutineScan[key]
                    if (previous != null && elapsed - previous in 0 until ROUTINE_SCAN_INTERVAL_MS) {
                        suppressed.incrementAndGet()
                        return true
                    }
                    if (lastRoutineScan.size >= MAX_ROUTINE_KEYS && key !in lastRoutineScan) {
                        lastRoutineScan.remove(lastRoutineScan.keys.first())
                    }
                    lastRoutineScan[key] = elapsed
                }
            }
            val recorded = if (!detailed && fields.module.startsWith("payment.") && fields.event != "permission.checked" && fields.details.isNotEmpty()) {
                fields.copy(details = emptyMap())
            } else fields
            val record = DiagnosticRecord(timestamp, session, runtime, recorded, appVersion = appVersion, osApi = osApi, engineId = engineId)
            if (pending.size == MAX_PENDING) {
                val threshold = priority(record.level)
                val evict = pending.indexOfFirst { priority(it.level) < threshold }
                dropped.incrementAndGet()
                if (evict < 0) return true
                pending.removeAt(evict)
            }
            pending.add(record)
            scheduleDrain()
        }
        return true
    }

    fun detailed(module: String): Boolean = synchronized(lock) {
        detailDeadline > SystemClock.elapsedRealtime() && DiagnosticVocabulary.matches(detailModule, module)
    }

    /** At most one outstanding drain, plus a bounded number of interactive commands. */
    private fun scheduleDrain() {
        if (drainScheduled || pending.isEmpty()) return
        drainScheduled = true
        worker.execute {
            try {
                flushPending()
            } finally {
                synchronized(lock) {
                    drainScheduled = false
                    scheduleDrain()
                }
            }
        }
    }

    private fun flushPending() {
        val batch = synchronized(lock) { pending.toList().also { pending.clear() } }
        if (batch.isEmpty()) return
        try {
            dropped.addAndGet(store.append(batch, System.currentTimeMillis()).toLong())
        } catch (_: Exception) {
            dropped.addAndGet(batch.size.toLong())
        }
    }

    fun status(): Map<String, Any?> = synchronized(lock) {
        val remaining = (detailDeadline - SystemClock.elapsedRealtime()).coerceAtLeast(0L)
        mapOf(
            "available" to true,
            "detailed_until_ms" to if (remaining > 0L) System.currentTimeMillis() + remaining else 0L,
            "detailed_module" to detailModule.takeIf { remaining > 0L },
            "dropped" to dropped.get(),
            "suppressed" to suppressed.get(),
            "app_version" to appVersion,
            "os_api" to osApi,
        )
    }

    fun setDetailed(enabled: Boolean, module: String?): Map<String, Any?> {
        synchronized(lock) {
            detailModule = module.takeIf { enabled }
            detailDeadline = if (enabled) SystemClock.elapsedRealtime() + DETAIL_DURATION_MS else 0L
            // Persist the owner choice so process recreation does not lose the recording
            // window. In-process expiry uses the monotonic clock, not a periodic timer.
            preferences.edit().putLong("until", if (enabled) System.currentTimeMillis() + DETAIL_DURATION_MS else 0L)
                .putString("module", detailModule).apply()
        }
        record(DiagnosticFields("app", "diagnostics.changed", "success", if (enabled) "enabled" else "disabled",
            details = detailSnapshot()), "kotlin")
        return status()
    }

    private fun detailSnapshot(): Map<String, Any> = synchronized(lock) {
        val remaining = (detailDeadline - SystemClock.elapsedRealtime()).coerceAtLeast(0L)
        buildMap {
            put("detailed_until_ms", if (remaining > 0L) System.currentTimeMillis() + remaining else 0L)
            if (remaining > 0L) put("detailed_module", detailModule ?: "all")
        }
    }

    /** Serializes query/export/clear with writes; no disk work on main/UI threads. */
    fun command(block: () -> Unit): Boolean {
        if (!commands.tryAcquire()) return false
        worker.execute {
            try {
                flushPending()
                block()
            } finally {
                commands.release()
            }
        }
        return true
    }

    fun query(module: String?, traceId: String?, level: String?, limit: Int): Map<String, Any?> = mapOf(
        "events" to store.query(System.currentTimeMillis(), module, traceId, level, limit).map(DiagnosticRecord::asMap),
        "dropped" to dropped.get(),
        "suppressed" to suppressed.get(),
    )

    fun clear(): Boolean {
        synchronized(lock) {
            pending.clear()
            lastRoutineScan.clear()
            dropped.set(0L)
            suppressed.set(0L)
        }
        PaymentNotificationService.resetCallbackCounts()
        store.clear()
        exportFiles().forEach { if (!it.delete()) throw IOException("diagnostic_clear_failed") }
        return true
    }

    fun export(context: Context): File {
        if (!exports.isDirectory && !exports.mkdirs()) throw IOException("diagnostic_export_failed")
        val now = System.currentTimeMillis()
        val old = exportFiles().sortedByDescending { it.lastModified() }
        old.forEachIndexed { index, file ->
            if ((index >= MAX_EXPORTS - 1 || now - file.lastModified() >= EXPORT_RETENTION_MS) && !file.delete()) {
                throw IOException("diagnostic_export_failed")
            }
        }
        val target = File(exports, "diagnostics-$now-${Diagnostics.newTrace().take(8)}.jsonl")
        try {
            val details = exportDetails(context)
            val summary = DiagnosticRecord(now, session, "kotlin", DiagnosticFields("app", "export.summary", "success",
                details = details), appVersion = appVersion, osApi = osApi)
            store.export(target, now, listOf(summary))
        } catch (error: Exception) {
            target.delete()
            throw error
        }
        return target
    }

    @Suppress("DEPRECATION")
    private fun exportDetails(context: Context): Map<String, Any> = buildMap {
        putAll(detailSnapshot())
        putAll(PaymentNotificationService.callbackCounts())
        put("dropped", dropped.get().coerceAtMost(1_000_000_000L))
        put("suppressed", suppressed.get().coerceAtMost(1_000_000_000L))
        put("build_number", BuildConfig.VERSION_CODE.toLong())
        put("nsh_version", BuildConfig.NSH_VERSION)
        val model = android.os.Build.MODEL // model only, never a serial or device ID
        if (model != null && DiagnosticDetails.validModel(model)) put("device_model", model)
        for ((pkg, key) in listOf(PaymentScreenExtractor.PACKAGE_WECHAT to "wechat_version", PaymentScreenExtractor.PACKAGE_ALIPAY to "alipay_version")) {
            runCatching { context.packageManager.getPackageInfo(pkg, 0).versionName }.getOrNull()
                ?.takeIf(DiagnosticRecord::validVersion)?.let { put(key, it) }
        }
    }

    private fun exportFiles() = exports.listFiles()?.filter { it.isFile && it.name.matches(EXPORT_NAME) }.orEmpty()

    private companion object {
        const val MAX_PENDING = 512
        const val MAX_COMMANDS = 16
        const val DETAIL_DURATION_MS = 15L * 60L * 1000L
        const val ROUTINE_SCAN_INTERVAL_MS = 5000L
        const val MAX_ROUTINE_KEYS = 256
        const val MAX_EXPORTS = 3
        const val EXPORT_RETENTION_MS = 24L * 60L * 60L * 1000L
        val EXPORT_NAME = Regex("^diagnostics-[0-9]+-[a-f0-9]{8}\\.jsonl$")
        fun priority(level: String) = when (level) {
            "DEBUG" -> 0
            "INFO" -> 1
            "WARN" -> 2
            else -> 3
        }
        @Suppress("DEPRECATION")
        fun appVersion(context: Context): String? = runCatching {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName
                ?.takeIf(DiagnosticRecord::validVersion)
        }.getOrNull()
    }
}
