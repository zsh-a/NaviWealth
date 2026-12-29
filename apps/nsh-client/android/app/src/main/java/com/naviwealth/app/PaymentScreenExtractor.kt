package com.naviwealth.app

import java.math.BigDecimal
import java.security.MessageDigest
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter

/**
 * Pure extractor that turns Android Accessibility text nodes from allowlisted
 * payment apps into canonical receipt text matching
 * `extensions/statement-importers/src/receipt.ts`.
 *
 * Supports:
 * 1. Bill detail screens (exact order reference when visible, or deterministic
 *    bill-timestamp reference when the order number is collapsed).
 * 2. Immediate payment-success screens (order reference when present, otherwise
 *    a local observation reference). Transaction deduplication belongs to the finance queue.
 *
 * Rejects non-allowlisted packages, refunds, income/transfers, unpaid states,
 * and ambiguous screens. Never retains or logs raw screen text.
 */
internal object PaymentScreenExtractor {
    val PACKAGE_WECHAT = PaymentWallet.WECHAT.screenPackage
    val PACKAGE_ALIPAY = PaymentWallet.ALIPAY.screenPackage

    private const val MAX_NODES = 320
    private const val MAX_FIELD_LEN = 256
    private const val MAX_AMOUNT_MINOR = 100_000_000L // 1,000,000.00 CNY
    private val TIME_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss")

    private val INLINE_KV = Regex("^([^:：]{1,20})[:：]\\s*(.*)$")
    private val TIME_FULL = Regex("^(\\d{4})[-/](\\d{1,2})[-/](\\d{1,2})[ T](\\d{2}:\\d{2}:\\d{2})$")
    private val TIME_MINUTE = Regex("^(\\d{4})[-/](\\d{1,2})[-/](\\d{1,2})[ T](\\d{2}:\\d{2})$")
    private val TIME_CN_FULL = Regex("^(\\d{4})年(\\d{1,2})月(\\d{1,2})日\\s*(\\d{2}:\\d{2}:\\d{2})$")
    private val TIME_CN_MINUTE = Regex("^(\\d{4})年(\\d{1,2})月(\\d{1,2})日\\s*(\\d{2}:\\d{2})$")
    private val REF_PATTERN = Regex("^[0-9A-Za-z][0-9A-Za-z_-]{2,127}$")
    private val CURRENCY_AMOUNT = Regex("^-?[¥￥]\\s*(\\d{1,3}(?:,\\d{3})*(?:\\.\\d{1,2})?|\\d+(?:\\.\\d{1,2})?)$")
    private val YUAN_AMOUNT = Regex("^-?(\\d{1,3}(?:,\\d{3})*(?:\\.\\d{1,2})?|\\d+(?:\\.\\d{1,2})?)\\s*元$")
    private val EXPENSE_PREFIX_AMOUNT = Regex("^(?:支出|实付|付款)\\s*[¥￥]?\\s*(\\d{1,3}(?:,\\d{3})*(?:\\.\\d{1,2})?|\\d+(?:\\.\\d{1,2})?)\\s*元?$")
    private val SIGNED_EXPENSE_AMOUNT = Regex("^-(\\d{1,3}(?:,\\d{3})*(?:\\.\\d{1,2})?|\\d+(?:\\.\\d{1,2})?)$")
    private val PLAIN_AMOUNT = Regex("^(\\d{1,3}(?:,\\d{3})*(?:\\.\\d{1,2})?|\\d+(?:\\.\\d{1,2})?)$")
    private val POSITIVE_AMOUNT = Regex("^(?:\\+[¥￥]?|(?:收入|收款|退款)\\s*[¥￥]?)\\s*\\d[\\d,]*(?:\\.\\d{1,2})?元?$")

    private val SUCCESS_STATUSES = setOf("支付成功", "交易成功", "付款成功", "已支付", "已扣款", "对方已收钱")
    private val SUCCESS_MARKERS = setOf("支付成功", "付款成功", "微信支付成功", "支付宝付款成功", "支付宝支付成功")
    private val RESULT_ACTIONS = setOf("完成", "返回商家", "返回商户")
    private val MERGED_SUCCESS = Regex("^(${(SUCCESS_MARKERS + "交易成功").joinToString("|")})\\s*[:：]?\\s*(.+)$")
    private val SCAN_RESULT = Regex("^(?:微信)?(?:扫码支付|扫码付款|支付|付款)成功[，,：: ]*([¥￥]\\s*[0-9.,]+|[0-9.,]+\\s*元)?$")
    private val SENSITIVE_TEXT = setOf("支付密码", "请输入支付密码", "指纹验证", "身份验证", "请输入密码", "请验证身份")

