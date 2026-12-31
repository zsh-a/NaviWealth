package com.naviwealth.app

import android.content.Context
import com.longbridge.nsh.NshHostReply
import com.longbridge.nsh.NshView

/** Explicit host API. Incoming Rust data is validated by the same closed vocabulary. */
internal class DiagnosticsBridge(context: Context, nsh: NshView, private val engineId: String) {
    init {
        val recorder = runCatching { Diagnostics.forContext(context) }.getOrNull()
        if (recorder != null) {
            register(nsh, recorder, context.applicationContext)
        } else {
            // A storage or initialization failure in diagnostics must not stop NSH startup.
            nsh.handle("diagnostics.status") { _, reply ->
                reply.resolve(mapOf("available" to false, "detailed_until_ms" to 0, "dropped" to 0, "suppressed" to 0))
            }
            for (name in listOf("diagnostics.record", "diagnostics.setDetailed", "diagnostics.query", "diagnostics.clear", "diagnostics.export")) {
                nsh.handle(name) { _, reply -> reply.reject("diagnostic_storage_unavailable") }
            }
        }
    }

    private fun register(nsh: NshView, recorder: DiagnosticRecorder, context: Context) {
        // Error messages and stacks can contain private app data. Keep only the SDK category.
        nsh.setAppErrorListener { error ->
            Diagnostics.record(context, "app", DiagnosticVocabulary.engineErrorEvent(error.kind),
                "failed", engineId = engineId)
        }
        nsh.handle("diagnostics.status") { _, reply -> reply.resolve(recorder.status()) }
        nsh.handle("diagnostics.record") { args, reply ->
            val fields = (args as? Map<*, *>)?.let(DiagnosticFields::fromMap)
            // Only the native host can report SDK errors or supply export metadata.
            if (fields == null || fields.event == "export.summary" || fields.event in DiagnosticVocabulary.engineErrors ||
                !recorder.record(fields, "rust", engineId)) reply.reject("invalid_diagnostic_event")
            else reply.resolve(true)
        }
        nsh.handle("diagnostics.setDetailed") { args, reply ->
            val map = args as? Map<*, *> ?: emptyMap<String, Any>()
            val enabled = map["enabled"] as? Boolean
            val module = map["module"] as? String
            if (enabled == null || map.keys.any { it !in setOf("enabled", "module") } ||
                (map["module"] != null && module !in DiagnosticVocabulary.moduleFilters)) {
                reply.reject("invalid_diagnostic_filter")
            } else {
                reply.resolve(recorder.setDetailed(enabled, module))
            }
        }
        nsh.handle("diagnostics.query") { args, reply ->
            val map = args as? Map<*, *> ?: emptyMap<String, Any>()
            val module = map["module"] as? String
            val trace = map["trace_id"] as? String
            val level = map["level"] as? String
            val limit = diagnosticLong(map["limit"])
            if (map.keys.any { it !in setOf("module", "trace_id", "level", "limit") } ||
                (map["module"] != null && module !in DiagnosticVocabulary.moduleFilters) ||
                (map["trace_id"] != null && (trace == null || !DiagnosticVocabulary.validTrace(trace))) ||
                (map["level"] != null && level !in DiagnosticVocabulary.levels) ||
                (map["limit"] != null && limit == null)) {
                reply.reject("invalid_diagnostic_filter")
            } else {
                execute(recorder, reply) { recorder.query(module, trace, level, (limit ?: 100L).coerceIn(1L, 200L).toInt()) }
            }
        }
        nsh.handle("diagnostics.clear") { _, reply -> execute(recorder, reply, recorder::clear) }
        nsh.handle("diagnostics.export") { _, reply -> execute(recorder, reply) { mapOf("path" to recorder.export(context).absolutePath) } }
    }

    private fun execute(recorder: DiagnosticRecorder, reply: NshHostReply, block: () -> Any) {
        if (!recorder.command {
            try {
                reply.resolve(block())
            } catch (_: Exception) {
                reply.reject("diagnostic_storage_unavailable")
            }
        }) reply.reject("diagnostics_busy")
    }
}
