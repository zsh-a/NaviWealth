package com.naviwealth.app

import android.content.Context

/**
 * App-private preferences shared between `MainActivity` (NSH bridge) and
 * `PaymentAccessibilityService` so the service respects the owner's toggle even
 * when the UI process is not in the foreground.
 */
internal object AccessibilityPrefs {
    private const val PREFS_NAME = "naviwealth_auto_capture"
    private const val KEY_ENABLED = "enabled"
    private const val KEY_NOTIFY = "notify"

    fun isEnabled(context: Context): Boolean =
        context.applicationContext
            .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .getBoolean(KEY_ENABLED, false)

    fun isNotifyEnabled(context: Context): Boolean =
        context.applicationContext
            .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .getBoolean(KEY_NOTIFY, true)

    fun setConfig(context: Context, enabled: Boolean, notify: Boolean) {
        context.applicationContext
            .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(KEY_ENABLED, enabled)
            .putBoolean(KEY_NOTIFY, notify)
            .apply()
    }
}