    private val REJECT_EXACT = setOf(
        "已退款", "已全额退款", "退款成功", "部分退款", "退款中", "已退还",
        "已收钱", "收款成功", "收到转账", "已收款", "待支付", "待付款",
        "支付失败", "交易关闭", "已取消", "付款失败", "提现成功", "充值成功",
        "零钱提现", "零钱充值", "已存入零钱",
    )

    private val STATUS_KEYS = setOf("当前状态", "交易状态")
    private val TIME_KEYS = setOf("支付时间", "创建时间", "付款时间", "交易时间", "转账时间")
    private val PAID_AMOUNT_KEYS = setOf("实付金额", "实付款", "实付", "支付金额", "付款金额")
    private val AMOUNT_KEYS = PAID_AMOUNT_KEYS + "金额"
    private val AMOUNT_FIELD = Regex("^(${AMOUNT_KEYS.joinToString("|")})\\s*[:：]?\\s*(.*)$")
    private val NON_PAID_AMOUNT_KEYS = setOf("订单金额", "商品金额", "商品价格", "原价", "优惠金额", "优惠券", "立减", "积分", "红包", "奖励", "抵扣", "折扣")
    private val METHOD_KEYS = setOf("支付方式", "付款方式")
    private val PAYEE_KEYS = setOf("交易对方", "商户全称", "收款方", "收款方全称", "商户名称", "商家名称", "商户", "商家")
    private val GOODS_KEYS = setOf("商品", "商品说明")
    private val WECHAT_REF_KEYS = setOf("交易单号", "转账单号")
    private val ORDER_REF_KEYS = setOf("交易订单号", "订单号", "流水号", "账单编号")

    private val ALL_KNOWN_KEYS = STATUS_KEYS + TIME_KEYS + AMOUNT_KEYS + METHOD_KEYS +
        PAYEE_KEYS + GOODS_KEYS + WECHAT_REF_KEYS + ORDER_REF_KEYS +
        NON_PAID_AMOUNT_KEYS + setOf("交易类型", "商户单号", "商家订单号", "账单分类", "标签和备注", "账单管理", "账单详情", "全部账单", "消费记录", "收支明细")

    private val PROMO_KEYWORDS = listOf("立减", "优惠", "满减", "抵扣", "积分", "红包", "奖励", "抽奖", "返现", "折扣")

    private val CHROME_TEXTS = setOf(
        "支付成功", "付款成功", "交易成功", "微信支付成功", "支付宝付款成功", "支付宝支付成功", "微信支付", "支付宝",
        "完成", "返回", "关闭", "确定", "复制", "账单详情", "全部账单", "查看账单", "查看详情",
        "支付有礼", "摇优惠", "领积分", "去看看", "继续支付", "更多", "常见问题", "对此订单有疑惑",
        "¥", "￥", "-", "元",
    ) + RESULT_ACTIONS

    data class ExtractedReceipt(
        val source: String,
        val heading: String,
        val amountMinor: Long,
        val amountText: String,
        val payee: String?,
        val reference: String,
        val canonicalText: String,
    )

    sealed class Outcome {
        data class Captured(val receipt: ExtractedReceipt) : Outcome()
        data class Skipped(val reason: String) : Outcome()
    }

    /** Report only evaluated checks. No receipt values or raw nodes escape through this path. */
    class Decision {
        private var parser: String? = null
        var statusMarkerFound: Boolean? = null
        var amountFound: Boolean? = null
        var merchantFound: Boolean? = null

        fun select(parser: String) {
            this.parser = parser
            statusMarkerFound = null
            amountFound = null
            merchantFound = null
        }

