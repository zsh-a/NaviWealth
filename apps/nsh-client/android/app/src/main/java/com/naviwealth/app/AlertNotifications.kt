package com.naviwealth.app

import android.Manifest
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import com.longbridge.nsh.NshView

/** No balances, prices or health readings leave the app on a lock screen. */
internal object AlertNotifications {
    private const val CHANNEL = "conditions"
    private const val ID = 4121
    private const val EXTRA = "com.naviwealth.app.OPEN_ALERTS"

    fun install(activity: Activity, nsh: NshView) {
        nsh.handle("alerts.request") { _, reply ->
            if (Build.VERSION.SDK_INT >= 33 &&
                activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
            ) {
                activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), ID)
            }
            reply.resolve(true)
        }
        nsh.handle("alerts.post") { _, reply -> reply.resolve(post(activity)) }
    }

    fun open(nsh: NshView, intent: Intent) {
        if (intent.getBooleanExtra(EXTRA, false)) {
            intent.removeExtra(EXTRA)
            nsh.send("alerts.open", emptyMap<String, Any>())
        }
    }

    private fun post(activity: Activity): Boolean {
        if (Build.VERSION.SDK_INT >= 33 &&
            activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return false
        val manager = activity.getSystemService(NotificationManager::class.java) ?: return false
        if (!manager.areNotificationsEnabled()) return false
        val chinese = activity.resources.configuration.locales[0].language == "zh"
        val title = if (chinese) "条件提醒" else "Alerts"
        manager.createNotificationChannel(NotificationChannel(CHANNEL, title, NotificationManager.IMPORTANCE_DEFAULT))
        val intent = Intent(activity, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
            .putExtra(EXTRA, true)
        val pending = PendingIntent.getActivity(
            activity, ID, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        manager.notify(ID, Notification.Builder(activity, CHANNEL)
            .setSmallIcon(activity.applicationInfo.icon)
            .setContentTitle(title)
            .setContentText(if (chinese) "已满足提醒条件，点按查看。" else "An alert triggered. Tap to review.")
            .setContentIntent(pending)
            .setAutoCancel(true)
            .build())
        return true
    }
}
