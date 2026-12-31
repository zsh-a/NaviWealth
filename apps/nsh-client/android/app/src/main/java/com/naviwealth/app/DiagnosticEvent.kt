package com.naviwealth.app

import com.longbridge.nsh.NshAppError
import org.json.JSONObject
import java.util.UUID

/** Persisted diagnostics are a closed vocabulary, not a free-text logger. */
internal object DiagnosticVocabulary {
    val modules = setOf(
        "payment.accessibility", "payment.notification", "payment.sms", "payment.spool", "payment.ingest",
        "app", "assistant", "ble", "ocr", "market", "extensions", "backup", "database", "keyboard",
    )
    val moduleFilters = modules + "payment"
    val levels = setOf("DEBUG", "INFO", "WARN", "ERROR")
    val outcomes = setOf("success", "skipped", "failed", "cancelled", "started", "pending", "duplicate", "received")
    fun engineErrorEvent(kind: NshAppError.Kind) = when (kind) {
        NshAppError.Kind.LOAD -> "app.engine_load_failed"
        NshAppError.Kind.UNCAUGHT -> "app.engine_uncaught"
        NshAppError.Kind.STOPPED -> "app.engine_stopped"
        NshAppError.Kind.HOT_UPDATE -> "app.engine_hot_update_failed"
        NshAppError.Kind.ASSET -> "app.engine_asset_failed"
    }
    val engineErrors = NshAppError.Kind.entries.map(::engineErrorEvent).toSet()
    val events = engineErrors + setOf(
        "started", "finished", "failed", "connected", "disconnected", "config.changed", "event.received",
        "scan.scheduled", "scan.started", "scan.finished", "scan.retry", "window.resolved", "tree.collected",
        "parse.finished", "dedup.checked", "spool.written", "spool.read", "spool.evicted", "host.delivered",
        "queue.inserted", "reminder.posted", "reminder.overlay", "permission.checked", "service.connected", "service.disconnected",
        "service.interrupted", "notification.filtered", "sms.filtered", "receipt.received", "task.started", "task.finished",
        "request.finished", "app.started", "app.foreground", "app.background", "app.previous_exit",
        "export.dropped", "export.suppressed",
        "export.summary", "diagnostics.changed", "app.process_initialized", "app.activity_created", "app.activity_destroyed", "app.engine_load_requested",
        "review.prepared", "review.opened", "review.discarded", "review.linked", "review.corrected", "ledger.committed", "records.refreshed", "ledger.undone",
        "operation.started", "operation.finished", "operation.cancelled", "operation.skipped",
        "keyboard.sample", "permission.requested", "scan.first_result", "scan.first_match", "scan.received",
        "connection.gatt", "connection.services", "connection.subscribed", "connection.first_notification", "connection.closed", "host.rejected",
    )
    val assistantStages = setOf(
        "assistant.summary", "assistant.tool", "assistant.dispatch", "assistant.catalog",
        "assistant.related", "assistant.skills", "assistant.memory", "assistant.goals",
    )
    val reasons = assistantStages + setOf(
        "enabled", "disabled", "unavailable", "permission_denied", "service_disconnected", "no_window",
        "sensitive_screen", "tree_limit", "too_few_nodes", "no_status", "no_success_marker", "no_time",
        "invalid_time", "no_amount", "invalid_amount", "ambiguous_amount", "rejected_screen", "non_success_status",
        "invalid_receipt", "duplicate", "already_spooled", "storage_failed", "not_allowlisted", "captured", "stale",
        "group_summary", "ongoing", "messaging_style", "missing_extras", "missing_title", "missing_body", "unsupported",
        "invalid_message", "invalid_parts", "sender_mismatch", "body_too_long", "manager_unavailable", "channel_blocked",
        "settings_opened", "interrupted", "parse_failed", "sink_unavailable", "not_sent", "invalid_envelope", "invalid_file",
        "invalid_path", "read_failed", "enqueue_failed", "parser_failed", "empty_receipt", "superseded", "overlay_failed",
        "auto_record", "manual_record", "unknown_method", "unknown_merchant", "receipt_conflict", "ineligible_payment",
        "review_stale", "review_failed", "review_busy", "commit_failed", "discard_failed", "refresh_failed", "undo_failed",
        "invalid_fields", "blocked_pattern", "unsupported_title", "unsupported_line", "invalid_merchant", "ambiguous_merchant", "no_completion",
        "bank_signature_missing", "app.exit_crash", "app.exit_native_crash", "app.exit_anr", "app.exit_low_memory",
        "app.exit_resource_limit", "app.exit_initialization_failed", "app.exit_user", "app.exit_self", "app.exit_other",
        "assistant.run", "assistant.offline", "assistant.authentication", "assistant.permission", "assistant.quota",
        "assistant.rate_limit", "assistant.network", "assistant.tls", "assistant.protocol", "assistant.timeout",
        "assistant.output_limit", "assistant.context_limit", "assistant.provider", "assistant.storage", "assistant.interrupted",
        "assistant.http_client", "assistant.http_server", "assistant.refused", "assistant.configuration", "assistant.empty_response",
        "assistant.tool_timeout", "assistant.save_session", "assistant.start_run", "assistant.resolve",
        "assistant.review", "assistant.model_task", "assistant.connection_test",
        "ocr.recognize", "ocr.no_text", "ocr.worker_failed", "ocr.receipt_queued", "ocr.receipt_duplicate",
        "ocr.receipt_rejected", "ocr.non_receipt", "ble.session", "ble.session_closed", "ble.session_invalidated",
        "ble.scan_start", "ble.scan_stop", "ble.connect", "ble.disconnect", "ble.write", "ble.connection_ready",
        "ble.connection_lost", "ble.transport_error", "ble.scan_timeout", "ble.cancelled", "ble.replaced", "ble.app_background",
        "ble.bluetooth_off", "ble.bluetooth_unavailable", "ble.permission_pending", "ble.permission_denied", "ble.invalid_request",
        "ble.scan_failed", "ble.gatt_failed", "ble.disconnected", "ble.service_discovery_failed", "ble.unsupported_profile",
        "ble.notify_failed", "ble.connect_failed", "ble.connect_timeout", "ble.write_failed", "ble.write_timeout",
        "ble.write_queue_full", "ble.write_no_response", "ble.write_default", "market.quotes", "market.fx", "market.superseded",
        "market.provider_failed", "market.partial_failure", "market.quotes_failed", "market.fx_failed", "extensions.integration", "extensions.integration_connect",
        "extensions.package_commit", "extensions.integration_timeout", "extensions.integration_failed",
        "extensions.command_invalid", "extensions.command_unavailable", "extensions.command_inactive", "extensions.command_denied",
        "extensions.command_failed", "extensions.command_slow", "extensions.command_private", "extensions.query_queue_full",
        "extensions.query_wait_slow", "extensions.query_work_slow", "extensions.query_failed", "backup.webdav",
        "backup.export", "backup.restore", "backup.network", "backup.authentication", "backup.server", "backup.storage",
        "backup.invalid_backup", "backup.password", "backup.changed", "backup.unavailable",
        "backup.busy", "database.initialize", "database.worker_failed", "database.init_failed",
        "database.finance_load_slow", "database.finance_reflect_slow", "database.finance_save_slow",
        "keyboard.frames", "keyboard.late_frames", "keyboard.worst_frame", "keyboard.refresh_interval",
        "keyboard.height_changes", "keyboard.window_changes", "keyboard.inset_changes",
    )
    val sources = setOf("wechat", "alipay", "jd", "bank-sms", "bank_sms")
    private val tracePattern = Regex("^[a-f0-9]{32}$")
    fun validTrace(value: String) = tracePattern.matches(value)
    fun newTrace() = UUID.randomUUID().toString().replace("-", "")
    fun matches(filter: String?, module: String) = filter == null || filter == module ||
        (filter == "payment" && module.startsWith("payment."))
}

