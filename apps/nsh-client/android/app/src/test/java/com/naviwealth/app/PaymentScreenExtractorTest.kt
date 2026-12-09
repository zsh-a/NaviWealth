package com.naviwealth.app

import org.junit.Assert.assertEquals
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
    fun extractsWeChatPaymentSuccessWithSplitCurrencySymbolAndStableDedupRef() {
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
        assertTrue(first.reference.startsWith("auto-wx-"))
        // Within the same 2-minute bucket, repeated screen events yield the same reference.
        assertEquals(first.reference, second!!.reference)
        assertTrue(first.canonicalText.contains("实付金额：¥42.50"))
        assertTrue(first.canonicalText.contains("交易对方：麦当劳"))
        assertTrue(first.canonicalText.contains("支付方式：招商银行信用卡(1234)"))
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
        assertTrue(extracted.canonicalText.contains("交易订单号：auto-ali-"))
        assertTrue(extracted.canonicalText.contains("支付方式：余额宝"))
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
}