        fun details(): Map<String, Any> = buildMap {
            parser?.let { put("parser", it) }
            put("rule_version", 2)
            statusMarkerFound?.let { put("status_marker_found", it) }
            amountFound?.let { put("amount_found", it) }
            merchantFound?.let { put("merchant_found", it) }
        }
    }

    fun isAllowlistedPackage(packageName: String?): Boolean =
        PaymentWallet.screen(packageName) != null

    fun extract(
        packageName: String?,
        rawNodes: List<String>,
        now: ZonedDateTime = ZonedDateTime.now(),
    ): ExtractedReceipt? = (extractOutcome(packageName, rawNodes, now) as? Outcome.Captured)?.receipt

    fun extractOutcome(
        packageName: String?,
        rawNodes: List<String>,
        now: ZonedDateTime = ZonedDateTime.now(),
        decision: Decision? = null,
    ): Outcome {
        val wallet = PaymentWallet.screen(packageName) ?: return Outcome.Skipped("not_allowlisted")
        val source = wallet.source
        decision?.select(source)

        if (rawNodes.size > MAX_NODES) return Outcome.Skipped("tree_limit")
        // A WeChat result card can expose its entire summary in one description.
        // Require a separate result action or bill heading before splitting it:
        // a multiline message alone must not become a payment screen.
        val resultCard = source == "wechat" && rawNodes.any { it.trim() in RESULT_ACTIONS || it.trim() == "账单详情" }
        val nodes = rawNodes.asSequence()
            .flatMap { if (resultCard) it.lineSequence() else sequenceOf(it) }
            .map(::cleanNode)
            .filter(String::isNotEmpty)
            .map { line ->
                val result = if (resultCard) SCAN_RESULT.matchEntire(line) else null
                if (result == null) line else "支付成功" + result.groupValues[1]
            }
            .take(MAX_NODES + 1)
            .toList()
        if (nodes.size > MAX_NODES) return Outcome.Skipped("tree_limit")
        if (nodes.size < 3 && !(resultCard && nodes.any { MERGED_SUCCESS.matches(it) })) {
            return Outcome.Skipped("too_few_nodes")
        }
        if (nodes.any { it in REJECT_EXACT }) return Outcome.Skipped("rejected_screen")
        if (nodes.any { it in SENSITIVE_TEXT }) return Outcome.Skipped("sensitive_screen")

        val fields = parseFields(nodes, wallet) ?: return Outcome.Skipped("rejected_screen")
        if (wallet == PaymentWallet.JD) {
            if (nodes.any(JdPayment.blocked::containsMatchIn)) return Outcome.Skipped("rejected_screen")
            // Shopping pages also contain prices, product cards and payment ads.
            // Require a structured receipt field or an explicit paid total.
            if (fields.keys.none { it in METHOD_KEYS || it in PAID_AMOUNT_KEYS || it in ORDER_REF_KEYS }) {
                return Outcome.Skipped("rejected_screen")
            }
            if (METHOD_KEYS.mapNotNull(fields::get).distinct().size > 1 ||
                PAYEE_KEYS.mapNotNull(fields::get).distinct().size > 1
            ) return Outcome.Skipped("rejected_screen")
            if (PAID_AMOUNT_KEYS.mapNotNull(fields::get).map(::parseCurrencyOrPlainMinor).distinct().size > 1) {
                return Outcome.Skipped("ambiguous_amount")
            }
        }

        // If an explicit status field exists, it must indicate completed payment.
        val explicitStatus = firstField(fields, STATUS_KEYS)
        if (explicitStatus != null && explicitStatus !in SUCCESS_STATUSES) {
            decision?.statusMarkerFound = false
            return Outcome.Skipped("non_success_status")
        }

        // Strategy 1: Bill Detail screen (exact timestamp + exact or collapsed reference).
        val billOutcome = extractBillDetail(wallet, nodes, fields, explicitStatus, decision)
        if (billOutcome is Outcome.Captured) return billOutcome

        // A historical detail must retain its real payment time, never fall back to now.
        val billDetail = "账单详情" in nodes &&
            (nodes.first() == "账单详情" || nodes.none { it in RESULT_ACTIONS })
        if (billDetail || TIME_KEYS.any { it in fields }) return billOutcome

        // Strategy 2: Immediate Payment Success screen (seamless capture on pay).
        return extractPaymentSuccess(wallet, nodes, fields, now, decision)
    }

