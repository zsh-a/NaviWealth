package com.naviwealth.app

import android.app.Notification
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import android.os.Build
import android.os.SystemClock
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import java.io.File
import java.time.Instant

internal object PaymentNotificationIntake {
    private fun prefs(context: Context) = context.getSharedPreferences("naviwealth_payment_notifications", Context.MODE_PRIVATE)
    fun available(): Boolean = Build.VERSION.SDK_INT >= 27
    fun granted(context: Context): Boolean = Build.VERSION.SDK_INT >= 27 &&
        context.getSystemService(NotificationManager::class.java)?.isNotificationListenerAccessGranted(
            ComponentName(context, PaymentNotificationService::class.java),
        ) == true

    fun enabled(context: Context): Boolean = prefs(context).getBoolean("enabled", false)
    fun enabledAt(context: Context): Long = prefs(context).getLong("enabled_at", Long.MAX_VALUE)
    fun active(context: Context): Boolean = enabled(context) && granted(context)

    fun setEnabled(context: Context, enabled: Boolean) {
        if (enabled == enabled(context)) return
        prefs(context).edit().putBoolean("enabled", enabled)
            .putLong("enabled_at", if (enabled) System.currentTimeMillis() else Long.MAX_VALUE).apply()
        Diagnostics.record(context, "payment.notification", "config.changed", "success",
            if (enabled) "enabled" else "disabled")
    }
}

/** Process-local counters; no notification identity, source or content is retained here. */
internal class NotificationCallbackCounts {
    private var callbacks = 0
    private var allowlisted = 0
    private var disabled = 0

    @Synchronized fun record(allowlistedSource: Boolean, enabled: Boolean) {
        callbacks = increment(callbacks)
        if (allowlistedSource) {
            allowlisted = increment(allowlisted)
            if (!enabled) disabled = increment(disabled)
        }
    }

    @Synchronized fun snapshot(): Map<String, Any> = mapOf(
        "callbacks" to callbacks,
        "allowlisted_callbacks" to allowlisted,
        "disabled_callbacks" to disabled,
    )

    @Synchronized fun reset() {
        callbacks = 0
        allowlisted = 0
        disabled = 0
    }

    private fun increment(count: Int) = (count + 1).coerceAtMost(1_000_000)
}

/** System-granted live payment notifications only; no history query or raw text retention. */
class PaymentNotificationService : NotificationListenerService() {
    companion object {
        private const val DIAGNOSTICS_MODULE = "payment.notification"
        private val callbackCounts = NotificationCallbackCounts()
        internal fun callbackCounts() = callbackCounts.snapshot()
        internal fun resetCallbackCounts() = callbackCounts.reset()
        @Volatile internal var connected = false
            private set
        @Volatile internal var onReceiptSpooled: (() -> Unit)? = null
        @Volatile internal var onConnectionChanged: (() -> Unit)? = null
    }

