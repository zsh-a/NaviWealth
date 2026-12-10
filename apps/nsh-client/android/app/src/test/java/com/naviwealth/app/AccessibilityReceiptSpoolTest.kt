package com.naviwealth.app

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class AccessibilityReceiptSpoolTest {
    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun writesIdempotentlyAndListsPendingFiles() {
        val spool = AccessibilityReceiptSpool(tempFolder.newFolder("spool"))
        val body = "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-12-09 12:10:03\n实付金额：¥38.50\n交易单号：ref-001"
        val first = spool.write("wechat", "ref-001", body)
        val duplicate = spool.write("wechat", "ref-001", body)
        assertNotNull(first)
        assertNull(duplicate)
        val pending = spool.pendingFiles()
        assertEquals(1, pending.size)
        assertEquals(body, pending[0].readText(Charsets.UTF_8))
    }

    @Test
    fun rejectsEmptyOrOversizedPayloads() {
        val spool = AccessibilityReceiptSpool(tempFolder.newFolder("spool-bounds"))
        assertNull(spool.write("wechat", "ref-empty", ""))
        assertNull(spool.write("wechat", "ref-big", "a".repeat(AccessibilityReceiptSpool.MAX_BYTES + 1)))
        assertEquals(0, spool.pendingFiles().size)
    }

    @Test
    fun independentSpoolWritersShareTheSameIdempotenceBoundary() {
        val folder = tempFolder.newFolder("shared-spool")
        val worker = Executors.newFixedThreadPool(2)
        val start = CountDownLatch(1)
        try {
            val results = List(2) {
                worker.submit<java.io.File?> {
                    start.await()
                    AccessibilityReceiptSpool(folder).write("bank-sms", "synthetic", "canonical receipt")
                }
            }
            start.countDown()
            assertEquals(1, results.count { it.get() != null })
            assertEquals(1, AccessibilityReceiptSpool(folder).pendingFiles().size)
        } finally {
            worker.shutdownNow()
        }
    }
}
