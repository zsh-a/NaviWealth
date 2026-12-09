package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReceiptTextCandidateTest {
    private val receipt = listOf(
        "微信支付", "交易类型：商户消费", "交易状态：支付成功", "支付时间", "2026-12-08 12:10:03",
        "实付金额", "¥38.50", "交易单号：example-001", "交易对方：示例餐厅", "支付方式：零钱",
    )

    @Test fun normalizesSplitLabelAndValueWithoutGuessing() {
        assertEquals(
            "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-12-08 12:10:03\n实付金额：¥38.50\n交易单号：example-001\n交易对方：示例餐厅\n支付方式：零钱",
            ReceiptTextCandidate.fromLines(receipt.map { it to 0.99f }),
        )
    }

    @Test fun rejectsLowConfidenceDuplicatesOrUnexpectedContent() {
        assertNull(ReceiptTextCandidate.fromLines(receipt.map { it to if (it == "¥38.50") 0.5f else 0.99f }))
        assertNull(ReceiptTextCandidate.fromLines((receipt + "实付金额：¥12.00").map { it to 0.99f }))
        assertNull(ReceiptTextCandidate.fromLines((receipt + "其他文字").map { it to 0.99f }))
        assertNull(ReceiptTextCandidate.fromLines(receipt.filterNot { it.startsWith("交易单号") }.map { it to 0.99f }))
    }
}
