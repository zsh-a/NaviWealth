package com.naviwealth.app

import android.Manifest
import android.app.Activity
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import com.longbridge.nsh.NshView
import java.io.File

/**
 * Host bridge between the NSH/Rust app and Android's `PaymentAccessibilityService`.
 *
 * Exposes explicit host calls:
 * - `accessibility.status` -> `{ available, service_enabled, connected, enabled, notify }`
 * - `accessibility.setConfig` -> updates in-app `enabled` and `notify` flags
 * - `accessibility.openSettings` -> opens Android Accessibility Settings
 * - `accessibility.drain` -> emits `accessibility.receipts` for any spooled files
 */
internal class AccessibilityBridge(private val activity: Activity, private val nsh: NshView) {
    companion object {
        private const val REQ_POST_NOTIFICATIONS = 4109
    }

    private val main = Handler(Looper.getMainLooper())
    private val spool = AccessibilityReceiptSpool(File(activity.filesDir, AccessibilityReceiptSpool.DIR))
    @Volatile private var destroyed = false
    private var lastPermissionState: String? = null

    init {
        nsh.handle("accessibility.status") { _, reply ->
            reply.resolve(statusPayload())
        }
        nsh.handle("accessibility.setConfig") { args, reply ->
            val data = args as? Map<*, *>
            val enabled = data?.get("enabled") as? Boolean ?: AccessibilityPrefs.isEnabled(activity)
            val notify = data?.get("notify") as? Boolean ?: AccessibilityPrefs.isNotifyEnabled(activity)
            AccessibilityPrefs.setConfig(activity, enabled, notify)
            if (enabled && notify && isSystemServiceEnabled()) {
                requestNotificationPermissionIfNeeded()
            }
            val status = statusPayload()
            reply.resolve(status)
            emitStatus()
        }
        nsh.handle("accessibility.openSettings") { _, reply ->
            val opened = openAccessibilitySettings()
            reply.resolve(mapOf("opened" to opened))
        }
        nsh.handle("accessibility.drain") { _, reply ->
            val count = drainPending()
            reply.resolve(mapOf("count" to count))
        }
        nsh.handle("accessibility.clearReminder") { _, reply ->
            if (spool.pendingFiles().isEmpty()) {
                activity.getSystemService(NotificationManager::class.java)
                    ?.cancel(PaymentAccessibilityService.RECEIPT_NOTIFICATION_ID)
            }
            reply.resolve(true)
        }
        PaymentAccessibilityService.onReceiptSpooled = {
            if (!destroyed) {
                main.post {
                    if (!destroyed) {
                        drainPending()
                    }
                }
            }
        }
        PaymentAccessibilityService.onConnectionChanged = {
            if (!destroyed) {
                main.post {
                    if (!destroyed) {
                        emitStatus()
                    }
                }
            }
        }
    }

    fun onForeground() {
        if (destroyed) return
        emitStatus()
        drainPending()
    }

    fun handleIntent(intent: Intent?) {
        if (destroyed || intent == null) return
        if (intent.getBooleanExtra(PaymentAccessibilityService.EXTRA_OPEN_RECEIPTS, false)) {
            intent.removeExtra(PaymentAccessibilityService.EXTRA_OPEN_RECEIPTS)
            drainPending()
            nsh.send("accessibility.openReceipts", emptyMap<String, Any>())
        }
    }

    fun drainPending(): Int {
        if (destroyed) return 0
        val files = spool.pendingFiles()
        if (files.isEmpty()) return 0
        val payload = files.map { mapOf("path" to it.absolutePath) }
        nsh.send("accessibility.receipts", mapOf("files" to payload))
        // Individual trace IDs are read from the durable envelope in Rust.
        Diagnostics.record(activity, "payment.spool", "host.delivered", "success", count = files.size)
        return files.size
    }

    fun destroy() {
        destroyed = true
        PaymentAccessibilityService.onReceiptSpooled = null
        PaymentAccessibilityService.onConnectionChanged = null
    }

    private fun emitStatus() {
        if (destroyed) return
        val state = statusPayload()
        val reason = when {
            state["enabled"] != true -> "disabled"
            state["service_enabled"] != true -> "permission_denied"
            !PaymentAccessibilityService.isConnected -> "service_disconnected"
            else -> "enabled"
        }
        if (reason != lastPermissionState) {
            lastPermissionState = reason
            Diagnostics.record(activity, "payment.accessibility", "permission.checked",
                if (reason == "enabled") "success" else "skipped", reason)
        }
        nsh.send("accessibility.statusChanged", state)
    }

    private fun statusPayload(): Map<String, Any> = mapOf(
        "available" to true,
        "service_enabled" to isSystemServiceEnabled(),
        "connected" to PaymentAccessibilityService.isConnected,
        "enabled" to AccessibilityPrefs.isEnabled(activity),
        "notify" to AccessibilityPrefs.isNotifyEnabled(activity),
    )

    private fun isSystemServiceEnabled(): Boolean {
        if (PaymentAccessibilityService.isConnected) return true
        val expected = ComponentName(activity, PaymentAccessibilityService::class.java)
        val enabledServices = Settings.Secure.getString(
            activity.contentResolver,
            Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES,
        ) ?: return false
        return enabledServices
            .split(':')
            .mapNotNull { ComponentName.unflattenFromString(it) }
            .any { it == expected }
    }

    private fun openAccessibilitySettings(): Boolean = try {
        val intent = Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        activity.startActivity(intent)
        true
    } catch (_: Exception) {
        false
    }

    private fun requestNotificationPermissionIfNeeded() {
        if (Build.VERSION.SDK_INT >= 33 &&
            activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_POST_NOTIFICATIONS)
        }
    }
}
