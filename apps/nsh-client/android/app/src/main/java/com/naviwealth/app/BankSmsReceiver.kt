package com.naviwealth.app

import android.Manifest
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Telephony
import android.telephony.SubscriptionManager
import java.io.File
import java.time.Instant
import java.util.UUID

/** The component stays disabled until the owner opts in and Android grants the permission. */
internal object BankSmsIntake {
    private fun component(context: Context) = ComponentName(context, BankSmsReceiver::class.java)

    fun available(context: Context): Boolean = context.packageManager.hasSystemFeature(PackageManager.FEATURE_TELEPHONY)
    fun permissionGranted(context: Context): Boolean =
        context.checkSelfPermission(Manifest.permission.RECEIVE_SMS) == PackageManager.PERMISSION_GRANTED

    fun optedIn(context: Context): Boolean = context.packageManager.getComponentEnabledSetting(component(context)) ==
        PackageManager.COMPONENT_ENABLED_STATE_ENABLED

    fun isEnabled(context: Context): Boolean = available(context) && permissionGranted(context) && optedIn(context)

    fun setEnabled(context: Context, enabled: Boolean) {
        val next = if (enabled && available(context) && permissionGranted(context)) {
            PackageManager.COMPONENT_ENABLED_STATE_ENABLED
        } else {
            PackageManager.COMPONENT_ENABLED_STATE_DISABLED
        }
        if (context.packageManager.getComponentEnabledSetting(component(context)) != next) {
            context.packageManager.setComponentEnabledSetting(component(context), next, PackageManager.DONT_KILL_APP)
        }
    }
}

/** Processes only opted-in bank purchase notifications; no inbox access or raw message retention. */
class BankSmsReceiver : BroadcastReceiver() {
    companion object {
        @Volatile var onReceiptSpooled: (() -> Unit)? = null
            internal set
    }

    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Telephony.Sms.Intents.SMS_RECEIVED_ACTION || !BankSmsIntake.isEnabled(context)) return
        // Android sends this protected broadcast. Do not inspect any message
        // body unless its originating number is one of the supported banks.
        val messages = runCatching { Telephony.Sms.Intents.getMessagesFromIntent(intent) }.getOrNull() ?: return
        if (messages.size !in 1..4) return
        val sender = messages.first().originatingAddress ?: return
        if (!BankSmsParser.isSupportedSender(sender) || messages.any { it.originatingAddress != sender }) return
        val text = buildString {
            for (message in messages) {
                val part = message.messageBody ?: return
                if (length + part.length > 512) return
                append(part)
            }
        }
        val subscription = if (Build.VERSION.SDK_INT >= 29) {
            intent.getIntExtra(SubscriptionManager.EXTRA_SUBSCRIPTION_INDEX, -1)
        } else -1
        val timestamps = messages.map { it.timestampMillis }
        // The delivery timestamp is not the transaction's time or reference.
        // Use an independent receipt identity if its metadata is unavailable.
        val identity = if (timestamps.all { it > 0 }) {
            "$sender:$subscription:${timestamps.joinToString(":")}"
        } else UUID.randomUUID().toString()
        val receipt = BankSmsParser.fromDelivery(sender, text, identity, Instant.now()) ?: return
        if (!BankSmsIntake.isEnabled(context)) return
        val spool = AccessibilityReceiptSpool(File(context.filesDir, AccessibilityReceiptSpool.DIR))
        if (spool.write("bank-sms", receipt.reference, receipt.text) != null) {
            onReceiptSpooled?.invoke()
        }
    }
}
