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

/** System-granted live payment notifications only; no history query or raw text retention. */
class PaymentNotificationService : NotificationListenerService() {
    companion object {
        private const val DIAGNOSTICS_MODULE = "payment.notification"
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
        val event = sbn ?: return
        val pkg = event.packageName
        // Never inspect extras of unrelated apps, or any notification when off.
        val source = PaymentDiagnostics.source(pkg) ?: return
        if (!PaymentNotificationIntake.enabled(this)) return
        val traceId = Diagnostics.newTrace()
        fun filtered(reason: String) {
            Diagnostics.record(this, DIAGNOSTICS_MODULE, "notification.filtered", "skipped", reason,
                traceId = traceId, source = source)
        }
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "event.received", "received",
            traceId = traceId, source = source)
        if (!connected) return filtered("service_disconnected")
        if (!PaymentNotificationIntake.granted(this)) return filtered("permission_denied")
        val postedAt = event.postTime
        val now = System.currentTimeMillis()
        if (postedAt < PaymentNotificationIntake.enabledAt(this) || postedAt !in (now - 300_000L)..(now + 60_000L)) return filtered("stale")
        val notice = event.notification
        if (notice.flags and Notification.FLAG_GROUP_SUMMARY != 0) return filtered("group_summary")
        if (notice.flags and Notification.FLAG_ONGOING_EVENT != 0) return filtered("ongoing")
        val extras = notice.extras ?: return filtered("missing_extras")
        if (extras.containsKey(Notification.EXTRA_MESSAGES)) return filtered("messaging_style")
        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString() ?: return filtered("missing_title")
        val body = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString()?.takeIf { it.isNotBlank() }
            ?: extras.getCharSequence(Notification.EXTRA_TEXT)?.toString() ?: return filtered("missing_body")
        val start = SystemClock.elapsedRealtime()
        val result = PaymentNotificationParser.extractOutcome(pkg, title, body, event.key, Instant.ofEpochMilli(postedAt))
        if (result is PaymentNotificationParser.Outcome.Skipped) {
            Diagnostics.record(this, DIAGNOSTICS_MODULE, "parse.finished", "skipped", result.reason,
                traceId = traceId, durationMs = SystemClock.elapsedRealtime() - start, source = source)
            return
        }
        val evidence = (result as PaymentNotificationParser.Outcome.Captured).evidence
        Diagnostics.record(this, DIAGNOSTICS_MODULE, "parse.finished", "success",
            traceId = traceId, durationMs = SystemClock.elapsedRealtime() - start, source = source)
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