internal data class DiagnosticFields(
    val module: String,
    val event: String,
    val outcome: String,
    val reason: String? = null,
    val traceId: String? = null,
    val durationMs: Long? = null,
    val count: Int? = null,
    val source: String? = null,
    val details: Map<String, Any> = emptyMap(),
) {
    fun valid() = module in DiagnosticVocabulary.modules && event in DiagnosticVocabulary.events &&
        outcome in DiagnosticVocabulary.outcomes && (reason == null || reason in DiagnosticVocabulary.reasons) &&
        (traceId == null || DiagnosticVocabulary.validTrace(traceId)) && (durationMs == null || durationMs in 0..86_400_000L) &&
        (count == null || count in 0..1_000_000) && (source == null || source in DiagnosticVocabulary.sources) &&
        DiagnosticDetails.parse(module, event, details) != null

    // Window content changes can recur several times per frame. Persist terminal results in
    // standard mode; record fine-grained scan stages only in the time-bounded detailed mode.
    fun detailedOnly() = outcome !in setOf("failed", "cancelled") && (
        (module == "payment.accessibility" && event in setOf(
            "event.received", "scan.scheduled", "scan.started", "scan.retry", "window.resolved", "tree.collected",
        )) || (module == "assistant" && reason in DiagnosticVocabulary.assistantStages) ||
        (module == "ble" && (reason in setOf("ble.scan_start", "ble.scan_stop", "ble.write", "ble.write_no_response", "ble.write_default") ||
            event in setOf("scan.started", "scan.first_result", "scan.first_match", "connection.gatt", "connection.services"))) ||
        module == "keyboard"
    )

    fun level() = when {
        outcome == "failed" -> "ERROR"
        detailedOnly() -> "DEBUG"
        event == "export.dropped" -> "WARN"
        outcome == "skipped" && module == "payment.ingest" -> "WARN"
        else -> "INFO"
    }

    fun hotScanKey(): String? = if (module == "payment.accessibility" && outcome in setOf("skipped", "duplicate", "cancelled") &&
        event in setOf("scan.finished", "parse.finished", "dedup.checked") && reason in setOf(
            "no_success_marker", "no_status", "no_amount", "no_window", "too_few_nodes", "sensitive_screen",
            "tree_limit", "rejected_screen", "non_success_status", "duplicate", "already_spooled", "unsupported", "superseded",
        )
    ) "$event:$outcome:$reason:$source" else null

    companion object {
        val keys = setOf("module", "event", "outcome", "reason", "trace_id", "duration_ms", "count", "source", "details")
        fun fromMap(map: Map<*, *>): DiagnosticFields? {
            if (map.keys.any { it !in keys }) return null
            fun string(key: String): String? = map[key] as? String
            fun number(key: String): Long? = diagnosticLong(map[key])
            for (key in listOf("reason", "trace_id", "source")) {
                if (map[key] != null && string(key) == null) return null
            }
            for (key in listOf("duration_ms", "count")) {
                if (map[key] != null && number(key) == null) return null
            }
            val count = number("count")
            if (count != null && count !in 0..1_000_000L) return null
            val module = string("module") ?: return null
            val event = string("event") ?: return null
            val details = DiagnosticDetails.parse(module, event, map["details"]) ?: return null
            return DiagnosticFields(module, event,
                string("outcome") ?: return null, string("reason"), string("trace_id"), number("duration_ms"),
                count?.toInt(), string("source"), details).takeIf { it.valid() }
        }
    }
}

