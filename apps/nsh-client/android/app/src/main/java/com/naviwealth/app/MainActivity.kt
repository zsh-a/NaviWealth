package com.naviwealth.app

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import com.longbridge.nsh.NaviStandalone
import java.io.File

/** Android owns hardware and lifecycle; the existing UI and domain core stay in NSH/Rust. */
class MainActivity : Activity() {
    private val engineId = Diagnostics.newTrace()
    private lateinit var nsh: NaviStandalone
    private lateinit var backups: BackupPicker
    private lateinit var ble: BleBridge
    private lateinit var shares: IncomingShare
    private lateinit var accessibility: AccessibilityBridge
    private lateinit var bankSms: BankSmsBridge
    private lateinit var paymentNotices: PaymentNotificationBridge

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        Diagnostics.record(this, "app", "app.activity_created", "success", engineId = engineId)
        NaviStandalone.configure(this)
        nsh = NaviStandalone(this)
        DiagnosticsBridge(this, nsh, engineId)
        nsh.handle("haptics.motor") { _, reply -> reply.resolve(motorProfile()) }
        nsh.handle("storage.exportCache") { _, reply ->
            reply.resolve(File(cacheDir, "naviwealth-exports").absolutePath)
        }
        Reminders.install(this, nsh)
        backups = BackupPicker(this, nsh)
        ble = BleBridge(this, nsh)
        shares = IncomingShare(this, nsh)
        accessibility = AccessibilityBridge(this, nsh)
        bankSms = BankSmsBridge(this, nsh) { accessibility.drainPending() }
        paymentNotices = PaymentNotificationBridge(this, nsh) { accessibility.drainPending() }
        setContentView(nsh)
        nsh.handleNotificationIntent(intent)
        if (state == null && intent.scheme != "content") nsh.handleUrlSchemeIntent(intent)
        // Handlers exist before evaluating the TSX bundle.
        Diagnostics.record(this, "app", "app.engine_load_requested", "started", engineId = engineId)
        nsh.loadAssetBundle("nsh")
        // A share that launched the app; a recreated activity already had it.
        if (state == null) {
            shares.receive(intent)
            accessibility.handleIntent(intent)
            Reminders.open(nsh, intent)
        }
    }

    // Query once; NSH still performs the system haptic, respecting user settings.
    @Suppress("DEPRECATION")
    private fun motorProfile(): String {
        val motor = if (Build.VERSION.SDK_INT >= 31) {
            getSystemService(VibratorManager::class.java)?.defaultVibrator
        } else {
            getSystemService(Vibrator::class.java)
        }
        if (motor == null || !motor.hasVibrator()) return "none"
        if (Build.VERSION.SDK_INT >= 31 &&
            motor.areAllPrimitivesSupported(VibrationEffect.Composition.PRIMITIVE_TICK)
        ) return "tick"
        return if (motor.hasAmplitudeControl()) "amplitude" else "basic"
    }

    override fun onStart() {
        super.onStart()
        Diagnostics.record(this, "app", "app.foreground", "success", engineId = engineId)
        if (::ble.isInitialized) ble.onForeground()
        if (::accessibility.isInitialized) accessibility.onForeground()
        if (::bankSms.isInitialized) bankSms.onForeground()
        if (::paymentNotices.isInitialized) paymentNotices.onForeground()
    }
    override fun onStop() {
        Diagnostics.record(this, "app", "app.background", "success", engineId = engineId)
        if (::ble.isInitialized) ble.onBackground()
        if (::bankSms.isInitialized) bankSms.onBackground()
        if (::paymentNotices.isInitialized) paymentNotices.onBackground()
        super.onStop()
    }
    override fun onDestroy() {
        if (::backups.isInitialized) backups.destroy()
        if (::ble.isInitialized) ble.destroy()
        if (::shares.isInitialized) shares.destroy()
        if (::bankSms.isInitialized) bankSms.destroy()
        if (::paymentNotices.isInitialized) paymentNotices.destroy()
        if (::accessibility.isInitialized) accessibility.destroy()
        if (::nsh.isInitialized) nsh.destroy()
        Diagnostics.record(this, "app", "app.activity_destroyed", "success", engineId = engineId)
        super.onDestroy()
    }
    override fun onConfigurationChanged(config: Configuration) {
        super.onConfigurationChanged(config)
        if (::nsh.isInitialized) nsh.configurationChanged(this)
    }
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        nsh.handleNotificationIntent(intent)
        if (intent.scheme != "content") nsh.handleUrlSchemeIntent(intent)
        shares.receive(intent)
        accessibility.handleIntent(intent)
        Reminders.open(nsh, intent)
    }
    @Suppress("DEPRECATION")
    @Deprecated("Android 12 and earlier back handling")
    override fun onBackPressed() { if (!nsh.handleBack()) super.onBackPressed() }
    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == BackupPicker.REQUEST) backups.result(resultCode, data)
        else super.onActivityResult(requestCode, resultCode, data)
    }
    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        if (::ble.isInitialized) ble.onPermissionResult(code)
        if (::bankSms.isInitialized) bankSms.onPermissionResult(code)
    }
}