    private fun extractBillDetail(
        wallet: PaymentWallet,
        nodes: List<String>,
        fields: Map<String, String>,
        explicitStatus: String?,
        decision: Decision?,
    ): Outcome {
        decision?.select("${wallet.source}.bill_detail")
        // Alipay bill detail often displays "交易成功" directly under the amount without a "当前状态" label.
        val resolvedStatus = explicitStatus ?: nodes.firstOrNull { it in SUCCESS_STATUSES || wallet == PaymentWallet.JD && it in JdPayment.successTitles }
        decision?.statusMarkerFound = resolvedStatus != null
        if (resolvedStatus == null) return Outcome.Skipped("no_status")

        val rawTime = firstField(fields, TIME_KEYS)
            ?: nodes.firstOrNull { normalizeTimestamp(it) != null }
            ?: return Outcome.Skipped("no_time")
        val timestamp = normalizeTimestamp(rawTime) ?: return Outcome.Skipped("invalid_time")

        val amountMinor = parseAmountFromFields(fields)
            ?: findBillHeaderAmount(nodes)
        decision?.amountFound = amountMinor != null
        if (amountMinor == null) return Outcome.Skipped("no_amount")

        val merchant = if (wallet == PaymentWallet.JD) {
            firstField(fields, PAYEE_KEYS)
        } else {
            firstField(fields, setOf("交易对方", "商户名称", "收款方"))
                ?: findBillHeaderPayee(nodes)
                ?: firstField(fields, PAYEE_KEYS)
                ?: firstField(fields, GOODS_KEYS)
        }
        val payee = sanitizeOptionalField(merchant)
        decision?.merchantFound = payee != null
        val method = sanitizeOptionalField(firstField(fields, METHOD_KEYS))
        val statusText = if (resolvedStatus == "交易成功") "交易成功" else "支付成功"

        val exactRef = orderReference(wallet.source, fields)
        val reference = exactRef ?: run {
            val prefix = wallet.prefix
            val compactTime = timestamp.filter { it.isDigit() }
            val hash = shortHash("$prefix|bill|$compactTime|$amountMinor|${payee.orEmpty()}")
            "auto-$prefix-$compactTime-$amountMinor-$hash"
        }

        val built = buildReceipt(
            wallet = wallet,
            status = statusText,
            timestamp = timestamp,
            amountMinor = amountMinor,
            reference = reference,
            payee = payee,
            method = method,
        ) ?: return Outcome.Skipped("invalid_receipt")
        return Outcome.Captured(built)
    }

    private fun extractPaymentSuccess(
        wallet: PaymentWallet,
        nodes: List<String>,
        fields: Map<String, String>,
        now: ZonedDateTime,
        decision: Decision?,
    ): Outcome {
        decision?.select("${wallet.source}.payment_result")
        val hasResultAction = nodes.any { it in RESULT_ACTIONS }
        val markerIndex = nodes.indices.firstOrNull { index ->
            val node = nodes[index]
            node in SUCCESS_MARKERS || (wallet == PaymentWallet.JD && node in JdPayment.successTitles) ||
                (hasResultAction && node == "交易成功") ||
                mergedSuccessAmount(index, node, hasResultAction) != null
        }
        decision?.statusMarkerFound = markerIndex != null
        if (markerIndex == null) return Outcome.Skipped("no_success_marker")

        if (nodes.any { POSITIVE_AMOUNT.matches(it) }) return Outcome.Skipped("rejected_screen")
        val amounts = findSuccessAmounts(nodes, markerIndex, hasResultAction)
        decision?.amountFound = amounts.any { it.minor != null }
        if (amounts.isEmpty()) return Outcome.Skipped("no_amount")
        if (amounts.any { it.minor == null }) return Outcome.Skipped("invalid_amount")
        val distinct = amounts.mapNotNull { it.minor }.distinct()
        if (distinct.size != 1) return Outcome.Skipped("ambiguous_amount")
        val amountMinor = distinct.single()
        val amountIndex = amounts.first().index

        val payee = sanitizeOptionalField(
            firstField(fields, PAYEE_KEYS) ?: (if (wallet == PaymentWallet.JD) null else findSuccessPayee(nodes, markerIndex, amountIndex)),
        )
        decision?.merchantFound = payee != null
        val method = sanitizeOptionalField(firstField(fields, METHOD_KEYS))

        val timestamp = now.format(TIME_FMT)
        val prefix = wallet.prefix
        val exactRef = orderReference(wallet.source, fields)
        // This ID identifies one observation, not a two-minute payment bucket.
        // A later purchase of the same amount must be able to enter the queue.
        val reference = exactRef ?: "auto-$prefix-result-${now.toEpochSecond()}-$amountMinor"

        val built = buildReceipt(
            wallet = wallet,
            status = "支付成功",
            timestamp = timestamp,
            amountMinor = amountMinor,
            reference = reference,
            payee = payee,
            method = method,
        ) ?: return Outcome.Skipped("invalid_receipt")
        return Outcome.Captured(built)
    }

