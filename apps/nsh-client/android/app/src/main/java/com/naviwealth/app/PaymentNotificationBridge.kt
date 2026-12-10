package com.naviwealth.app

import android.app.Activity
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import com.longbridge.nsh.NshView

internal class PaymentNotificationBridge(
    private val activity: Activity,
    private val nsh: NshView,
    private val drainPending: () -> Unit,
) {
    private val main = Handler(Looper.getMainLooper())
    private var foreground = false
    private var destroyed = false
    private var lastPermissionState: Map<String, Any>? = null

    init {
        nsh.handle("paymentNotices.status") { _, reply -> reply.resolve(status()) }
        nsh.handle("paymentNotices.setEnabled") { args, reply ->
            val enabled = (args as? Map<*, *>)?.get("enabled") as? Boolean
            if (enabled == null || destroyed || !foreground) {
                reply.reject("invalid_request")
                return@handle
            }
            PaymentNotificationIntake.setEnabled(activity, enabled && PaymentNotificationIntake.available())
            reply.resolve(status())
            emitStatus()
        }
        nsh.handle("paymentNotices.openSettings") { _, reply ->
            val opened = foreground && !destroyed && runCatching {
                activity.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
            }.isSuccess
            reply.resolve(mapOf("opened" to opened))
        }
        PaymentNotificationService.onReceiptSpooled = {
            main.post {
                if (!destroyed && foreground) {
                    drainPending()
                    emitStatus()
                }
            }
        }
        PaymentNotificationService.onConnectionChanged = {
            main.post { if (!destroyed && foreground) emitStatus() }
        }
    }

    fun onForeground() {
        if (destroyed) return
        foreground = true
        emitStatus()
    }

    fun onBackground() { foreground = false }

    fun destroy() {
        destroyed = true
        PaymentNotificationService.onReceiptSpooled = null
        PaymentNotificationService.onConnectionChanged = null
    }

    private fun status(): Map<String, Any> = mapOf(
        "available" to PaymentNotificationIntake.available(),
        "enabled" to PaymentNotificationIntake.enabled(activity),
        "permission_granted" to PaymentNotificationIntake.granted(activity),
        "connected" to PaymentNotificationService.connected,
    )

    private fun emitStatus() {
        if (destroyed) return
        val state = status()
        val reason = when {
            state["enabled"] != true -> "disabled"
            state["permission_granted"] != true -> "permission_denied"
            state["connected"] != true -> "service_disconnected"
            else -> "enabled"
        }
        if (state != lastPermissionState) {
            lastPermissionState = state
            Diagnostics.record(activity, "payment.notification", "permission.checked",
                if (reason == "enabled") "success" else "skipped", reason,
                details = state.filterKeys { it != "available" })
        }
        nsh.send("paymentNotices.statusChanged", state)
    }
}
