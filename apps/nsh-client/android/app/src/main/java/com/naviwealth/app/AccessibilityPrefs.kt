package com.naviwealth.app

import android.content.Context
import android.content.SharedPreferences

/**
 * App-private preferences shared between `MainActivity` (NSH bridge) and
 * `PaymentAccessibilityService` so the service respects the owner's toggle even
 * when the UI process is not in the foreground.
 */
internal object AccessibilityPrefs {
    private const val PREFS_NAME = "naviwealth_auto_capture"
    const val KEY_ENABLED = "enabled"
    private const val KEY_NOTIFY = "notify"

    fun preferences(context: Context): SharedPreferences =
        context.applicationContext
            .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun isEnabled(context: Context): Boolean =
        preferences(context)
            .getBoolean(KEY_ENABLED, false)

    fun isNotifyEnabled(context: Context): Boolean =
        preferences(context)
            .getBoolean(KEY_NOTIFY, false)

    fun setConfig(context: Context, enabled: Boolean, notify: Boolean) {
        preferences(context)
            .edit()
            .putBoolean(KEY_ENABLED, enabled)
            .putBoolean(KEY_NOTIFY, notify)
            .apply()
    }
}