    private fun buildReceipt(
        wallet: PaymentWallet,
        status: String,
        timestamp: String,
        amountMinor: Long,
        reference: String,
        payee: String?,
        method: String?,
    ): ExtractedReceipt? {
        if (amountMinor <= 0L || amountMinor > MAX_AMOUNT_MINOR) return null
        if (!REF_PATTERN.matches(reference)) return null
        val amountText = formatYuan(amountMinor)
        val canonical = wallet.receipt(status, timestamp, amountText, reference, payee, method, observed = false)
        if (canonical.length >= 4000) return null
        return ExtractedReceipt(
            source = wallet.source,
            heading = wallet.heading,
            amountMinor = amountMinor,
            amountText = "¥$amountText",
            payee = payee,
            reference = reference,
            canonicalText = canonical,
        )
    }

    private fun orderReference(source: String, fields: Map<String, String>): String? =
        firstField(fields, if (source == "wechat") WECHAT_REF_KEYS else ORDER_REF_KEYS)
            ?.replace(" ", "")
            ?.takeIf { REF_PATTERN.matches(it) }

    private fun parseFields(nodes: List<String>, wallet: PaymentWallet): Map<String, String>? {
        val fields = LinkedHashMap<String, String>()
        var i = 0
        while (i < nodes.size) {
            val node = nodes[i++]
            if (wallet == PaymentWallet.JD && node in JdPayment.successTitles && "白条" in node) {
                if (fields.putIfAbsent("支付方式", JdPayment.BAITIAO)?.let { it != JdPayment.BAITIAO } == true) return null
            }
            val inline = INLINE_KV.matchEntire(node)
            val key = inline?.groupValues?.get(1)?.trim() ?: node
            if (key !in ALL_KNOWN_KEYS) continue
            var value = inline?.groupValues?.get(2)?.trim().orEmpty()
            if (value.isEmpty()) {
                val next = nodes.getOrNull(i) ?: continue
                if (next in ALL_KNOWN_KEYS || INLINE_KV.matchEntire(next)?.groupValues?.get(1)?.trim() in ALL_KNOWN_KEYS) continue
                value = next
                i++
            }
            if (key in METHOD_KEYS) value = wallet.funding(value)
            val previous = fields.putIfAbsent(key, value)
            if (previous != null && previous != value && wallet == PaymentWallet.JD &&
                (key in METHOD_KEYS || key in AMOUNT_KEYS || key in PAYEE_KEYS || key in STATUS_KEYS)
            ) return null
        }
        return fields
    }

    private fun firstField(fields: Map<String, String>, keys: Set<String>): String? {
        for (key in keys) {
            val value = fields[key]
            if (!value.isNullOrEmpty()) return value
        }
        return null
    }

    private fun parseAmountFromFields(fields: Map<String, String>): Long? {
        val raw = firstField(fields, AMOUNT_KEYS) ?: return null
        if (POSITIVE_AMOUNT.matches(raw)) return null
        return parseCurrencyOrPlainMinor(raw)
    }

