package com.naviwealth.app

import java.math.BigDecimal
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.UUID

/** Narrow recognition of completed RMB payment notices, not conversational text. */
internal object PaymentNotificationParser {
    private const val RULE_VERSION = 1
    private val completed = setOf("支付成功", "付款成功", "扣款成功", "自动扣款成功", "免密支付成功", "免密扣款成功", "协议扣款成功", "代扣成功", "协议代扣成功", "自动续费成功", "续费成功", "扣费成功", "自动扣费成功")
    private val blocked = listOf("验证码", "校验码", "密码", "验证身份", "待支付", "待扣款", "即将", "将于", "扣款失败", "支付失败", "付款失败", "续费失败", "退款", "收款", "转账", "充值", "提现", "优惠", "立减", "余额不足", "美元", "港币", "USD", "HKD")
    private const val amount = "[0-9]{1,7}(?:\\.[0-9]{1,2})?"
    private const val money = "(?:[¥￥]\\s*($amount)|(?:人民币\\s*)?($amount)\\s*元)"
    private val amountField = Regex("^(?:实付金额|支付金额|付款金额|扣款金额|扣费金额|续费金额)\\s*[:：]\\s*$money$")
    private val bareMoney = Regex("^$money$")
    private val successMoney = Regex("^(?:${completed.joinToString("|")})[：:，, ]*$money[。.]?$")
    private val paidSentence = Regex("^(?:您|你)?已(?:成功|自动)?(?:支付|付款|扣款|扣费)\\s*$money[。.]?$")
    private val merchantSentence = Regex("^(?:您|你)?已(?:成功)?向(.{1,80}?)(?:支付|付款)\\s*$money[。.]?$")
    private val merchantField = Regex("^(?:商户名称|商户|交易对方|付款商户|扣款商户|扣款项目|商品名称)\\s*[:：]\\s*(.{1,80})$")
    private val dateFormat = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss", Locale.ROOT)

    data class Evidence(val source: String, val reference: String, val text: String)

    sealed class Outcome {
        abstract val details: Map<String, Any>
        data class Captured(val evidence: Evidence, override val details: Map<String, Any>) : Outcome()
        data class Skipped(val reason: String, override val details: Map<String, Any> = emptyMap()) : Outcome()
    }

    fun extract(packageName: String, title: String, body: String, deliveryKey: String, postedAt: Instant): Evidence? =
        (extractOutcome(packageName, title, body, deliveryKey, postedAt, detailed = false) as? Outcome.Captured)?.evidence

    /** Explain rejection using only fixed codes, never source text or matched words. */
    fun extractOutcome(packageName: String, title: String, body: String, deliveryKey: String, postedAt: Instant,
        detailed: Boolean = true): Outcome {
        val (source, heading, referenceField) = when (packageName) {
            PaymentScreenExtractor.PACKAGE_ALIPAY -> Triple("alipay", "支付宝", "交易订单号")
            PaymentScreenExtractor.PACKAGE_WECHAT -> Triple("wechat", "微信支付", "交易单号")
            else -> return Outcome.Skipped("not_allowlisted")
        }
        // Attach only inspected rule decisions. Unreached checks stay absent,
        // while an exhaustive search without a match reports false.
        val details = if (detailed) mutableMapOf<String, Any>("parser" to source, "rule_version" to RULE_VERSION) else null
        fun reject(reason: String) = Outcome.Skipped(reason, details?.toMap().orEmpty())
        if (title.length !in 1..80 || body.length !in 1..512 || deliveryKey.length !in 1..1024) return reject("invalid_fields")
        if (title.any { it.isISOControl() } || body.any { it.isISOControl() && it != '\n' && it != '\r' }) return reject("invalid_fields")
        if (blocked.any { title.contains(it, ignoreCase = true) || body.contains(it, ignoreCase = true) }) return reject("blocked_pattern")
        val headingText = title.trim().removeSuffix("通知").removePrefix("$heading：")
        val completedTitle = headingText in completed
        if (!completedTitle && headingText != heading) return reject("unsupported_title")

        var complete = completedTitle
        if (complete) details?.set("status_marker_found", true)
        var merchant: String? = null
        val amounts = mutableListOf<BigDecimal>()
        for (line in body.lineSequence().map(String::trim).filter(String::isNotEmpty)) {
            if (line.removeSuffix("通知") in completed) {
                complete = true
                details?.set("status_marker_found", true)
                continue
            }
            val success = successMoney.matchEntire(line) ?: paidSentence.matchEntire(line)
            val merchantPayment = merchantSentence.matchEntire(line)
            val field = amountField.matchEntire(line) ?: bareMoney.matchEntire(line)
            if (success != null || field != null || merchantPayment != null) {
                val match = success ?: merchantPayment ?: field ?: return reject("no_amount")
                details?.set("amount_found", true)
                if (success != null || merchantPayment != null) {
                    complete = true
                    details?.set("status_marker_found", true)
                }
                if (merchantPayment != null) {
                    details?.set("merchant_found", true)
                    if (merchant != null) return reject("ambiguous_merchant")
                    merchant = merchantPayment.groupValues[1].trim().takeIf(String::isNotEmpty) ?: return reject("invalid_merchant")
                }
                val value = match.groupValues.drop(if (merchantPayment != null) 2 else 1).firstOrNull(String::isNotEmpty)?.toBigDecimalOrNull() ?: return reject("invalid_amount")
                if (value <= BigDecimal.ZERO || value > BigDecimal("1000000")) return reject("invalid_amount")
                amounts.add(value.setScale(2))
                continue
            }
            val payee = merchantField.matchEntire(line)?.groupValues?.get(1)?.trim() ?: return reject("unsupported_line")
            details?.set("merchant_found", true)
            if (payee.isEmpty()) return reject("invalid_merchant")
            if (merchant != null) return reject("ambiguous_merchant")
            merchant = payee
        }
        details?.set("status_marker_found", complete)
        details?.set("amount_found", amounts.isNotEmpty())
        details?.set("merchant_found", merchant != null)
        if (amounts.isEmpty()) return reject("no_amount")
        val total = amounts.distinct().singleOrNull() ?: return reject("ambiguous_amount")
        if (!complete) return reject("no_completion")
        val reference = "notice-" + UUID.nameUUIDFromBytes(
            "$packageName\n$deliveryKey\n${postedAt.toEpochMilli()}".toByteArray(Charsets.UTF_8),
        ).toString().replace("-", "")
        val lines = mutableListOf(
            heading, "交易类型：商户消费", "交易状态：支付成功",
            "通知时间：${postedAt.atZone(ZoneId.systemDefault()).format(dateFormat)}",
            "实付金额：¥${total.toPlainString()}", "$referenceField：$reference",
        )
        merchant?.let { lines.add("交易对方：$it") }
        return Outcome.Captured(Evidence(source, reference, lines.joinToString("\n")), details?.toMap().orEmpty())
    }
}
