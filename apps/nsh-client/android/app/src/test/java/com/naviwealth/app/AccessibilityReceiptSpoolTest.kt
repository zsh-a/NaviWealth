package com.naviwealth.app

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class AccessibilityReceiptSpoolTest {
    private val trace = "0123456789abcdef0123456789abcdef"
    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun writesIdempotentlyAndListsPendingFiles() {
        val spool = AccessibilityReceiptSpool(tempFolder.newFolder("spool"))
        val body = "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-12-09 12:10:03\n实付金额：¥38.50\n交易单号：ref-001"
        val first = spool.write("wechat", "ref-001", body, trace)
        val duplicate = spool.write("wechat", "ref-001", body, "ffffffffffffffffffffffffffffffff")
        assertTrue(first is AccessibilityReceiptSpool.WriteResult.Written)
        assertEquals(AccessibilityReceiptSpool.WriteResult.Skipped(AccessibilityReceiptSpool.Failure.DUPLICATE), duplicate)
        val pending = spool.pendingFiles()
        assertEquals(1, pending.size)
        // A later duplicate must not replace the original trace identity.
        assertEquals("NAVI-TRACE/1 $trace\n$body", pending[0].readText(Charsets.UTF_8))
    }

    @Test
    fun rejectsEmptyOrOversizedPayloads() {
        val spool = AccessibilityReceiptSpool(tempFolder.newFolder("spool-bounds"))
        val invalid = AccessibilityReceiptSpool.WriteResult.Skipped(AccessibilityReceiptSpool.Failure.INVALID_RECEIPT)
        assertEquals(invalid, spool.write("wechat", "ref-empty", "", trace))
        assertEquals(invalid, spool.write("wechat", "ref-big", "a".repeat(AccessibilityReceiptSpool.MAX_BYTES + 1), trace))
        assertEquals(invalid, spool.write("wechat", "ref-bad", "receipt", "not-a-trace"))
        assertEquals(0, spool.pendingFiles().size)
    }

    @Test
    fun storageFailureIsDistinctFromDuplicate() {
        val file = tempFolder.newFile("not-a-directory")
        val spool = AccessibilityReceiptSpool(file)
        assertEquals(AccessibilityReceiptSpool.WriteResult.Skipped(AccessibilityReceiptSpool.Failure.STORAGE_FAILED),
            spool.write("wechat", "ref-1", "canonical receipt", trace))
    }

    @Test
    fun headerDoesNotConsumeCanonicalReceiptBudgetAndLegacyFilesRemainDiscoverable() {
        val folder = tempFolder.newFolder("spool-capacity")
        val spool = AccessibilityReceiptSpool(folder)
        val body = "a".repeat(AccessibilityReceiptSpool.MAX_BYTES)
        val written = spool.write("wechat", "ref-max", body, trace)
        assertTrue(written is AccessibilityReceiptSpool.WriteResult.Written)
        val file = (written as AccessibilityReceiptSpool.WriteResult.Written).file
        assertEquals(AccessibilityReceiptSpool.MAX_BYTES.toLong() + 46, file.length())
        val legacy = folder.resolve("legacy.txt").apply { writeText("legacy canonical receipt") }
        assertTrue(legacy in spool.pendingFiles())
    }

    @Test
    fun successfulEvictionReportsExactlyHowManyReceiptsWereRemoved() {
        val folder = tempFolder.newFolder("spool-full")
        repeat(AccessibilityReceiptSpool.MAX_FILES) {
            folder.resolve("legacy-$it.txt").writeText("legacy canonical receipt")
        }
        val spool = AccessibilityReceiptSpool(folder)
        val written = spool.write("alipay", "ref-new", "canonical receipt", trace)
        assertEquals(1, (written as AccessibilityReceiptSpool.WriteResult.Written).evicted)
        assertEquals(AccessibilityReceiptSpool.MAX_FILES, spool.pendingFiles().size)
    }

    @Test
    fun independentSpoolWritersShareTheSameIdempotenceBoundary() {
        val folder = tempFolder.newFolder("shared-spool")
        val worker = Executors.newFixedThreadPool(2)
        val start = CountDownLatch(1)
        try {
            val results = List(2) {
                worker.submit<AccessibilityReceiptSpool.WriteResult> {
                    start.await()
                    AccessibilityReceiptSpool(folder).write("bank-sms", "synthetic", "canonical receipt", trace)
                }
            }
            start.countDown()
            assertEquals(1, results.count { it.get() is AccessibilityReceiptSpool.WriteResult.Written })
            assertEquals(1, AccessibilityReceiptSpool(folder).pendingFiles().size)
        } finally {
            worker.shutdownNow()
        }
    }
}
