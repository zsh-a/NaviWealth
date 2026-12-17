package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class PaymentNotificationParserTest {
    private val alipay = PaymentScreenExtractor.PACKAGE_ALIPAY
    private val wechat = PaymentScreenExtractor.PACKAGE_WECHAT
    private val time = Instant.parse("2026-12-10T01:00:00Z")

    private fun parse(title: String, body: String, pkg: String = alipay, key: String = "synthetic-delivery") =
        PaymentNotificationParser.extract(pkg, title, body, key, time)

    @Test
    fun rejectionCodesNameOnlyTheFailedGateWithoutContent() {
        fun reject(title: String, body: String, expected: String): Map<String, Any> {
            val outcome = PaymentNotificationParser.extractOutcome(wechat, title, body, "synthetic-delivery", time)
                as PaymentNotificationParser.Outcome.Skipped
            assertEquals(expected, outcome.reason)
            assertNull(parse(title, body, wechat))
            return outcome.details
        }
        val identity = mapOf("parser" to "wechat", "rule_version" to 2)
        assertEquals(identity, reject("示例联系人", "支付成功：¥24.00", "unsupported_title"))
        assertEquals(identity + mapOf("status_marker_found" to false, "amount_found" to true, "merchant_found" to false),
            reject("微信支付", "¥24.00", "no_completion"))
        assertEquals(identity + mapOf("status_marker_found" to true, "amount_found" to false, "merchant_found" to true),
            reject("支付成功", "商户名称：示例商户", "no_amount"))
        reject("支付成功", "¥24.00\n¥25.00", "ambiguous_amount")
        assertEquals(identity + mapOf("status_marker_found" to true, "amount_found" to true),
            reject("支付成功", "¥24.00\n示例额外说明", "unsupported_line"))
        assertEquals(identity, reject("支付成功", "¥24.00\n可享优惠", "blocked_pattern"))
        assertEquals(identity + mapOf("status_marker_found" to true, "amount_found" to true),
            reject("支付成功", "¥0.00", "invalid_amount"))
    }

    @Test
    fun successfulNoticeReportsPresenceWithoutValues() {
        val result = PaymentNotificationParser.extractOutcome(alipay, "扣款成功",
            "¥18.50\n商户名称：示例订阅", "synthetic-delivery", time) as PaymentNotificationParser.Outcome.Captured
        assertEquals(mapOf(
            "parser" to "alipay", "rule_version" to 2, "status_marker_found" to true,
            "amount_found" to true, "merchant_found" to true,
        ), result.details)
        val noMerchant = PaymentNotificationParser.extractOutcome(alipay, "扣款成功", "¥18.50",
            "synthetic-delivery", time) as PaymentNotificationParser.Outcome.Captured
        assertEquals(false, noMerchant.details["merchant_found"])
        val standard = PaymentNotificationParser.extractOutcome(alipay, "扣款成功",
            "¥18.50\n商户名称：示例订阅", "synthetic-delivery", time, detailed = false) as PaymentNotificationParser.Outcome.Captured
        assertEquals(result.evidence, standard.evidence)
        assertTrue(standard.details.isEmpty())
    }

    @Test
    fun completedAutomaticDeductionsAndRenewalsProduceCanonicalNoticeEvidence() {
        for (title in listOf("自动扣款成功", "协议代扣成功通知", "免密支付成功", "扣费成功", "自动续费成功")) {
            val receipt = parse(title, "扣款金额：¥18.50\n商户名称：示例订阅")
            assertNotNull(title, receipt)
            assertEquals("alipay", receipt!!.source)
            assertTrue(receipt.text.startsWith("支付宝\n交易类型：商户消费\n交易状态：支付成功\n通知时间："))
            assertTrue(receipt.text.contains("实付金额：¥18.50"))
            assertTrue(receipt.text.contains("交易对方：示例订阅"))
            assertTrue(receipt.reference.matches(Regex("notice-[0-9a-f]{32}")))
        }
    }

    @Test
    fun supportsProviderHeadingsAndExplicitCompletedAmounts() {
        val receipt = parse("微信支付", "已向示例交通支付2.00元", wechat)!!
        assertEquals("wechat", receipt.source)
        assertTrue(receipt.text.contains("交易单号：notice-"))
        assertTrue(receipt.text.contains("实付金额：¥2.00"))
        assertTrue(receipt.text.contains("交易对方：示例交通"))
        assertNotNull(parse("支付宝", "已自动扣款人民币3.50元"))
        assertNotNull(parse("付款成功", "¥1.00"))
        assertNotNull(parse("支付宝", "支付成功\n实付金额：¥1.00"))
    }

    @Test
    fun rejectsOtherAppsChatsUpcomingChargesFailuresRefundsAndAmbiguousAmounts() {
        assertNull(parse("扣款成功", "¥18.00", "com.example.other"))
        assertNull(parse("微信支付", "¥18.00"))
        val invalid = listOf(
            "支付宝" to "有一条新消息",
            "示例联系人" to "支付成功：¥18.00",
            "支付宝" to "扣款金额：¥18.00",
            "自动续费提醒" to "即将扣款18元",
            "扣款成功" to "验证码：123456\n¥18.00",
            "扣款成功" to "退款金额：¥18.00",
            "付款成功" to "支付失败\n¥18.00",
            "扣款成功" to "¥18.00\n¥19.00",
            "扣款成功" to "¥0.00",
            "扣款成功" to "USD 18.00",
            "扣款成功" to "¥18.001",
            "扣款成功" to "¥18.00\n未经验证的额外内容",
        )
        for ((title, body) in invalid) assertNull("$title: $body", parse(title, body))
    }

    @Test
    fun wechatScanNoticesKeepOnlyConfirmedFieldsAndActualPayment() {
        val body = "支付成功\n支付时间：2026-12-17 18:30:39\n商户名称：示例茶店\n商品说明：热饮\n" +
            "实付金额：￥8.50\n已优惠1.50元\n付款方式：零钱\n点击查看详情"
        val notice = parse("微信支付凭证", body, wechat)!!
        assertTrue(notice.text.contains("实付金额：¥8.50"))
        assertTrue(notice.text.contains("支付方式：零钱"))
        assertTrue(notice.text.contains("交易对方：示例茶店"))
        assertTrue(!notice.text.contains("热饮") && !notice.text.contains("优惠"))
        val compact = parse("微信支付", "支付成功，实付金额：￥8.50，商家：示例茶店，付款方式：零钱。点击查看详情", wechat)
        assertEquals(notice, compact)
        assertNull(parse("微信支付", "支付成功，实付金额：￥8.50，付款金额：￥9.50", wechat))
        assertNotNull(parse("微信支付", "向示例商户付款5元，付款成功\n查看账单", wechat))
        assertNotNull(parse("微信支付", "你已向示例商户付款5元\n收款方：示例商户", wechat))
        assertNull(parse("微信支付凭证", "商户名称：示例茶店\n支付金额：8.50元", wechat))
        for (extra in listOf("退款成功", "支付方式：银行卡", "已取消", "待付款", "收款成功",
            "商户：另一家", "实付金额：9元", "商品说明：已付款8元", "支付失败", "未知字段：¥5")) {
            assertNull(extra, parse("微信支付", "$body\n$extra", wechat))
        }
        assertNull(parse("支付成功", "¥9.00\n优惠金额：1元", wechat))
    }

    @Test
    fun repeatedDeliveryIdentityIsStableButDistinctSameAmountPaymentsStaySeparate() {
        val first = parse("扣款成功", "¥18.00")!!
        assertEquals(first, parse("扣款成功", "¥18.00"))
        assertNotEquals(first.reference, parse("扣款成功", "¥18.00", key = "other-delivery")!!.reference)
        val later = PaymentNotificationParser.extract(alipay, "扣款成功", "¥18.00", "synthetic-delivery", time.plusSeconds(1))!!
        assertNotEquals(first.reference, later.reference)
    }
}
