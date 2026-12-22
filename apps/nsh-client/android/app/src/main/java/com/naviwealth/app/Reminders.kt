package com.naviwealth.app

import android.Manifest
import android.app.Activity
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.AtomicFile
import com.longbridge.nsh.NshView
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.time.LocalDateTime
import java.time.ZoneId

/** Shows notices the rule engine planned. It reads no records and decides nothing. */
internal object Reminders {
    private const val CHANNEL = "reminders"
    private const val OLD_CHANNEL = "conditions"
    private const val REQUEST = 4121
    private const val WINDOW_MILLIS = 10 * 60_000L
    private const val EXTRA_OPEN = "com.naviwealth.app.OPEN_REMINDER"
    const val EXTRA_RULE = "rule"
    const val EXTRA_NOTICE = "notice"
    const val DUE = "com.naviwealth.app.REMINDER_DUE"
    const val ACT = "com.naviwealth.app.REMINDER_ACT"

    fun install(activity: Activity, nsh: NshView) {
        nsh.handle("reminders.request") { _, reply ->
            if (Build.VERSION.SDK_INT >= 33 && !allowed(activity)) {
                activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQUEST)
            }
            reply.resolve(true)
        }
        nsh.handle("reminders.status") { _, reply ->
            reply.resolve(mapOf("allowed" to allowed(activity), "exact" to exact(activity)))
        }
        // Opens whichever system page can fix what `status` reported.
        nsh.handle("reminders.settings") { _, reply ->
            val page = if (allowed(activity) && Build.VERSION.SDK_INT >= 31) {
                Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, Uri.parse("package:${activity.packageName}"))
            } else {
                Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName)
            }
            runCatching { activity.startActivity(page) }
            reply.resolve(true)
        }
        // One JSON string each way keeps the plan's shape in one place.
        nsh.handle("reminders.sync") { value, reply ->
            val root = runCatching { JSONObject(value as String) }.getOrNull()
            if (root == null) {
                reply.resolve(null)
            } else {
                val live = root.optJSONArray("live") ?: JSONArray()
                reply.resolve(sync(
                    activity.applicationContext,
                    ReminderPlan.notices(root.optJSONArray("notices") ?: JSONArray()),
                    (0 until live.length()).map { live.getString(it) }.toSet(),
                ))
            }
        }
    }

    fun open(nsh: NshView, intent: Intent) {
        val rule = intent.getStringExtra(EXTRA_OPEN) ?: return
        intent.removeExtra(EXTRA_OPEN)
        nsh.send("reminders.open", rule)
    }

    /** Hands back the log and forgets it; Rust stores it before the next sync. */
    @Synchronized
    private fun sync(context: Context, notices: List<ReminderNotice>, live: Set<String>): String {
        val old = read(context)
        write(context, old.replace(notices, live).copy(log = emptyList()))
        val manager = context.getSystemService(NotificationManager::class.java)
        manager?.activeNotifications?.filter { it.notification.channelId == CHANNEL && it.tag !in live }
            ?.forEach { manager.cancel(it.tag, it.id) }
        deliver(context)
        return JSONArray(old.log.map { it.json() }).toString()
    }

    @Synchronized
    fun deliver(context: Context) {
        val (ready, rest) = read(context).due(now())
        if (ready.isNotEmpty() || rest != read(context)) write(context, rest)
        // Several at once ring once.
        ready.forEachIndexed { index, notice -> post(context, notice, ring = index == 0) }
        arm(context, rest)
    }

    @Synchronized
    fun act(context: Context, rule: String, action: String, notice: ReminderNotice?) {
        val plan = read(context).act(rule, action, notice, now())
        write(context, plan)
        context.getSystemService(NotificationManager::class.java)?.cancel(rule, REQUEST)
        arm(context, plan)
    }

    private fun now(): LocalDateTime = ReminderPlan.local(System.currentTimeMillis(), ZoneId.systemDefault())

    private fun file(context: Context) = AtomicFile(File(context.filesDir, "naviwealth-reminders-v1.json"))

    private fun read(context: Context): ReminderPlan =
        runCatching { file(context).readFully().toString(Charsets.UTF_8) }.map(ReminderPlan::parse).getOrDefault(ReminderPlan())

    private fun write(context: Context, plan: ReminderPlan) {
        val file = file(context)
        val out = file.startWrite()
        try {
            out.write(plan.json().toByteArray())
            file.finishWrite(out)
        } catch (error: java.io.IOException) {
            file.failWrite(out)
        }
    }

    private fun exact(context: Context): Boolean = Build.VERSION.SDK_INT < 31 ||
        context.getSystemService(AlarmManager::class.java)?.canScheduleExactAlarms() == true

    /** Arms the earliest notice; its delivery arms the next. */
    private fun arm(context: Context, plan: ReminderPlan) {
        val alarms = context.getSystemService(AlarmManager::class.java) ?: return
        fun pending(code: Int) = PendingIntent.getBroadcast(
            context, code, Intent(context, ReminderReceiver::class.java).setAction(DUE),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val main = pending(REQUEST)
        val awake = pending(REQUEST + 1)
        alarms.cancel(awake)
        val at = plan.next()?.millis(ZoneId.systemDefault())
        if (at == null) {
            alarms.cancel(main)
            return
        }
        if (exact(context)) {
            try {
                alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, main)
                return
            } catch (error: SecurityException) {
                // The grant was withdrawn between the check and the call.
            }
        }
        // An inexact idle alarm may drift by up to an hour. The windowed one
        // covers an awake phone within Android's shortest window; the first to
        // arrive delivers the notice and the other finds nothing due.
        alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, main)
        alarms.setWindow(AlarmManager.RTC_WAKEUP, at, WINDOW_MILLIS, awake)
    }

    private fun allowed(context: Context): Boolean =
        (Build.VERSION.SDK_INT < 33 ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) &&
            context.getSystemService(NotificationManager::class.java)?.areNotificationsEnabled() == true

    private fun post(context: Context, notice: ReminderNotice, ring: Boolean) {
        if (!allowed(context)) return
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        val chinese = context.resources.configuration.locales[0].language == "zh"
        val name = if (chinese) "提醒" else "Reminders"
        manager.deleteNotificationChannel(OLD_CHANNEL)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, name, NotificationManager.IMPORTANCE_HIGH))
        fun action(id: String, zh: String, en: String): Notification.Action {
            val intent = Intent(context, ReminderReceiver::class.java).setAction(ACT)
                // The URI separates pending intents that share a request code.
                .setData(Uri.parse("naviwealth-reminder:$id/${Uri.encode(notice.rule)}"))
                .putExtra(EXTRA_RULE, notice.rule).putExtra(EXTRA_NOTICE, notice.json().toString())
            val pending = PendingIntent.getBroadcast(
                context, REQUEST, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            return Notification.Action.Builder(null, if (chinese) zh else en, pending).build()
        }
        val open = PendingIntent.getActivity(
            context, REQUEST,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                .setData(Uri.parse("naviwealth-reminder:open/${Uri.encode(notice.rule)}"))
                .putExtra(EXTRA_OPEN, notice.rule),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        // A locked screen names the kind of reminder, never an amount or a reading.
        val public = Notification.Builder(context, CHANNEL)
            .setSmallIcon(context.applicationInfo.icon).setContentTitle(notice.category.ifEmpty { name }).build()
        val builder = Notification.Builder(context, CHANNEL)
            .setSmallIcon(context.applicationInfo.icon)
            .setContentTitle(notice.title)
            .setContentText(notice.text)
            .setStyle(Notification.BigTextStyle().bigText(notice.text))
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(public)
            .setContentIntent(open)
            .setAutoCancel(true)
            .addAction(action("done", "完成", "Done"))
            .addAction(action("snooze", "一小时后", "In 1 hour"))
            .addAction(action("mute", "今天不再提醒", "Not today"))
        if (!ring) builder.setGroup(CHANNEL).setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY)
        manager.notify(notice.rule, REQUEST, builder.build())
    }
}

/** Alarms, restarts, updates and clock changes all lead to the same check. */
class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            Reminders.ACT -> {
                val rule = intent.getStringExtra(Reminders.EXTRA_RULE) ?: return
                val action = intent.data?.schemeSpecificPart?.substringBefore('/') ?: return
                val notice = intent.getStringExtra(Reminders.EXTRA_NOTICE)
                    ?.let { runCatching { JSONObject(it) }.getOrNull() }?.let(ReminderNotice::parse)
                Reminders.act(context, rule, action, notice)
            }
            Reminders.DUE, Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED,
            Intent.ACTION_TIME_CHANGED, Intent.ACTION_TIMEZONE_CHANGED,
            AlarmManager.ACTION_SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED -> Reminders.deliver(context)
        }
    }
}
