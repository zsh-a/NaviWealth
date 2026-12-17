package com.naviwealth.app

import java.math.BigDecimal
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.UUID

/** Narrow recognition of completed RMB payment notices, not conversational text. */
internal object PaymentNotificationParser {
    private const val RULE_VERSION = 2
    private val completed = setOf(
        "支付成功", "付款成功", "扣款成功", "自动扣款成功", "免密支付成功", "免密扣款成功",
        "协议扣款成功", "代扣成功", "协议代扣成功", "自动续费成功", "续费成功", "扣费成功", "自动扣费成功",
    )
    private val blocked = listOf(
        "验证码", "校验码", "密码", "验证身份", "待支付", "待付款", "未支付", "未付款", "支付中", "付款中",
        "已取消", "交易关闭", "待扣款", "即将", "将于", "扣款失败", "支付失败", "付款失败", "续费失败",
        "退款", "收入", "转账", "充值", "提现", "余额不足", "美元", "港币", "USD", "HKD",
    )
    private const val amount = "[0-9]{1,7}(?:\\.[0-9]{1,2})?"
    private const val money = "(?:[¥￥]\\s*($amount)|(?:人民币\\s*)?($amount)\\s*元)"
    private val amountField = Regex("^(?:实付金额|实际支付|实付|支付金额|付款金额|扣款金额|扣费金额|续费金额)\\s*[:：]\\s*$money$")
    private val bareMoney = Regex("^$money$")
    private val successMoney = Regex("^(?:${completed.joinToString("|")})[：:，, ]*$money[。.]?$")
    private val paidSentence = Regex("^(?:您|你)?已(?:成功|自动)?(?:支付|付款|扣款|扣费)\\s*$money[。.]?$")
    private val merchantSentence = Regex("^(?:您|你)?已(?:成功)?向(.{1,80}?)(?:支付|付款)\\s*$money[。.]?$")
    private val merchantField = Regex("^(?:商户名称|商户全称|商户|交易对方|付款商户|扣款商户|收款方|商家名称|商家)\\s*[:：]\\s*(.{1,80})$")
    // Expand only an explicit field boundary. Never split a thousands separator
    // or turn arbitrary chat sentences into payment fields.
    private val fieldBreak = Regex("[，,；;。]\\s*(?=[^，,；;。:：\\s]{2,8}[:：]|(?:点击)?查看(?:账单|详情))")
    private val methodField = Regex("^(?:支付方式|付款方式|扣款方式)\\s*[:：]\\s*([^:：]{1,80})$")
    private val extraMoney = Regex("[¥￥]|\\d\\s*元")
    private val discount = Regex("^(?:已优惠|优惠金额|立减|已立减|优惠)\\s*[:：]?\\s*-?$money$")
    private val timeField = Regex("^(?:支付|付款|交易|扣款)时间\\s*[:：]\\s*[0-9年月日:/ .-]{4,24}$")
    private val footers = setOf("查看详情", "点击查看详情", "查看账单", "点击查看账单", "点击查看账单详情", "查看支付详情")
    private val description = Regex("^(?:商品说明|商品名称|扣款项目)\\s*[:：]\\s*.{1,80}$")
    private val scanSentence = Regex("^(?:您|你)?向(.{1,80}?)付款\\s*$money[，, ]*付款成功[。.]?$")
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
        val lines = body.lineSequence()
            .flatMap { fieldBreak.splitToSequence(it) }
            .map { it.trim().trimEnd('。') }
            .filter(String::isNotEmpty)
            .toList()
        // Only an explicitly labelled payee or discount may use these otherwise
        // ambiguous words. A failure anywhere invalidates the entire notice.
        if (blocked.any { title.contains(it, true) || body.contains(it, true) } ||
            lines.any { ("收款" in it && !it.startsWith("收款方：") && !it.startsWith("收款方:")) ||
                (("优惠" in it || "立减" in it) && !discount.matches(it)) }
        ) return reject("blocked_pattern")
        val headingText = title.trim().removeSuffix("通知").removePrefix("$heading：").removePrefix("$heading:").trim()
        val completedTitle = headingText in completed || headingText == "微信支付成功" && source == "wechat"
        if (!completedTitle && headingText != heading && !(source == "wechat" && headingText == "微信支付凭证")) {
            return reject("unsupported_title")
        }