/** Optional typed measurements; never accept arbitrary key/value payloads. */
internal object DiagnosticDetails {
    private val checks = setOf("status_marker_found", "amount_found", "merchant_found", "method_found", "root_refreshed", "cache_hit",
        "enabled", "permission_granted", "connected", "extras_present", "title_present", "body_present")
    private val counts = setOf("nodes_visited", "text_entries", "rule_version")
    private val durations = setOf("queue_delay_ms", "collect_duration_ms")
    private val parsers = PaymentWallet.entries.flatMap { wallet ->
        listOf(wallet.source, "${wallet.source}.payment_result", "${wallet.source}.bill_detail")
    }.toSet()
    private val counters = setOf("dropped", "suppressed", "callbacks", "allowlisted_callbacks", "disabled_callbacks")
    private val model = Regex("^[A-Za-z0-9 ._()/+-]{1,64}$")
    fun validModel(value: String) = model.matches(value)

    fun parse(module: String, event: String, raw: Any?): Map<String, Any>? {
        val values = when (raw) {
            null -> return emptyMap()
            is JSONObject -> raw.keys().asSequence().associateWith { raw.opt(it) }
            is Map<*, *> -> raw
            else -> return null
        }
        if (values.isEmpty()) return emptyMap()
        val result = linkedMapOf<String, Any>()
        for ((key, value) in values) {
            if (key !is String) return null
            val validated: Any? = when {
                module in setOf("payment.accessibility", "payment.notification") -> when (key) {
                    in checks -> value as? Boolean
                    in counts -> diagnosticLong(value)?.takeIf { it in 0..1_000_000 }?.toInt()
                    in durations -> diagnosticLong(value)?.takeIf { it in 0..86_400_000L }
                    "parser" -> (value as? String)?.takeIf { it in parsers }
                    "event_type" -> (value as? String)?.takeIf { it in setOf("window_state", "window_content", "notice") }
                    "limit_reason" -> (value as? String)?.takeIf { it in setOf("nodes", "depth", "texts") }
                    else -> null
                }
                module == "payment.ingest" && event == "queue.inserted" -> when (key) {
                    "match_rule" -> (value as? String)?.takeIf { it in setOf("reference", "recent_amount") }
                    "related_trace_id" -> (value as? String)?.takeIf(DiagnosticVocabulary::validTrace)
                    else -> null
                }
                module == "app" && event == "app.process_initialized" -> when (key) {
                    "build_number" -> diagnosticLong(value)?.takeIf { it in 1..Long.MAX_VALUE }
                    "nsh_version" -> (value as? String)?.takeIf(DiagnosticRecord::validVersion)
                    else -> null
                }
                module == "app" && event in setOf("export.summary", "diagnostics.changed") -> when (key) {
                    "detailed_until_ms" -> diagnosticLong(value)?.takeIf { it >= 0 }
                    "detailed_module" -> (value as? String)?.takeIf { it == "all" || it in DiagnosticVocabulary.moduleFilters }
                    else -> if (event == "export.summary") when (key) {
                        in counters -> diagnosticLong(value)?.takeIf { it in 0..1_000_000_000L }
                        "build_number" -> diagnosticLong(value)?.takeIf { it in 1..Long.MAX_VALUE }
                        "nsh_version", "wechat_version", "alipay_version" -> (value as? String)?.takeIf(DiagnosticRecord::validVersion)
                        "device_model" -> (value as? String)?.takeIf(::validModel)
                        else -> null
                    } else null
                }
                else -> null
            }
            result[key] = validated ?: return null
        }
        return result
    }
}