    private fun findBillHeaderAmount(nodes: List<String>): Long? {
        val limit = minOf(nodes.size, 24)
        for (i in 0 until limit) {
            val node = nodes[i]
            if (POSITIVE_AMOUNT.matches(node)) return null
            if (isPromo(node)) continue
            EXPENSE_PREFIX_AMOUNT.matchEntire(node)?.let { return parseDecimalToMinor(it.groupValues[1]) }
            SIGNED_EXPENSE_AMOUNT.matchEntire(node)?.let { return parseDecimalToMinor(it.groupValues[1]) }
            CURRENCY_AMOUNT.matchEntire(node)?.let { return parseDecimalToMinor(it.groupValues[1]) }
            YUAN_AMOUNT.matchEntire(node)?.let { return parseDecimalToMinor(it.groupValues[1]) }
            if ((node == "-" || node == "¥" || node == "￥" || node == "-¥" || node == "-￥") && i + 1 < limit) {
                PLAIN_AMOUNT.matchEntire(nodes[i + 1])?.let { return parseDecimalToMinor(it.groupValues[1]) }
            }
        }
        return null
    }

    private fun findBillHeaderPayee(nodes: List<String>): String? {
        val limit = minOf(nodes.size, 12)
        for (i in 0 until limit) {
            val node = nodes[i]
            if (isCandidatePayee(node)) return node
        }
        return null
    }

    private data class AmountCandidate(val index: Int, val minor: Long?)

    private fun mergedSuccessAmount(index: Int, node: String, hasResultAction: Boolean): AmountCandidate? {
        val match = MERGED_SUCCESS.matchEntire(node) ?: return null
        if (match.groupValues[1] == "交易成功" && !hasResultAction) return null
        val amount = match.groupValues[2]
        if (!CURRENCY_AMOUNT.matches(amount) && !YUAN_AMOUNT.matches(amount)) return null
        return AmountCandidate(index, parseCurrencyOrPlainMinor(amount))
    }

    private fun findSuccessAmounts(nodes: List<String>, markerIndex: Int, hasResultAction: Boolean): List<AmountCandidate> {
        val merged = nodes.mapIndexedNotNull { index, node ->
            mergedSuccessAmount(index, node, hasResultAction)
        }
        val paid = mutableListOf<AmountCandidate>()
        val generic = mutableListOf<AmountCandidate>()
        for ((index, node) in nodes.withIndex()) {
            val field = AMOUNT_FIELD.matchEntire(node) ?: continue
            val key = field.groupValues[1]
            val inline = field.groupValues[2].trim()
            val valueIndex = if (inline.isEmpty()) index + 1 else index
            val value = inline.ifEmpty { nodes.getOrNull(valueIndex).orEmpty() }
            val split = value == "¥" || value == "￥"
            val raw = if (split) value + nodes.getOrNull(valueIndex + 1).orEmpty() else value
            val amount = AmountCandidate(if (split) valueIndex + 1 else valueIndex, parseCurrencyOrPlainMinor(raw))
            if (key in PAID_AMOUNT_KEYS) paid.add(amount) else generic.add(amount)
        }
        if (paid.isNotEmpty()) return paid + merged
        if (generic.isNotEmpty()) return generic + merged

        val amounts = merged.toMutableList()
        val start = maxOf(0, markerIndex - 4)
        val end = minOf(nodes.size, markerIndex + 12)
        for (i in start until end) {
            val node = nodes[i]
            if (isPromo(node)) continue
            val previous = nodes.getOrNull(i - 1)
            if (previous in NON_PAID_AMOUNT_KEYS || (previous in setOf("¥", "￥") && nodes.getOrNull(i - 2) in NON_PAID_AMOUNT_KEYS)) continue
            if (CURRENCY_AMOUNT.matches(node) || YUAN_AMOUNT.matches(node)) {
                amounts.add(AmountCandidate(i, parseCurrencyOrPlainMinor(node)))
            }
            if ((node == "¥" || node == "￥") && i + 1 < end && !isPromo(nodes[i + 1])) {
                PLAIN_AMOUNT.matchEntire(nodes[i + 1])?.let {
                    amounts.add(AmountCandidate(i + 1, parseDecimalToMinor(it.groupValues[1])))
                }
            }
        }
        return amounts
    }

    private fun findSuccessPayee(nodes: List<String>, markerIndex: Int, amountIndex: Int): String? {
        val start = maxOf(0, markerIndex - 2)
        val end = minOf(nodes.size, maxOf(markerIndex, amountIndex) + 5)
        for (i in start until end) {
            if (i == markerIndex || i == amountIndex) continue
            val node = nodes[i]
            if (isCandidatePayee(node)) return node
        }
        return null
    }

