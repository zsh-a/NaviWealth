package com.naviwealth.app

import android.Manifest
import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.AccessibilityServiceInfo
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import java.io.File
import java.util.concurrent.Executors

/**
 * Local-only Android AccessibilityService that observes only allowlisted
 * payment apps (WeChat and Alipay) when the owner has explicitly enabled both
 * the system service and NaviWealth's in-app toggle.
 *
 * Extracted receipts are written atomically to the app-private spool
 * (`filesDir/naviwealth-auto-receipts-v1/`) and handed off to `MainActivity` when
 * running, or drained on next launch. Raw screen text is never persisted or
 * uploaded.
 */
class PaymentAccessibilityService : AccessibilityService() {
    companion object {
        const val EXTRA_OPEN_RECEIPTS = "com.naviwealth.app.OPEN_RECEIPTS"
        private const val CHANNEL_ID = "naviwealth_auto_receipts_v2"
        internal const val RECEIPT_NOTIFICATION_ID = 4108
        private const val CHANNEL_NAME = "自动记账采集"
        private const val DIAGNOSTICS_MODULE = "payment.accessibility"
        // Only a package hint crosses services, never notification contents.
        internal var onWalletNotice: ((String) -> Unit)? = null
            private set
        private const val EVENT_TYPES = AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED or
            AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED
        private const val WINDOW_FLAGS = AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS or
            AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS

        @Volatile
        internal var isConnected: Boolean = false
            private set

        @Volatile
        internal var onReceiptSpooled: (() -> Unit)? = null

        @Volatile
        internal var onConnectionChanged: (() -> Unit)? = null
    }

    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private val recentScreen = RecentPaymentScreen()
    private var captureEnabled = false
    @Volatile private var captureGeneration = 0L
    private val scanSchedule = PaymentScanSchedule(Diagnostics::newTrace)
    private var pendingScan: Runnable? = null
    private var parsing = false
    private val prefsListener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key == AccessibilityPrefs.KEY_ENABLED || key == null) applyCaptureConfig()
    }
    private lateinit var spool: AccessibilityReceiptSpool
    private lateinit var islandOverlay: CaptureIslandOverlay

    override fun onServiceConnected() {
        super.onServiceConnected()
        spool = AccessibilityReceiptSpool(File(filesDir, AccessibilityReceiptSpool.DIR))
        islandOverlay = CaptureIslandOverlay(this)
        isConnected = true
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "service.connected", "success")
        AccessibilityPrefs.preferences(this).registerOnSharedPreferenceChangeListener(prefsListener)
        applyCaptureConfig(initial = true)
        onWalletNotice = { pkg ->
            if (captureEnabled && AccessibilityPrefs.isEnabled(this)) {
                scanSchedule.afterNotice(pkg, SystemClock.uptimeMillis())?.let {
                    trace(it, "scan.scheduled", "pending", details = mapOf("event_type" to "notice"))
                    dispatchPending()
                }
            }
        }
        ensureNotificationChannel()
        main.post { onConnectionChanged?.invoke() }
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        if (event == null) return
        val pkg = event.packageName?.toString() ?: return
        if (!PaymentScreenExtractor.isAllowlistedPackage(pkg)) return
        if (!captureEnabled) return

        val type = event.eventType
        if (type != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED &&
            type != AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED
        ) {
            return
        }

        val offered = scanSchedule.offer(pkg, type == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED, SystemClock.uptimeMillis())
        offered?.let {
            it.superseded?.let { old -> trace(old, "scan.finished", "cancelled", "superseded") }
            val details = if (Diagnostics.detailed(this, DIAGNOSTICS_MODULE)) mapOf(
                "event_type" to if (type == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) "window_state" else "window_content",
            ) else emptyMap()
            trace(it.request, "event.received", "received", details = details)
            trace(it.request, "scan.scheduled", "pending")
        }
        dispatchPending()
    }

    override fun onInterrupt() {
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "service.interrupted", "cancelled")
        captureGeneration++
        clearPending("interrupted")
    }

    private fun clearPending(reason: String) {
        pendingScan?.let { main.removeCallbacks(it) }
        pendingScan = null
        scanSchedule.clear()?.let { trace(it, "scan.finished", "cancelled", reason) }
    }

    private fun applyCaptureConfig(initial: Boolean = false) {
        if (!isConnected) return
        val enabled = AccessibilityPrefs.isEnabled(this)
        if (initial || captureEnabled != enabled) {
            Diagnostics.record(this, DIAGNOSTICS_MODULE, "config.changed", "success",
                if (enabled) "enabled" else "disabled")
        }
        if (captureEnabled != enabled) {
            captureGeneration++
            captureEnabled = enabled
            if (!enabled) {
                clearPending("disabled")
                islandOverlay.dismissNow()
            }
        }
        // Changing the event mask keeps the service connected for the owner's
        // next toggle, without delivering window events while capture is off.
        val info = serviceInfo ?: return
        val eventTypes = if (enabled) EVENT_TYPES else 0
        val flags = if (enabled) info.flags or WINDOW_FLAGS else info.flags and WINDOW_FLAGS.inv()
        if (info.eventTypes != eventTypes || info.flags != flags) {
            info.eventTypes = eventTypes
            info.flags = flags
            serviceInfo = info
        }
    }

    override fun onDestroy() {
        onWalletNotice = null
        isConnected = false
        captureEnabled = false
        captureGeneration++
        clearPending("service_disconnected")
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "service.disconnected", "success", "service_disconnected")
        AccessibilityPrefs.preferences(this).unregisterOnSharedPreferenceChangeListener(prefsListener)
        if (::islandOverlay.isInitialized) islandOverlay.dismissNow()
        worker.shutdown()
        main.post { onConnectionChanged?.invoke() }
        super.onDestroy()
    }

    private fun dispatchPending() {
        if (parsing || pendingScan != null || !captureEnabled) return
        val dueAt = scanSchedule.dueAt ?: return
        val now = SystemClock.uptimeMillis()
        if (dueAt > now) {
            val task = Runnable {
                pendingScan = null
                dispatchPending()
            }
            pendingScan = task
            main.postAtTime(task, dueAt)
            return
        }
        scanSchedule.take(now)?.let(::inspectActiveWindow)
    }

    private fun finishScan(request: PaymentScanSchedule.Request, reason: String) {
        if (reason in setOf("no_window", "too_few_nodes", "no_amount") ||
            (request.packageName == PaymentScreenExtractor.PACKAGE_WECHAT && reason == "no_success_marker")
        ) {
            if (scanSchedule.retry(request, SystemClock.uptimeMillis())) {
                trace(request, "scan.retry", "pending", reason)
            }
        }
        dispatchPending()
    }

    private fun inspectActiveWindow(request: PaymentScanSchedule.Request) {
        val expectedPackage = request.packageName
        val start = SystemClock.elapsedRealtime()
        val detailed = Diagnostics.detailed(this, DIAGNOSTICS_MODULE)
        trace(request, "scan.started", "started", details = if (detailed) mapOf(
            "queue_delay_ms" to SystemClock.uptimeMillis() - request.queuedAt,
        ) else emptyMap())
        if (!AccessibilityPrefs.isEnabled(this)) {
            completeScan(request, start, 0, "disabled")
            return
        }
        val root = resolvePackageRoot(expectedPackage, request, detailed)
        if (root == null) {
            completeScan(request, start, 0, "no_window")
            finishScan(request, "no_window")
            return
        }

        val window = RecentPaymentScreen.Window(expectedPackage, root.windowId, request.generation, captureGeneration)
        val collectStart = if (detailed) SystemClock.elapsedRealtime() else 0L
        val snapshot = PaymentWindowScan.collect(
            root,
            text = { it.text },
            description = { it.contentDescription },
            childCount = { it.childCount },
            childAt = { node, index ->
                try {
                    node.getChild(index)
                } catch (_: Exception) {
                    null
                }
            },
            release = ::releaseNode,
            isSensitive = { it.isPassword || it.isEditable },
        )
        val texts = snapshot.texts
        val treeDetails = if (detailed) buildMap {
            put("nodes_visited", snapshot.visited)
            put("text_entries", texts.size)
            put("collect_duration_ms", SystemClock.elapsedRealtime() - collectStart)
            snapshot.limitReason?.let { put("limit_reason", it) }
        } else emptyMap()
        val treeCount = snapshot.visited.takeUnless { detailed }
        if (snapshot.sensitive) {
            trace(request, "tree.collected", "skipped", "sensitive_screen", count = treeCount, details = treeDetails)
            completeScan(request, start, texts.size, "sensitive_screen")
            dispatchPending()
            return
        }
        if (!snapshot.complete) {
            trace(request, "tree.collected", "skipped", "tree_limit", count = treeCount, details = treeDetails)
            completeScan(request, start, texts.size, "tree_limit")
            dispatchPending()
            return
        }
        trace(request, "tree.collected", "success", count = treeCount, details = treeDetails)
        if (texts.isEmpty() || texts.size < 3 && expectedPackage != PaymentScreenExtractor.PACKAGE_WECHAT) {
            completeScan(request, start, texts.size, "too_few_nodes")
            finishScan(request, "too_few_nodes")
            return
        }
        parsing = true
        worker.execute {
            var reason: String? = null
            var cacheHit: Boolean? = null
            try {
                if (canCapture(window)) {
                    val inspection = recentScreen.inspect(window, texts, SystemClock.elapsedRealtime()) {
                        extractAndSpool(window, request, texts, detailed)
                    }
                    reason = inspection.reason
                    if (detailed) cacheHit = inspection.cacheHit
                }
            } catch (failure: RuntimeException) {
                reason = "parse_failed"
                throw failure
            } finally {
                val result = reason
                if (result != null && canCapture(window)) {
                    completeScan(request, start, texts.size, result, cacheHit)
                } else {
                    val cancellation = if (!isConnected) "service_disconnected"
                    else if (!AccessibilityPrefs.isEnabled(this)) "disabled" else "interrupted"
                    trace(request, "scan.finished", "cancelled", cancellation,
                        durationMs = SystemClock.elapsedRealtime() - start, count = texts.size,
                        details = cacheHit?.let { mapOf("cache_hit" to it) }.orEmpty())
                }
                main.post {
                    parsing = false
                    if (result != null && canCapture(window)) finishScan(request, result)
                    else dispatchPending()
                }
            }
        }
    }

    private fun canCapture(window: RecentPaymentScreen.Window): Boolean =
        captureGeneration == window.captureGeneration && AccessibilityPrefs.isEnabled(this)

    private fun extractAndSpool(window: RecentPaymentScreen.Window, request: PaymentScanSchedule.Request, texts: List<String>,
        detailed: Boolean): String? {
        val start = SystemClock.elapsedRealtime()
        val decision = if (detailed) PaymentScreenExtractor.Decision() else null
        return when (val outcome = PaymentScreenExtractor.extractOutcome(window.packageName, texts, decision = decision)) {
            is PaymentScreenExtractor.Outcome.Skipped -> {
                trace(request, "parse.finished", "skipped", outcome.reason,
                    durationMs = SystemClock.elapsedRealtime() - start, details = decision?.details().orEmpty())
                outcome.reason
            }
            is PaymentScreenExtractor.Outcome.Captured -> {
                if (!canCapture(window)) return null
                val extracted = outcome.receipt
                trace(request, "parse.finished", "success", durationMs = SystemClock.elapsedRealtime() - start,
                    details = decision?.details().orEmpty())
                val written = PaymentDiagnostics.persist(this, spool, extracted.source, extracted.reference,
                    extracted.canonicalText, request.traceId)
                if (written is AccessibilityReceiptSpool.WriteResult.Skipped) return written.failure.code
                if (canCapture(window) && AccessibilityPrefs.isNotifyEnabled(this)) {
                    islandOverlay.show(extracted) { error ->
                        trace(request, "reminder.overlay", if (error == null) "success" else "failed", error)
                    }
                    val failure = postCaptureNotification()
                    trace(request, "reminder.posted", if (failure == null) "success" else "skipped", failure)
                } else {
                    trace(request, "reminder.posted", "skipped", "disabled")
                    trace(request, "reminder.overlay", "skipped", "disabled")
                }
                main.post { onReceiptSpooled?.invoke() }
                "captured"
            }
        }
    }

    private fun resolvePackageRoot(
        expectedPackage: String,
        request: PaymentScanSchedule.Request,
        detailed: Boolean,
    ): AccessibilityNodeInfo? {
        val active = try {
            rootInActiveWindow
        } catch (_: Exception) {
            null
        }
        var refreshed: Boolean? = null
        fun resolved(root: AccessibilityNodeInfo): AccessibilityNodeInfo {
            val details = refreshed?.takeIf { detailed }?.let { mapOf("root_refreshed" to it) }.orEmpty()
            trace(request, "window.resolved", "success", details = details)
            return root
        }
        if (active != null && active.packageName?.toString() == expectedPackage) {
            // During QR → result transitions a cached root can still be a leaf.
            // Ask Android once for a fresh snapshot, then reacquire the active
            // application window if that node vanished or is still empty.
            if (expectedPackage != PaymentScreenExtractor.PACKAGE_WECHAT ||
                active.childCount > 0 || active.isPassword || active.isEditable
            ) return resolved(active)
            refreshed = try {
                active.refresh()
            } catch (_: IllegalStateException) {
                false
            }
            if (refreshed && active.packageName?.toString() == expectedPackage &&
                (active.childCount > 0 || active.isPassword || active.isEditable ||
                    !active.text.isNullOrBlank() || !active.contentDescription.isNullOrBlank())
            ) return resolved(active)
        }
        active?.let(::releaseNode)
        val allWindows = try {
            windows
        } catch (_: Exception) {
            emptyList()
        }
        try {
            for (window in allWindows) {
                if (window.type != AccessibilityWindowInfo.TYPE_APPLICATION || !window.isActive) continue
                val root = try {
                    window.root
                } catch (_: Exception) {
                    null
                } ?: continue
                if (root.packageName?.toString() == expectedPackage) {
                    return resolved(root)
                }
                releaseNode(root)
            }
            return null
        } finally {
            allWindows.forEach(::releaseWindow)
        }
    }

    private fun completeScan(request: PaymentScanSchedule.Request, startedAt: Long, nodeCount: Int, reason: String,
        cacheHit: Boolean? = null) {
        val outcome = when (reason) {
            "captured" -> "success"
            "duplicate", "already_spooled" -> "duplicate"
            "storage_failed", "parse_failed" -> "failed"
            else -> "skipped"
        }
        trace(request, "scan.finished", outcome, reason,
            durationMs = SystemClock.elapsedRealtime() - startedAt, count = nodeCount,
            details = cacheHit?.let { mapOf("cache_hit" to it) }.orEmpty())
    }

    private fun trace(request: PaymentScanSchedule.Request, event: String, outcome: String,
        reason: String? = null, durationMs: Long? = null, count: Int? = null, details: Map<String, Any> = emptyMap()) {
        Diagnostics.record(this, DIAGNOSTICS_MODULE, event, outcome, reason,
            traceId = request.traceId, durationMs = durationMs, count = count,
            source = PaymentDiagnostics.source(request.packageName), details = details)
    }

    // Android 12 and below still pool accessibility objects.
    @Suppress("DEPRECATION")
    private fun releaseNode(node: AccessibilityNodeInfo) {
        if (Build.VERSION.SDK_INT < 33) node.recycle()
    }

    @Suppress("DEPRECATION")
    private fun releaseWindow(window: AccessibilityWindowInfo) {
        if (Build.VERSION.SDK_INT < 33) window.recycle()
    }

    private fun ensureNotificationChannel() {
        val manager = getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            CHANNEL_ID,
            CHANNEL_NAME,
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "微信支付与支付宝自动采集到新交易时的本地提醒"
            setShowBadge(true)
        }
        manager.createNotificationChannel(channel)
    }

    private fun postCaptureNotification(): String? {
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return "permission_denied"
        }
        val manager = getSystemService(NotificationManager::class.java) ?: return "manager_unavailable"
        if (!manager.areNotificationsEnabled() ||
            manager.getNotificationChannel(CHANNEL_ID)?.importance == NotificationManager.IMPORTANCE_NONE) return "channel_blocked"
        val launchIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
            putExtra(EXTRA_OPEN_RECEIPTS, true)
        }
        val pendingIntent = PendingIntent.getActivity(
            this,
            RECEIPT_NOTIFICATION_ID,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val iconRes = applicationInfo.icon.takeIf { it != 0 } ?: android.R.drawable.stat_notify_sync
        val notification = Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(iconRes)
            .setContentTitle("已采集支付凭证")
            .setContentText("打开 NaviWealth 查看处理结果")
            .setOnlyAlertOnce(true)
            .setAutoCancel(true)
            .setContentIntent(pendingIntent)
            .build()
        return try {
            manager.notify(RECEIPT_NOTIFICATION_ID, notification)
            null
        } catch (_: SecurityException) {
            "permission_denied"
        } catch (_: RuntimeException) {
            "not_sent"
        }
    }
}