    override fun onListenerConnected() {
        super.onListenerConnected()
        connected = true
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "service.connected", "success")
        onConnectionChanged?.invoke()
    }

    override fun onListenerDisconnected() {
        connected = false
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "service.disconnected", "success", "service_disconnected")
        onConnectionChanged?.invoke()
        super.onListenerDisconnected()
    }

    override fun onDestroy() {
        if (connected) Diagnostics.record(this, DIAGNOSTICS_MODULE, "service.disconnected", "success", "service_disconnected")
        connected = false
        onConnectionChanged?.invoke()
        super.onDestroy()
    }

    override fun onNotificationPosted(sbn: StatusBarNotification?) {
        val event = sbn ?: run {
            callbackCounts.record(false, false)
            return
        }
        val pkg = event.packageName
        // Never inspect extras of unrelated apps, or any notification when off.
        val source = PaymentDiagnostics.source(pkg)
        val enabled = source != null && PaymentNotificationIntake.enabled(this)
        callbackCounts.record(source != null, enabled)
        if (!enabled) return
        val detailed = Diagnostics.detailed(this, DIAGNOSTICS_MODULE)
        val traceId = Diagnostics.newTrace()
        fun filtered(reason: String, details: Map<String, Any> = emptyMap()) {
            Diagnostics.record(this, DIAGNOSTICS_MODULE, "notification.filtered", "skipped", reason,
                traceId = traceId, source = source, details = details)
        }
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "event.received", "received",
            traceId = traceId, source = source,
            details = if (detailed) mapOf("enabled" to true, "connected" to connected) else emptyMap())
        if (!connected) return filtered("service_disconnected", if (detailed) mapOf("connected" to false) else emptyMap())
        if (!PaymentNotificationIntake.granted(this)) return filtered("permission_denied",
            if (detailed) mapOf("permission_granted" to false) else emptyMap())
        val postedAt = event.postTime
        val now = System.currentTimeMillis()
        if (postedAt < PaymentNotificationIntake.enabledAt(this) || postedAt !in (now - 300_000L)..(now + 60_000L)) return filtered("stale")
        val notice = event.notification
        if (notice.flags and Notification.FLAG_GROUP_SUMMARY != 0) return filtered("group_summary")
        if (notice.flags and Notification.FLAG_ONGOING_EVENT != 0) return filtered("ongoing")
        val extras = notice.extras ?: return filtered("missing_extras", if (detailed) mapOf("extras_present" to false) else emptyMap())
        if (extras.containsKey(Notification.EXTRA_MESSAGES)) return filtered("messaging_style")
        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString()
            ?: return filtered("missing_title", if (detailed) mapOf("extras_present" to true, "title_present" to false) else emptyMap())
        val body = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString()?.takeIf { it.isNotBlank() }
            ?: extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()?.takeIf { it.isNotBlank() }
            ?: extras.getCharSequenceArray(Notification.EXTRA_TEXT_LINES)
                ?.takeIf { it.size in 1..16 && it.all { line -> line != null && line.length <= 512 } }
                ?.joinToString("\n")
            ?: return filtered("missing_body", if (detailed) mapOf("extras_present" to true, "title_present" to true, "body_present" to false) else emptyMap())
        val start = SystemClock.elapsedRealtime()
        val result = PaymentNotificationParser.extractOutcome(pkg, title, body, event.key, Instant.ofEpochMilli(postedAt), detailed)
        // A recognised WeChat heading can precede the first readable result
        // frame. The other service independently checks its grant and window.
        if (pkg == PaymentScreenExtractor.PACKAGE_WECHAT && PaymentNotificationIntake.active(this) &&
            (result is PaymentNotificationParser.Outcome.Captured ||
                result is PaymentNotificationParser.Outcome.Skipped && result.reason in setOf("unsupported_line", "no_amount"))
        ) {
            PaymentAccessibilityService.onWalletNotice?.invoke(pkg)
        }
        if (result is PaymentNotificationParser.Outcome.Skipped) {
            Diagnostics.record(this, DIAGNOSTICS_MODULE, "parse.finished", "skipped", result.reason,
                traceId = traceId, durationMs = SystemClock.elapsedRealtime() - start, source = source, details = result.details)
            return
        }
        val evidence = (result as PaymentNotificationParser.Outcome.Captured).evidence
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "parse.finished", "success",
            traceId = traceId, durationMs = SystemClock.elapsedRealtime() - start, source = source, details = result.details)
        if (!PaymentNotificationIntake.active(this)) return filtered("disabled")
        val spool = AccessibilityReceiptSpool(File(filesDir, AccessibilityReceiptSpool.DIR))
        if (PaymentDiagnostics.persist(this, spool, evidence.source, evidence.reference,
                evidence.text, traceId) is AccessibilityReceiptSpool.WriteResult.Written) {
            Diagnostics.record(this, DIAGNOSTICS_MODULE, "reminder.posted", "skipped", "not_sent",
                traceId = traceId, source = source)
            onReceiptSpooled?.invoke()
        }
    }
}
