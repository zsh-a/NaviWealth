package com.naviwealth.app

import android.app.Notification
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import android.os.Build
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
    }
}

/** System-granted live payment notifications only; no history query or raw text retention. */
class PaymentNotificationService : NotificationListenerService() {
    companion object {
        @Volatile internal var connected = false
            private set
        @Volatile internal var lastReason = "idle"
            private set
        @Volatile internal var lastSource = ""
            private set
        @Volatile internal var onReceiptSpooled: (() -> Unit)? = null
        @Volatile internal var onConnectionChanged: (() -> Unit)? = null
    }

    override fun onListenerConnected() {
        super.onListenerConnected()
        connected = true
        onConnectionChanged?.invoke()
    }

    override fun onListenerDisconnected() {
        connected = false
        onConnectionChanged?.invoke()
        super.onListenerDisconnected()
    }

    override fun onDestroy() {
        connected = false
        onConnectionChanged?.invoke()
        super.onDestroy()
    }

    override fun onNotificationPosted(sbn: StatusBarNotification?) {
        val event = sbn ?: return
        val pkg = event.packageName
        // Never inspect extras of unrelated apps, or any notification when off.
        if (!PaymentScreenExtractor.isAllowlistedPackage(pkg) || !connected || !PaymentNotificationIntake.active(this)) return
        val postedAt = event.postTime
        val now = System.currentTimeMillis()
        if (postedAt < PaymentNotificationIntake.enabledAt(this) || postedAt !in (now - 300_000L)..(now + 60_000L)) return
        val notice = event.notification
        if (notice.flags and (Notification.FLAG_GROUP_SUMMARY or Notification.FLAG_ONGOING_EVENT) != 0) return
        val extras = notice.extras ?: return
        if (extras.containsKey(Notification.EXTRA_MESSAGES)) return
        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString() ?: return
        val body = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString()?.takeIf { it.isNotBlank() }
            ?: extras.getCharSequence(Notification.EXTRA_TEXT)?.toString() ?: return
        val evidence = PaymentNotificationParser.extract(pkg, title, body, event.key, Instant.ofEpochMilli(postedAt))
        lastSource = if (pkg == PaymentScreenExtractor.PACKAGE_ALIPAY) "alipay" else "wechat"
        if (evidence == null) {
            lastReason = "unsupported"
            return
        }
        if (!PaymentNotificationIntake.active(this)) return
        val spool = AccessibilityReceiptSpool(File(filesDir, AccessibilityReceiptSpool.DIR))
        if (spool.write(evidence.source, evidence.reference, evidence.text) != null) {
            lastReason = "captured"
            onReceiptSpooled?.invoke()
        } else {
            lastReason = "already_spooled_or_unavailable"
        }
    }
}