internal fun diagnosticLong(value: Any?): Long? {
    val number = value as? Number ?: return null
    val result = number.toLong()
    return result.takeIf { number.toDouble() == it.toDouble() && number.toDouble().isFinite() }
}

internal data class DiagnosticRecord(
    val timestampMs: Long,
    val sessionId: String,
    val runtime: String,
    val fields: DiagnosticFields,
    val level: String = fields.level(),
    val appVersion: String? = null,
    val osApi: Int? = null,
    val engineId: String? = null,
) {
    fun asMap(): Map<String, Any> = buildMap {
        put("schema_version", 1)
        put("ts_ms", timestampMs)
        put("session_id", sessionId)
        put("runtime", runtime)
        put("level", level)
        put("module", fields.module)
        put("event", fields.event)
        put("outcome", fields.outcome)
        fields.reason?.let { put("reason", it) }
        fields.traceId?.let { put("trace_id", it) }
        fields.durationMs?.let { put("duration_ms", it) }
        fields.count?.let { put("count", it) }
        fields.source?.let { put("source", it) }
        if (fields.details.isNotEmpty()) put("details", fields.details)
        appVersion?.let { put("app_version", it) }
        osApi?.let { put("os_api", it) }
        engineId?.let { put("engine_id", it) }
    }

    fun encode() = JSONObject(asMap()).toString()

    companion object {
        private val recordKeys = DiagnosticFields.keys + setOf("schema_version", "ts_ms", "session_id", "runtime", "level", "app_version", "os_api", "engine_id")
        private val versionPattern = Regex("^[0-9]{1,6}(?:\\.[0-9]{1,6}){1,3}$")
        fun validVersion(value: String) = versionPattern.matches(value)
        fun decode(line: String): DiagnosticRecord? = runCatching {
            if (line.length > 1024) return null
            val objectValue = JSONObject(line)
            val map = objectValue.keys().asSequence().associateWith { key ->
                objectValue.opt(key).takeUnless { it == JSONObject.NULL }
            }
            if (map.keys.any { it !in recordKeys } || diagnosticLong(map["schema_version"]) != 1L) return null
            val fields = DiagnosticFields.fromMap(map.filterKeys { it in DiagnosticFields.keys }) ?: return null
            val timestamp = diagnosticLong(map["ts_ms"])?.takeIf { it >= 0 } ?: return null
            val session = (map["session_id"] as? String)?.takeIf(DiagnosticVocabulary::validTrace) ?: return null
            val runtime = (map["runtime"] as? String)?.takeIf { it in setOf("kotlin", "rust") } ?: return null
            val level = (map["level"] as? String)?.takeIf { it in DiagnosticVocabulary.levels } ?: return null
            val appVersion = (map["app_version"] as? String)?.takeIf(::validVersion)
            if (map["app_version"] != null && appVersion == null) return null
            val osApi = diagnosticLong(map["os_api"])?.takeIf { it in 1..999 }?.toInt()
            if (map["os_api"] != null && osApi == null) return null
            val engineId = (map["engine_id"] as? String)?.takeIf(DiagnosticVocabulary::validTrace)
            if (map["engine_id"] != null && engineId == null) return null
            DiagnosticRecord(timestamp, session, runtime, fields, level, appVersion, osApi, engineId)
        }.getOrNull()
    }
}
