package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneOffset
import java.time.ZonedDateTime

class PaymentScreenExtractorTest {
    private val fixedNow = ZonedDateTime.of(2026, 12, 9, 12, 34, 56, 0, ZoneOffset.ofHours(8))

    @Test
    fun extractsWeChatBillDetailWithExactReference() {
        val nodes = listOf(
            "账单详情",
            "星巴克咖啡",
            "-38.50",
            "当前状态", "支付成功",
            "商品", "拿铁咖啡",
            "支付时间", "2026-12-09 12:10:03",
            "支付方式", "零钱",
            "交易单号", "4200002481202612091234567890",
        )
        val extracted = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, nodes, fixedNow)
        assertNotNull(extracted)
        assertEquals("wechat", extracted!!.source)
        assertEquals(3850L, extracted.amountMinor)
        assertEquals("¥38.50", extracted.amountText)
        assertEquals("星巴克咖啡", extracted.payee)
        assertEquals("4200002481202612091234567890", extracted.reference)
        assertEquals(
            "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-12-09 12:10:03\n实付金额：¥38.50\n交易单号：4200002481202612091234567890\n交易对方：星巴克咖啡\n支付方式：零钱",
            extracted.canonicalText,
        )
    }

    @Test
    fun extractsAlipayBillDetailWithInlineFields() {
        val nodes = listOf(
            "账单详情",
            "瑞幸咖啡",
            "-15.90",
            "交易状态：交易成功",
            "付款方式：花呗",
            "创建时间：2026/12/09 09:15:20",
            "订单号：202612092200141234567890",
        )
        val extracted = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow)
        assertNotNull(extracted)
        assertEquals("alipay", extracted!!.source)
        assertEquals(1590L, extracted.amountMinor)
        assertEquals("瑞幸咖啡", extracted.payee)
        assertEquals("202612092200141234567890", extracted.reference)
        assertTrue(extracted.canonicalText.startsWith("支付宝\n交易类型：商户消费\n交易状态：交易成功\n支付时间：2026-12-09 09:15:20\n实付金额：¥15.90\n交易订单号：202612092200141234567890"))
    }

    @Test
    fun extractsWeChatPaymentSuccessWithSplitCurrencySymbolAndObservationRef() {
        val nodes = listOf(
            "支付成功",
            "麦当劳",
            "￥",
            "42.50",
            "支付方式：招商银行信用卡(1234)",
            "立减1.00元",
            "完成",
        )
        val first = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, nodes, fixedNow)
        val second = PaymentScreenExtractor.extract(
            PaymentScreenExtractor.PACKAGE_WECHAT,
            nodes,
            fixedNow.plusSeconds(20),
        )
        assertNotNull(first)
        assertNotNull(second)
        assertEquals(4250L, first!!.amountMinor)
        assertEquals("麦当劳", first.payee)
        assertTrue(first.reference.startsWith("auto-wx-result-"))
        // The finance queue owns the short dedup window, not this reference.
        assertNotEquals(first.reference, second!!.reference)
        assertTrue(first.canonicalText.contains("实付金额：¥42.50"))
        assertTrue(first.canonicalText.contains("交易对方：麦当劳"))
        assertTrue(first.canonicalText.contains("支付方式：招商银行信用卡(1234)"))
    }

    @Test
    fun usesRealOrderNumberWhenVisibleOnPaymentResult() {
        val receipt = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY,
            listOf("支付成功", "示例商家", "¥28.00", "订单号：202612091234567890", "完成"), fixedNow)!!
        assertEquals("202612091234567890", receipt.reference)
    }

    @Test
    fun extractsAlipayPaymentSuccessWithYuanSuffix() {
        val nodes = listOf(
            "付款成功",
            "28.00元",
            "盒马鲜生",
            "付款方式",
            "余额宝",
            "完成",
        )
        val extracted = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow)
        assertNotNull(extracted)
        assertEquals("alipay", extracted!!.source)
        assertEquals(2800L, extracted.amountMinor)
        assertEquals("盒马鲜生", extracted.payee)
        assertTrue(extracted.canonicalText.contains("交易订单号：auto-ali-result-"))
        assertTrue(extracted.canonicalText.contains("支付方式：余额宝"))
    }

    @Test
    fun extractsCombinedSuccessTextAndLabelledPaidTotals() {
        val cases = listOf(
            listOf("支付宝支付成功 0.04元", "示例商家", "完成"),
            listOf("支付宝支付成功", "实付金额：0.04", "示例商家", "完成"),
            listOf("交易成功", "付款金额", "¥", "0.04", "示例商家", "完成"),
            listOf("支付成功", "实付款0.04元", "订单金额", "¥20.00", "优惠金额", "¥19.96", "完成"),
            listOf("支付成功", "¥0.04", "示例商家", "账单详情", "完成"),
        )
        for (nodes in cases) {
            val receipt = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow)
            assertNotNull(nodes.toString(), receipt)
            assertEquals(nodes.toString(), 4L, receipt!!.amountMinor)
        }
    }

    @Test
    fun wechatActiveScanExpandsResultCardsButNeverAChatMessageAlone() {
        fun scan(vararg labels: String) =
            PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, labels.toList(), fixedNow)
        val summary = "扫码付款成功，￥8.50\n商家：示例茶店\n付款方式：零钱"
        val result = scan(summary, "完成")!!
        assertEquals("示例茶店", result.payee)
        assertEquals(850L, result.amountMinor)
        assertTrue(result.canonicalText.contains("支付方式：零钱"))
        assertEquals(850L, scan("微信支付成功，8.50元", "完成")!!.amountMinor)
        assertNull(scan(summary))
        assertNull(scan("微信", summary, "发送"))
        assertNull(scan("$summary\n退款成功", "完成"))
        assertNull(scan("$summary\n￥9.00", "完成"))
        assertNull(scan("付款成功\n￥9.00\n请输入支付密码", "完成"))
        assertNull(scan("扫码付款\n￥9.00\n示例茶店", "完成"))
    }

    @Test
    fun immediatePaymentDiagnosticsDistinguishMissingAndConflictingEvidence() {
        val cases = listOf(
            "no_success_marker" to listOf("支付宝", "示例商家", "¥12.34"),
            "no_amount" to listOf("支付成功", "示例商家", "完成"),
            "ambiguous_amount" to listOf("支付成功", "¥12.34", "¥20.00", "完成"),
            "ambiguous_amount" to listOf("支付成功", "实付金额：12.34", "实付金额：20.00", "完成"),
            "invalid_amount" to listOf("支付成功", "实付金额：0.00", "订单金额", "¥20.00", "完成"),
            "no_amount" to listOf("支付成功", "优惠券", "¥20.00", "完成"),
            "no_time" to listOf("账单详情", "支付成功", "¥20.00", "完成"),
            "sensitive_screen" to listOf("支付成功", "¥20.00", "请输入支付密码"),
            "no_success_marker" to listOf("交易成功", "¥20.00", "更多"),
        )
        for ((reason, nodes) in cases) {
            assertEquals(nodes.toString(), PaymentScreenExtractor.Outcome.Skipped(reason),
                PaymentScreenExtractor.extractOutcome(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow))
        }
    }

    @Test
    fun diagnosticDetailsDescribeOnlyTheSelectedRuleAndEvaluatedChecks() {
        fun details(nodes: List<String>): Map<String, Any> {
            val decision = PaymentScreenExtractor.Decision()
            val outcome = PaymentScreenExtractor.extractOutcome(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow, decision)
            assertEquals(PaymentScreenExtractor.extractOutcome(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow), outcome)
            return decision.details()
        }

        val resultRule = mapOf("parser" to "alipay.payment_result", "rule_version" to 2)
        assertEquals(resultRule + ("status_marker_found" to false), details(listOf("支付宝", "示例商家", "¥12.34")))
        assertEquals(resultRule + mapOf("status_marker_found" to true, "amount_found" to false),
            details(listOf("支付成功", "示例商家", "完成")))
        assertEquals(resultRule + mapOf("status_marker_found" to true, "amount_found" to true, "merchant_found" to true),
            details(listOf("支付成功", "示例商家", "¥12.34", "完成")))
        assertEquals(resultRule + mapOf("status_marker_found" to true, "amount_found" to true, "merchant_found" to false),
            details(listOf("支付成功", "¥12.34", "完成")))
        assertEquals(mapOf("parser" to "alipay.bill_detail", "rule_version" to 2, "status_marker_found" to true),
            details(listOf("账单详情", "支付成功", "¥12.34", "完成")))
        assertEquals(mapOf("parser" to "alipay", "rule_version" to 2),
            details(listOf("支付成功", "¥12.34", "请输入支付密码")))
    }

    @Test
    fun rejectsNonAllowlistedPackagesRefundsIncomeAndOrdinaryScreens() {
        val validNodes = listOf("支付成功", "星巴克", "¥38.50", "完成")
        assertNull(PaymentScreenExtractor.extract("com.example.other", validNodes, fixedNow))

        val refundNodes = listOf(
            "账单详情", "星巴克", "+38.50",
            "当前状态", "已全额退款",
            "支付时间", "2026-12-09 12:10:03",
            "交易单号", "4200002481202612091234567890",
        )
        assertNull(PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, refundNodes, fixedNow))

        val incomeNodes = listOf("收款成功", "张三", "+100.00", "完成")
        assertNull(PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, incomeNodes, fixedNow))

        val chatNodes = listOf("微信", "张三", "昨天买咖啡花了 38.50", "发送")
        assertNull(PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, chatNodes, fixedNow))
    }

    @Test
    fun extractsWeChatBillDetailWithChineseDateAndThousandsSeparator() {
        val nodes = listOf(
            "账单详情",
            "山姆会员商店",
            "-1,234.50",
            "当前状态", "支付成功",
            "支付时间", "2026年12月9日 12:10:03",
            "支付方式", "招商银行信用卡(1234)",
            "交易单号", "4200002481202612099999999999",
        )
        val extracted = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, nodes, fixedNow)
        assertNotNull(extracted)
        assertEquals(123450L, extracted!!.amountMinor)
        assertEquals("¥1234.50", extracted.amountText)
        assertTrue(extracted.canonicalText.contains("支付时间：2026-12-09 12:10:03"))
        assertTrue(extracted.canonicalText.contains("交易单号：4200002481202612099999999999"))
    }

    @Test
    fun extractsAlipayBillDetailWithStandaloneStatusAndCollapsedOrderNumber() {
        val nodes = listOf(
            "账单详情",
            "瑞幸咖啡",
            "-15.90",
            "交易成功",
            "付款方式", "花呗",
            "创建时间", "2026-12-09 09:15:20",
            "更多",
        )
        val first = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow)
        val second = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY, nodes, fixedNow.plusHours(5))
        assertNotNull(first)
        assertNotNull(second)
        assertEquals(1590L, first!!.amountMinor)
        assertEquals("瑞幸咖啡", first.payee)
        assertTrue(first.reference.startsWith("auto-ali-20261209091520-1590-"))
        // Deterministic from exact bill timestamp even when reopened hours later.
        assertEquals(first.reference, second!!.reference)
    }

    @Test
    fun extractsRealAlipayBillDetailWithExpensePrefixAndRejectsIncomePrefix() {
        val expenseNodes = listOf(
            "示例餐厅",
            "支出23.17元",
            "交易成功",
            "支付时间", "2026-12-09 12:13:05", "2026-12-09 12:13:05",
            "付款方式", "招商银行信用卡(8803)",
            "商品说明", "示例餐厅",
            "收款方全称", "示例餐饮服务有限公司",
            "更多",
            "账单详情",
        )
        val extracted = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY, expenseNodes, fixedNow)
        assertNotNull(extracted)
        assertEquals(2317L, extracted!!.amountMinor)
        assertEquals("示例餐厅", extracted.payee)
        assertTrue(extracted.canonicalText.contains("支付时间：2026-12-09 12:13:05"))
        assertTrue(extracted.canonicalText.contains("支付方式：招商银行信用卡(8803)"))

        val incomeNodes = expenseNodes.map { if (it == "支出23.17元") "收入23.17元" else it }
        assertNull(PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_ALIPAY, incomeNodes, fixedNow))
    }

    @Test
    fun extractsRealWeChatOutgoingTransferBillDetail() {
        val nodes = listOf(
            "转账-转给示例好友",
            "-50.00",
            "当前状态", "对方已收钱",
            "转账说明", "微信转账",
            "转账时间", "2026年12月2日 10:16:21",
            "收款时间", "2026年12月2日 10:26:07",
            "支付方式", "招商银行储蓄卡(2721)",
            "转账单号", "1000050001202612020227520926752",
        )
        val extracted = PaymentScreenExtractor.extract(PaymentScreenExtractor.PACKAGE_WECHAT, nodes, fixedNow)
        assertNotNull(extracted)
        assertEquals(5000L, extracted!!.amountMinor)
        assertEquals("转账-转给示例好友", extracted.payee)
        assertEquals("1000050001202612020227520926752", extracted.reference)
        assertTrue(extracted.canonicalText.contains("支付时间：2026-12-02 10:16:21"))
        assertTrue(extracted.canonicalText.contains("支付方式：招商银行储蓄卡(2721)"))
    }
}