        var complete = completedTitle
        if (complete) details?.set("status_marker_found", true)
        val merchants = mutableSetOf<String>()
        var method: String? = null
        var hasDiscount = false
        var explicitTotal = false
        val amounts = mutableListOf<BigDecimal>()
        for (line in lines) {
            if (line in footers || timeField.matches(line) || (source == "wechat" && line == "微信支付凭证")) continue
            if (discount.matches(line)) {
                hasDiscount = true
                continue
            }
            if (description.matches(line) && !extraMoney.containsMatchIn(line)) continue
            val paymentMethod = methodField.matchEntire(line)
            if (paymentMethod != null) {
                val value = paymentMethod.groupValues[1].trim()
                if (value.isEmpty() || extraMoney.containsMatchIn(value) || method != null && method != value) {
                    return reject("invalid_fields")
                }
                method = value
                details?.set("method_found", true)
                continue
            }
            if (line.removeSuffix("通知") in completed) {
                complete = true
                details?.set("status_marker_found", true)
                continue
            }
            val merchantPayment = merchantSentence.matchEntire(line) ?: scanSentence.matchEntire(line)
            val merchant = merchantPayment ?: merchantField.matchEntire(line)
            if (merchant != null) {
                val payee = merchant.groupValues[1].trim()
                details?.set("merchant_found", true)
                if (payee.isEmpty() || extraMoney.containsMatchIn(payee)) return reject("invalid_merchant")
                merchants.add(payee)
                if (merchants.size > 1) return reject("ambiguous_merchant")
                if (merchantPayment == null) continue
            }
            val success = merchantPayment ?: successMoney.matchEntire(line) ?: paidSentence.matchEntire(line)
            val labelled = success ?: amountField.matchEntire(line)
            val match = labelled ?: bareMoney.matchEntire(line) ?: return reject("unsupported_line")
            if (labelled != null) explicitTotal = true
            if (success != null) {
                complete = true
                details?.set("status_marker_found", true)
            }
            details?.set("amount_found", true)
            // The final two groups are the two supported CNY amount spellings.
            val value = match.groupValues.takeLast(2).firstOrNull(String::isNotEmpty)?.toBigDecimalOrNull()
                ?: return reject("invalid_amount")
            if (value <= BigDecimal.ZERO || value > BigDecimal("1000000")) return reject("invalid_amount")
            amounts.add(value.setScale(2))
        }
        val merchant = merchants.singleOrNull()
        details?.set("status_marker_found", complete)
        details?.set("amount_found", amounts.isNotEmpty())
        details?.set("merchant_found", merchant != null)
        if (amounts.isEmpty()) return reject("no_amount")
        val total = amounts.distinct().singleOrNull() ?: return reject("ambiguous_amount")
        if (!complete) return reject("no_completion")
        if (hasDiscount && !explicitTotal) return reject("ambiguous_amount")
        val reference = "notice-" + UUID.nameUUIDFromBytes(
            "$packageName\n$deliveryKey\n${postedAt.toEpochMilli()}".toByteArray(Charsets.UTF_8),
        ).toString().replace("-", "")
        val receipt = mutableListOf(
            heading, "交易类型：商户消费", "交易状态：支付成功",
            "通知时间：${postedAt.atZone(ZoneId.systemDefault()).format(dateFormat)}",
            "实付金额：¥${total.toPlainString()}", "$referenceField：$reference",
        )
        merchant?.let { receipt.add("交易对方：$it") }
        method?.let { receipt.add("支付方式：$it") }
        return Outcome.Captured(Evidence(source, reference, receipt.joinToString("\n")), details?.toMap().orEmpty())
    }
}
