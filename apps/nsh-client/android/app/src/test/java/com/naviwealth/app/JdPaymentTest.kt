package com.naviwealth.app

import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class JdPaymentTest {
    private val mall = "com.jingdong.app.mall"
    private val finance = "com.jd.jrapp"

    private fun notice(title: String, text: String, pkg: String = finance) =
        PaymentNotificationParser.extract(pkg, title, text, "delivery", Instant.EPOCH)

    @Test fun bothAppsUseOneWalletButOnlyShoppingScreensAreRead() {
        assertTrue(PaymentScreenExtractor.isAllowlistedPackage(mall))
        assertNull(PaymentWallet.screen(finance))
        val payment = requireNotNull(notice("京东白条消费提醒", "您于12月10日 09:00使用白条消费18.50元，商户：示例店"))
        assertEquals("jd", payment.source)
        assertTrue(payment.text.startsWith("京东支付\n"))
        assertTrue(payment.text.contains("实付金额：¥18.50\n交易订单号：notice-"))
        assertTrue(payment.text.endsWith("交易对方：示例店\n支付方式：京东白条"))
        val spend = requireNotNull(notice("京东白条消费通知", "您已消费18.50元"))
        assertTrue(spend.text.endsWith("支付方式：京东白条"))
        val other = requireNotNull(notice("付款成功", "实付金额：¥18.50，支付方式：银行卡", mall))
        assertEquals(payment.source, other.source)
        assertTrue(other.text.endsWith("支付方式：银行卡"))
        assertNull(notice("京东白条消费提醒", "白条消费18.50元", "com.tencent.mm"))
    }

    @Test fun rejectsRemindersAndConflictingFunding() {
        for (body in listOf("白条还款成功18元", "退款成功18元", "额度提升至18元", "待还18元",
            "每期18元", "白条消费18元，支付方式：银行卡", "白条消费18元，实付金额：19元", "白条消费失败18元")) {
            assertNull(body, notice("京东白条", body))
        }
        assertNull(notice("白条消费提醒", "¥18.00"))
        assertNull(notice("白条账单", "支付成功18元"))
    }

    @Test fun resultUsesActualPaymentAndNeverGuessesMerchantFromProducts() {
        val nodes = listOf("支付成功", "订单金额", "¥200", "实付金额：¥180", "支付方式", "白条(3期免息)", "推荐商品", "订单号：jd123")
        val screen = requireNotNull(PaymentScreenExtractor.extract(mall, nodes))
        assertEquals("jd123", screen.reference)
        assertEquals(18000L, screen.amountMinor)
        assertNull(screen.payee)
        assertTrue(screen.canonicalText.endsWith("支付方式：京东白条"))
        assertNull(PaymentScreenExtractor.extract(mall, nodes + "还款成功"))
        assertNull(PaymentScreenExtractor.extract(mall, nodes + "付款方式：银行卡"))
        assertNull(PaymentScreenExtractor.extract(mall, nodes + "实付金额：¥10"))
        assertNull(PaymentScreenExtractor.extract(mall, listOf("支付成功", "白条优惠", "¥10")))
        val result = requireNotNull(PaymentScreenExtractor.extract(mall, listOf("白条支付成功", "¥18", "完成")))
        assertTrue(result.reference.startsWith("auto-jd-result-"))
        assertTrue(result.canonicalText.endsWith("支付方式：京东白条"))
        assertNull(PaymentScreenExtractor.extract(mall, listOf("白条支付成功", "¥18", "支付方式：银行卡")))
        val detail = requireNotNull(PaymentScreenExtractor.extract(mall,
            listOf("账单详情", "交易成功", "实付：¥18", "支付时间：2026-12-10 09:00:00", "商户：示例店", "付款方式：白条")))
        assertEquals("示例店", detail.payee)
        assertTrue(detail.reference.startsWith("auto-jd-"))
    }
}
