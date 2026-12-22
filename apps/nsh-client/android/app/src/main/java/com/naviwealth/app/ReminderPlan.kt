package com.naviwealth.app

import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId

/** One notice the app already decided to show. `at` is local wall time, so a
 * trip or a clock change moves it with the owner's day. */
internal data class ReminderNotice(
    val rule: String,
    val at: LocalDateTime,
    val title: String,
    val text: String,
    val category: String,
    val snoozed: Boolean = false,
) {
    fun millis(zone: ZoneId): Long = at.atZone(zone).toInstant().toEpochMilli()

    fun json(): JSONObject = JSONObject()
        .put("rule", rule).put("at", at.toString()).put("title", title)
        .put("text", text).put("category", category).put("snoozed", snoozed)

    companion object {
        fun parse(row: JSONObject): ReminderNotice? = runCatching {
            ReminderNotice(
                rule = row.getString("rule").also { require(it.isNotEmpty() && it.length <= 128) },
                at = LocalDateTime.parse(row.getString("at")),
                title = row.getString("title").take(120),
                text = row.optString("text").take(400),
                category = row.optString("category").take(60),
                snoozed = row.optBoolean("snoozed"),
            )
        }.getOrNull()
    }
}

/** What happened while no engine was running. Rust reads these on resume. */
internal data class ReminderLog(val rule: String, val at: LocalDateTime, val action: String) {
    fun json(): JSONObject = JSONObject().put("rule", rule).put("at", at.toString()).put("action", action)
}

/** The bounded queue between the rule engine and Android's alarm clock. */
internal data class ReminderPlan(
    val notices: List<ReminderNotice> = emptyList(),
    val log: List<ReminderLog> = emptyList(),
) {
    /** A new plan replaces every planned notice, but never a pending snooze. */
    fun replace(next: List<ReminderNotice>, live: Set<String>): ReminderPlan =
        copy(notices = (notices.filter { it.snoozed && it.rule in live } + next)
            .sortedBy { it.at }.take(MAX_NOTICES))

    fun next(): ReminderNotice? = notices.minByOrNull { it.at }

    /** After a phone was off, say each rule once instead of replaying the days. */
    fun due(now: LocalDateTime): Pair<List<ReminderNotice>, ReminderPlan> {
        val (ready, later) = notices.partition { !it.at.isAfter(now) }
        if (ready.isEmpty()) return emptyList<ReminderNotice>() to this
        val latest = ready.groupBy { it.rule }.values.map { rows -> rows.maxBy { it.at } }
        val show = latest.filter { it.at.isAfter(now.minusHours(LATE_HOURS)) }
        val entries = latest.map { ReminderLog(it.rule, it.at, if (it in show) "shown" else "missed") }
        return show to copy(notices = later, log = (log + entries).takeLast(MAX_LOG))
    }

    fun act(rule: String, action: String, notice: ReminderNotice?, now: LocalDateTime): ReminderPlan {
        val kept = when (action) {
            "snooze" -> if (notice == null) notices else notices +
                notice.copy(at = now.plusHours(1).withNano(0), snoozed = true)
            "mute" -> notices.filterNot { it.rule == rule && it.at.toLocalDate() == now.toLocalDate() }
            "done" -> notices.filterNot { it.rule == rule && it.snoozed }
            else -> return this
        }
        return copy(notices = kept.sortedBy { it.at }, log = (log + ReminderLog(rule, now.withNano(0), action)).takeLast(MAX_LOG))
    }

    fun json(): String = JSONObject()
        .put("notices", JSONArray(notices.map { it.json() }))
        .put("log", JSONArray(log.map { it.json() }))
        .toString()

    companion object {
        const val MAX_NOTICES = 400
        const val MAX_LOG = 256
        const val LATE_HOURS = 24L

        fun notices(rows: JSONArray): List<ReminderNotice> =
            (0 until minOf(rows.length(), MAX_NOTICES)).mapNotNull { rows.optJSONObject(it)?.let(ReminderNotice::parse) }

        fun parse(text: String): ReminderPlan = runCatching {
            val root = JSONObject(text)
            val log = root.getJSONArray("log")
            ReminderPlan(
                notices(root.getJSONArray("notices")),
                (0 until minOf(log.length(), MAX_LOG)).map {
                    val row = log.getJSONObject(it)
                    ReminderLog(row.getString("rule"), LocalDateTime.parse(row.getString("at")), row.getString("action"))
                },
            )
        }.getOrDefault(ReminderPlan())

        fun local(now: Long, zone: ZoneId): LocalDateTime = LocalDateTime.ofInstant(Instant.ofEpochMilli(now), zone)
    }
}
