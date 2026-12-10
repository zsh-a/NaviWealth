package com.naviwealth.app

import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Fictitious fixtures only: these assert the parser grammar, not real bank coverage. */
class BankSmsParserTest {
    private val delivery = Instant.parse("2026-12-10T02:35:00Z")
    private val notice = "【招商银行】您尾号1234的信用卡于12月10日10:30消费人民币88.00元。"

    @Test
    fun completePurchaseBecomesCanonicalEvidenceWithoutRawMessageOrSender() {
        val evidence = requireNotNull(BankSmsParser.fromDelivery("95555", notice, "synthetic-1", delivery))
        assertTrue(evidence.reference.matches(Regex("sms-[0-9a-f]{32}")))
        assertEquals(
            "银行短信\n银行：招商银行\n卡种：信用卡\n尾号：1234\n交易类型：消费\n" +
                "交易时间：2026-12-10 10:30:00\n实付金额：¥88.00\n凭证编号：${evidence.reference}",
            evidence.text,
        )
        assertFalse(evidence.text.contains(notice))
        assertFalse(evidence.text.contains("95555"))
        val spaced = notice.replace("尾号1234的", "尾号 1234 的")
        assertEquals(evidence, BankSmsParser.fromDelivery("95555", spaced, "synthetic-1", delivery))
    }

    @Test
    fun knownSenderAndBrandMustAgree() {
        val fixtures = listOf(
            Triple("95533", "建设银行", "〖建设银行〗您储蓄卡尾号4321于2026年12月10日10:30:42消费人民币4元。"),
            Triple("95588", "工商银行", "【中国工商银行】您的借记卡尾号4321于2026-12-10 10:30消费成功人民币4.5元"),
            Triple("95566", "中国银行", "您尾号4321的信用卡于2026年12月10日10:30消费人民币4.50元。【中国银行】"),
            Triple("95599", "农业银行", "【中国农业银行】您尾号4321的储蓄卡于2026年12月10日10:30消费人民币4.50元。"),
        )
        for ((sender, bank, sample) in fixtures) {
            val result = requireNotNull(BankSmsParser.fromDelivery(sender, sample, "synthetic-2", delivery))
            assertTrue(result.text.contains("银行：$bank\n"))
            assertTrue(result.text.contains("尾号：4321\n"))
            assertNull(BankSmsParser.fromDelivery("95555", sample, "synthetic-2", delivery))
        }
        assertNull(BankSmsParser.fromDelivery("55555", notice, "synthetic-2", delivery))
        assertNull(BankSmsParser.fromDelivery("95555", notice.replace("招商银行", "建设银行"), "synthetic-2", delivery))
    }

    @Test
    fun unsupportedAndSensitiveNoticesFailClosed() {
        val rejected = listOf(
            "【招商银行】动态验证码123456，请勿泄露。",
            "$notice 验证码123456",
            notice.replace("消费", "消费失败"),
            notice.replace("消费", "退款"),
            notice.replace("消费", "还款"),
            notice.replace("消费", "转账"),
            notice.replace("人民币", "美元"),
            notice.replace("88.00", "0.00"),
            notice.replace("88.00", "88.001"),
            notice.replace("12月10日", "2月30日"),
            notice.replace("10:30", "25:30"),
            notice.replace("10:30", ""),
            notice.replace("88.00", ""),
            notice.replace("1234", "123456"),
            "$notice\n一条不同的交易提醒",
            notice.replace("12月10日", "2027年12月10日"),
            notice + "点击网址处理",
        )
        for (text in rejected) assertNull(BankSmsParser.fromDelivery("95555", text, "synthetic-3", delivery))
    }

    @Test
    fun rejectedBankSmsProducesFixedReasonWithoutOriginalContents() {
        fun reason(text: String, expected: String) {
            assertEquals(BankSmsParser.Outcome.Skipped(expected),
                BankSmsParser.fromDeliveryOutcome("95555", text, "synthetic-3", delivery))
            assertNull(BankSmsParser.fromDelivery("95555", text, "synthetic-3", delivery))
        }
        reason(notice.replace("招商银行", "建设银行"), "bank_signature_missing")
        reason("【招商银行】动态验证码123456，请勿泄露。", "unsupported_line")
        reason(notice.replace("10:30", "25:30"), "invalid_time")
        reason(notice.replace("88.00", "0.00"), "invalid_amount")
        reason("$notice\n一条不同的交易提醒", "invalid_fields")
    }

    @Test
    fun resolvesOnlyRecentUnambiguousYearForDelivery() {
        val aroundNewYear = Instant.parse("2026-12-31T16:02:00Z")
        val lastYearNotice = notice.replace("12月10日10:30", "12月31日23:59")
        val evidence = requireNotNull(BankSmsParser.fromDelivery("95555", lastYearNotice, "synthetic-4", aroundNewYear))
        assertTrue(evidence.text.contains("2026-12-31 23:59:00"))
        assertNull(BankSmsParser.fromDelivery("95555", notice, "synthetic-4", aroundNewYear))
    }

    @Test
    fun redeliveriesAreIdempotentButDifferentDeliveryIdentitiesRemainDistinct() {
        val a = requireNotNull(BankSmsParser.fromDelivery("95555", notice, "synthetic-1", delivery))
        val again = requireNotNull(BankSmsParser.fromDelivery("95555", notice, "synthetic-1", delivery))
        val b = requireNotNull(BankSmsParser.fromDelivery("95555", notice, "synthetic-2", delivery))
        assertEquals(a, again)
        assertNotEquals(a.reference, b.reference)
    }

    @Test
    fun manualShareHasNoTrustedDeliveryDateOrIdentity() {
        assertNull(BankSmsParser.fromShare(notice))
        val complete = notice.replace("12月10日", "2026年12月10日")
        val a = BankSmsParser.fromShare(complete)
        val b = BankSmsParser.fromShare(complete)
        assertNotNull(a)
        assertNotNull(b)
        assertNotEquals(a, b)
        assertNull(BankSmsParser.fromShare("ordinary text"))
    }
}
