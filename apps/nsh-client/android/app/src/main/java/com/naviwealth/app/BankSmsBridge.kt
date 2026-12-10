package com.naviwealth.app

import android.Manifest
import android.app.Activity
import android.os.Handler
import android.os.Looper
import com.longbridge.nsh.NshView

/** An explicit foreground owner action is the only route to enable incoming SMS intake. */
internal class BankSmsBridge(
    private val activity: Activity,
    private val nsh: NshView,
    private val drainPending: () -> Unit,
) {
    companion object {
        private const val PERMISSION_REQUEST = 4308
    }

    private val main = Handler(Looper.getMainLooper())
    private var foreground = false
    private var destroyed = false
    private var permissionInFlight = false
    private var pendingEnable = false

    init {
        nsh.handle("sms.status") { _, reply -> reply.resolve(status()) }
        nsh.handle("sms.setEnabled") { args, reply ->
            val enable = (args as? Map<*, *>)?.get("enabled") as? Boolean
            if (enable == null || destroyed) {
                reply.reject("invalid_request")
                return@handle
            }
            if (!enable) {
                pendingEnable = false
                runCatching { BankSmsIntake.setEnabled(activity, false) }
            } else if (foreground && BankSmsIntake.available(activity)) {
                if (BankSmsIntake.permissionGranted(activity)) {
                    runCatching { BankSmsIntake.setEnabled(activity, true) }
                } else if (!permissionInFlight) {
                    pendingEnable = true
                    permissionInFlight = true
                    try {
                        activity.requestPermissions(arrayOf(Manifest.permission.RECEIVE_SMS), PERMISSION_REQUEST)
                    } catch (_: Exception) {
                        permissionInFlight = false
                        pendingEnable = false
                    }
                }
            }
            reply.resolve(status())
            emitStatus()
        }
        BankSmsReceiver.onReceiptSpooled = {
            main.post {
                if (!destroyed && foreground) drainPending()
            }
        }
    }

    fun onForeground() {
        if (destroyed) return
        foreground = true
        // A revoked or unavailable permission cannot leave an enabled receiver.
        if (BankSmsIntake.optedIn(activity) && !BankSmsIntake.isEnabled(activity)) {
            runCatching { BankSmsIntake.setEnabled(activity, false) }
        }
        applyPermissionDecision()
        emitStatus()
    }

    fun onBackground() { foreground = false }

    fun onPermissionResult(code: Int) {
        if (code != PERMISSION_REQUEST || destroyed) return
        permissionInFlight = false
        val granted = BankSmsIntake.permissionGranted(activity)
        Diagnostics.record(activity, "payment.sms", "permission.checked", if (granted) "success" else "skipped",
            if (granted) null else "permission_denied")
        if (!pendingEnable || !granted) {
            pendingEnable = false
            runCatching { BankSmsIntake.setEnabled(activity, false) }
        }
        // Depending on the device, the permission result can arrive while
        // the activity is stopped. Complete that same explicit owner's
        // request on its next foreground entry, never from the background.
        applyPermissionDecision()
        emitStatus()
    }

    private fun applyPermissionDecision() {
        if (!foreground || permissionInFlight || !pendingEnable) return
        pendingEnable = false
        runCatching { BankSmsIntake.setEnabled(activity, BankSmsIntake.permissionGranted(activity)) }
    }

    fun destroy() {
        destroyed = true
        pendingEnable = false
        BankSmsReceiver.onReceiptSpooled = null
    }

    private fun status(): Map<String, Boolean> = mapOf(
        "available" to BankSmsIntake.available(activity),
        "enabled" to BankSmsIntake.isEnabled(activity),
        "permission_granted" to BankSmsIntake.permissionGranted(activity),
    )

    private fun emitStatus() {
        if (!destroyed) nsh.send("sms.statusChanged", status())
    }
}