    private fun isCandidatePayee(node: String): Boolean {
        if (node.length !in 2..60) return false
        if (node in CHROME_TEXTS || node in ALL_KNOWN_KEYS || node in REJECT_EXACT || AMOUNT_FIELD.matches(node) || MERGED_SUCCESS.matches(node)) return false
        if (isPromo(node)) return false
        if (INLINE_KV.matches(node)) return false
        if (CURRENCY_AMOUNT.matches(node) || YUAN_AMOUNT.matches(node) ||
            EXPENSE_PREFIX_AMOUNT.matches(node) ||
            SIGNED_EXPENSE_AMOUNT.matches(node) || PLAIN_AMOUNT.matches(node) ||
            POSITIVE_AMOUNT.matches(node)
        ) {
            return false
        }
        if (normalizeTimestamp(node) != null) return false
        return true
    }

    private fun isPromo(node: String): Boolean = PROMO_KEYWORDS.any { node.contains(it) }

    private fun parseCurrencyOrPlainMinor(raw: String): Long? {
        EXPENSE_PREFIX_AMOUNT.matchEntire(raw)?.let { return parseDecimalToMinor(it.groupValues[1]) }
        CURRENCY_AMOUNT.matchEntire(raw)?.let { return parseDecimalToMinor(it.groupValues[1]) }
        YUAN_AMOUNT.matchEntire(raw)?.let { return parseDecimalToMinor(it.groupValues[1]) }
        SIGNED_EXPENSE_AMOUNT.matchEntire(raw)?.let { return parseDecimalToMinor(it.groupValues[1]) }
        PLAIN_AMOUNT.matchEntire(raw)?.let { return parseDecimalToMinor(it.groupValues[1]) }
        return null
    }

    private fun parseDecimalToMinor(decimal: String): Long? = try {
        val cleaned = decimal.replace(",", "")
        val minor = BigDecimal(cleaned).movePointRight(2).longValueExact()
        minor.takeIf { it in 1L..MAX_AMOUNT_MINOR }
    } catch (_: Exception) {
        null
    }

    private fun formatYuan(minor: Long): String {
        val major = minor / 100
        val cents = minor % 100
        return "%d.%02d".format(major, cents)
    }

    private fun normalizeTimestamp(raw: String): String? {
        TIME_FULL.matchEntire(raw)?.let { m ->
            return formatDateParts(m.groupValues[1], m.groupValues[2], m.groupValues[3], m.groupValues[4])
        }
        TIME_MINUTE.matchEntire(raw)?.let { m ->
            return formatDateParts(m.groupValues[1], m.groupValues[2], m.groupValues[3], "${m.groupValues[4]}:00")
        }
        TIME_CN_FULL.matchEntire(raw)?.let { m ->
            return formatDateParts(m.groupValues[1], m.groupValues[2], m.groupValues[3], m.groupValues[4])
        }
        TIME_CN_MINUTE.matchEntire(raw)?.let { m ->
            return formatDateParts(m.groupValues[1], m.groupValues[2], m.groupValues[3], "${m.groupValues[4]}:00")
        }
        return null
    }

    private fun formatDateParts(year: String, month: String, day: String, time: String): String? {
        val m = month.toIntOrNull() ?: return null
        val d = day.toIntOrNull() ?: return null
        if (m !in 1..12 || d !in 1..31) return null
        return "%s-%02d-%02d %s".format(year, m, d, time)
    }

    private fun sanitizeOptionalField(value: String?): String? {
        val trimmed = value?.trim().orEmpty()
        if (trimmed.isEmpty() || trimmed.length > MAX_FIELD_LEN) return null
        if (trimmed.any { it.isISOControl() }) return null
        return trimmed
    }

    private fun cleanNode(raw: String): String =
        raw.replace("\u200B", "")
            .replace("\uFEFF", "")
            .replace("\r", " ")
            .replace("\n", " ")
            .trim()

    private fun shortHash(input: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(input.toByteArray(Charsets.UTF_8))
        return digest.take(4).joinToString("") { "%02x".format(it) }
    }
}
