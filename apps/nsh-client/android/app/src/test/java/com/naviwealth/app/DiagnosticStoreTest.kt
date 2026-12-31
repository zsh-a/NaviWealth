package com.naviwealth.app

import com.longbridge.nsh.NshAppError
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class DiagnosticStoreTest {
    @get:Rule val temp = TemporaryFolder()
    private val session = DiagnosticVocabulary.newTrace()
    private val trace = DiagnosticVocabulary.newTrace()
    private val now = 2_000_000_000_000L

    private fun record(timestamp: Long = now, fields: DiagnosticFields = DiagnosticFields(
        "payment.notification", "parse.finished", "success", traceId = trace, source = "wechat",
    )) = DiagnosticRecord(timestamp, session, "kotlin", fields, appVersion = "0.31.46", osApi = 35)

    @Test
    fun closedVocabularyRejectsRawInputsAndPreservesSafeEvent() {
        val fields = record().fields
        assertTrue(fields.valid())
        assertFalse(fields.copy(reason = "支付成功 ¥24.00").valid())
        assertFalse(fields.copy(source = "merchant-123").valid())
        assertFalse(fields.copy(module = "private.chat").valid())
        assertFalse(fields.copy(traceId = "user@example.com").valid())
        assertFalse(fields.copy(count = -1).valid())
        assertFalse(fields.copy(durationMs = Long.MAX_VALUE).valid())
        assertNull(DiagnosticFields.fromMap(mapOf("module" to "payment.notification", "event" to "parse.finished",
            "outcome" to "success", "raw_body" to "私人信息")))
        assertNull(DiagnosticFields.fromMap(mapOf("module" to "payment.notification", "event" to "parse.finished",
            "outcome" to "success", "count" to 1.5)))
        assertNull(DiagnosticRecord.decode(record().encode().dropLast(1) + ",\"body\":\"private\"}"))
        assertEquals(record(), DiagnosticRecord.decode(record().encode()))
        assertNotNull(DiagnosticRecord.decode(record().encode()))
    }

    @Test
    fun engineErrorsRetainOnlyCategoryAndEngineIdentityInStandardMode() {
        val expected = mapOf(
            NshAppError.Kind.LOAD to "app.engine_load_failed",
            NshAppError.Kind.UNCAUGHT to "app.engine_uncaught",
            NshAppError.Kind.STOPPED to "app.engine_stopped",
            NshAppError.Kind.HOT_UPDATE to "app.engine_hot_update_failed",
            NshAppError.Kind.ASSET to "app.engine_asset_failed",
        )
        assertEquals(expected.keys, NshAppError.Kind.entries.toSet())
        for ((kind, name) in expected) {
            val fields = DiagnosticFields("app", DiagnosticVocabulary.engineErrorEvent(kind), "failed")
            assertEquals(name, fields.event)
            assertEquals("ERROR", fields.level())
            assertFalse(fields.detailedOnly())
            assertFalse(fields.copy(details = mapOf("message" to "private")).valid())
            assertFalse(fields.copy(details = mapOf("stack" to "private")).valid())
            val event = record(fields = fields).copy(engineId = trace)
            assertEquals(event, DiagnosticRecord.decode(event.encode()))
        }
    }

    @Test
    fun typedDetailsRoundTripWithoutAdmittingPrivatePayloads() {
        val fields = record().fields.copy(details = mapOf("parser" to "wechat", "rule_version" to 1,
            "amount_found" to true, "merchant_found" to false, "collect_duration_ms" to 17L, "text_entries" to 20))
        val event = record(fields = fields).copy(engineId = trace)
        assertEquals(event, DiagnosticRecord.decode(event.encode()))
        assertFalse(fields.copy(details = mapOf("merchant" to "private merchant")).valid())
        assertFalse(fields.copy(details = mapOf("amount_found" to "24.00")).valid())
        assertFalse(fields.copy(details = mapOf("parser" to "arbitrary string")).valid())
        assertFalse(fields.copy(details = mapOf("nodes_visited" to 2.5)).valid())
        assertFalse(fields.copy(details = mapOf("device_model" to "private")).valid())
        assertNull(DiagnosticRecord.decode(event.encode().replace("\"amount_found\":true", "\"raw_body\":\"private\"")))
        assertTrue(DiagnosticFields("payment.ingest", "review.opened", "skipped", "review_busy", traceId = trace).valid())
        assertTrue(DiagnosticFields("payment.ingest", "ledger.committed", "success", traceId = trace).valid())
    }

    @Test
    fun deduplicationLinksOnlyOpaqueTraceAndKnownRule() {
        val match = DiagnosticVocabulary.newTrace()
        val duplicate = DiagnosticFields("payment.ingest", "queue.inserted", "duplicate", "duplicate",
            traceId = trace, source = "alipay", details = mapOf("match_rule" to "recent_amount", "related_trace_id" to match))
        val event = record(fields = duplicate)
        assertEquals(event, DiagnosticRecord.decode(event.encode()))
        assertTrue(duplicate.copy(details = mapOf("match_rule" to "reference", "related_trace_id" to match)).valid())
        assertFalse(duplicate.copy(details = mapOf("match_rule" to "¥28.00")).valid())
        assertFalse(duplicate.copy(details = mapOf("related_trace_id" to "order123")).valid())
        assertFalse(duplicate.copy(event = "parse.finished").valid())
        assertFalse(duplicate.copy(module = "payment.notification").valid())
    }

    @Test
    fun reportSummaryKeepsZeroCountersAndVersionContext() {
        val report = record(fields = DiagnosticFields("app", "export.summary", "success", details = mapOf(
            "dropped" to 0L, "suppressed" to 0L, "callbacks" to 0L, "allowlisted_callbacks" to 0L,
            "disabled_callbacks" to 0L, "detailed_until_ms" to 0L, "build_number" to 100L,
            "nsh_version" to "0.12.0", "wechat_version" to "8.0.66", "device_model" to "Example Phone")))
        val store = DiagnosticStore(temp.newFolder())
        val target = temp.newFile("summary.jsonl")
        store.export(target, now, listOf(report))
        assertTrue(report.fields.valid())
        assertEquals(listOf(report), target.readLines().map(DiagnosticRecord::decode))
    }

    @Test
    fun rotationIsBoundedAndQueryFiltersAcrossFiles() {
        val folder = temp.newFolder()
        val store = DiagnosticStore(folder, maxFileBytes = 800, keptFiles = 3)
        val records = (0L..20L).map { record(now + it) }
        assertEquals(0, store.append(records, now + 20L))
        val files = folder.listFiles().orEmpty()
        assertTrue(files.size <= 3)
        assertTrue(files.all { it.length() <= 800L })
        val all = store.query(now + 30L, "payment", trace, null, 100)
        assertTrue(all.size in 1 until records.size)
        assertEquals(now + 20L, all.first().timestampMs)
        assertEquals(all.sortedByDescending { it.timestampMs }, all)
        assertEquals(2, store.query(now + 30L, "payment.notification", trace, "INFO", 2).size)
        assertTrue(store.query(now, "payment.sms", null, null, 100).isEmpty())
        assertTrue(store.query(now, null, DiagnosticVocabulary.newTrace(), null, 100).isEmpty())
    }

    @Test
    fun expiryAndCorruptionAreNeverExportedAndClearRemovesFiles() {
        val folder = temp.newFolder()
        val store = DiagnosticStore(folder, retentionMs = 1000L)
        val active = record(now)
        store.append(listOf(record(now - 500L), active), now)
        File(folder, "events.jsonl").appendText("{\"body\":\"¥24.00 private\"}\n{truncated")
        val export = temp.newFile("report.jsonl")
        val future = now + 750L
        store.export(export, future)
        assertEquals(listOf(active), export.readLines().mapNotNull(DiagnosticRecord::decode))
        assertFalse(export.readText().contains("private"))
        // A torn last line cannot consume the next complete event.
        val later = record(future)
        store.append(listOf(later), future)
        assertEquals(listOf(later, active), store.query(future, null, null, null, 100))
        store.clear()
        assertTrue(store.query(future, null, null, null, 100).isEmpty())
        assertTrue(folder.listFiles().orEmpty().isEmpty())
    }

    @Test
    fun detailedStagesPreserveTerminalErrorsAndStandardOperationResults() {
        val scan = DiagnosticFields("payment.accessibility", "scan.started", "started", traceId = trace)
        assertTrue(scan.detailedOnly())
        assertEquals("DEBUG", scan.level())
        val skipped = scan.copy(event = "scan.finished", outcome = "skipped", reason = "no_success_marker")
        assertFalse(skipped.detailedOnly())
        assertNotNull(skipped.hotScanKey())
        assertEquals(skipped.hotScanKey(), skipped.copy(traceId = DiagnosticVocabulary.newTrace()).hotScanKey())
        assertNull(skipped.copy(outcome = "success", reason = "captured").hotScanKey())
        assertNull(skipped.copy(outcome = "failed", reason = "parse_failed").hotScanKey())
        assertFalse(scan.copy(module = "payment.notification", event = "event.received").detailedOnly())
        val tool = DiagnosticFields("assistant", "operation.started", "started", "assistant.tool")
        for (stage in DiagnosticVocabulary.assistantStages) {
            assertTrue(tool.copy(reason = stage).valid())
            assertTrue(tool.copy(reason = stage).detailedOnly())
        }
        val timeout = tool.copy(event = "operation.finished", outcome = "failed", reason = "assistant.tool_timeout")
        assertTrue(timeout.valid())
        assertFalse(timeout.detailedOnly())
        assertFalse(tool.copy(event = "operation.finished", outcome = "failed").detailedOnly())
        assertFalse(tool.copy(reason = "assistant.run").detailedOnly())
        val write = DiagnosticFields("ble", "operation.started", "started", "ble.write")
        assertTrue(write.detailedOnly())
        assertFalse(write.copy(outcome = "cancelled").detailedOnly())
    }

    @Test
    fun keyboardAndBluetoothDetailPolicyKeepsTerminalTransportOutcomes() {
        val keyboard = DiagnosticFields("keyboard", "keyboard.sample", "success", "keyboard.height_changes", trace, count = 4)
        assertTrue(keyboard.valid())
        assertTrue(keyboard.detailedOnly())
        val scan = DiagnosticFields("ble", "scan.first_match", "success", traceId = trace, durationMs = 1500)
        assertTrue(scan.valid())
        assertTrue(scan.detailedOnly())
        val finished = scan.copy(event = "scan.finished", reason = "ble.scan_timeout", count = 0)
        assertTrue(finished.valid())
        assertFalse(finished.detailedOnly())
        val rejected = scan.copy(event = "connection.gatt", outcome = "failed", reason = "ble.gatt_failed")
        assertTrue(rejected.valid())
        assertFalse(rejected.detailedOnly())
        assertEquals("ERROR", rejected.level())
        assertTrue(scan.copy(event = "connection.closed", outcome = "cancelled", reason = "ble.app_background", count = 4).valid())
    }
}
