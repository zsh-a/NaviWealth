package com.naviwealth.app

import java.math.BigDecimal
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.UUID

/** Strict, local recognition of complete CNY purchase notices, not a general SMS parser. */
internal object BankSmsParser {
    private data class Bank(val name: String, val sender: String, val labels: List<String> = listOf(name))

    // Start narrowly with the reviewed national service numbers. Alternate
    // ports and message formats need owner-provided, redacted fixture evidence.
    private val banks = listOf(
        Bank("招商银行", "95555"),
        Bank("建设银行", "95533", listOf("建设银行", "中国建设银行")),
        Bank("工商银行", "95588", listOf("工商银行", "中国工商银行")),
        Bank("中国银行", "95566"),
        Bank("农业银行", "95599", listOf("农业银行", "中国农业银行")),
    )
    private val zone = ZoneId.of("Asia/Shanghai")
    private val datePattern = Regex("(?:(\\d{4})年)?(\\d{1,2})月(\\d{1,2})日 ?(\\d{2}):(\\d{2})(?::(\\d{2}))?")
    private val isoDatePattern = Regex("(\\d{4})-(\\d{2})-(\\d{2})[ T](\\d{2}):(\\d{2})(?::(\\d{2}))?")
    private const val date = "(?:(?:[0-9]{4}年)?[0-9]{1,2}月[0-9]{1,2}日 ?|[0-9]{4}-[0-9]{2}-[0-9]{2}[ T])[0-9]{2}:[0-9]{2}(?::[0-9]{2})?"
    private const val amount = "[0-9]{1,12}(?:\\.[0-9]{1,2})?"
    private val tailFirst = Regex("您尾号(?:为)? ?([0-9]{4}) ?的(信用卡|储蓄卡|借记卡)于? ?($date) ?消费(?:成功)?人民币 ?($amount) ?元[。.]?")
    private val cardFirst = Regex("您(?:的)?(信用卡|储蓄卡|借记卡)尾号(?:为)? ?([0-9]{4}) ?于? ?($date) ?消费(?:成功)?人民币 ?($amount) ?元[。.]?")
    private val canonicalDate = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss", Locale.ROOT)

    data class Receipt(val bank: String, val card: String, val tail: String, val at: LocalDateTime, val amount: String) {
        fun canonical(reference: String): String = listOf(
            "银行短信", "银行：$bank", "卡种：$card", "尾号：$tail", "交易类型：消费",
            "交易时间：${at.format(canonicalDate)}", "实付金额：¥$amount", "凭证编号：$reference",
        ).joinToString("\n")
    }

    data class Evidence(val reference: String, val text: String)
    sealed class Outcome {
        data class Captured(val evidence: Evidence) : Outcome()
        data class Skipped(val reason: String) : Outcome()
    }
    private sealed class Parsed {
        data class Complete(val receipt: Receipt) : Parsed()
        data class Skipped(val reason: String) : Parsed()
    }

    fun isSupportedSender(sender: String): Boolean = banks.any { it.sender == sender }

    /** A received SMS may omit the year when its local date unambiguously falls near delivery. */
    fun fromDelivery(sender: String, text: String, messageIdentity: String, receivedAt: Instant): Evidence? =
        (fromDeliveryOutcome(sender, text, messageIdentity, receivedAt) as? Outcome.Captured)?.evidence

    fun fromDeliveryOutcome(sender: String, text: String, messageIdentity: String, receivedAt: Instant): Outcome {
        val parsed = parse(text, sender, receivedAt)
        if (parsed is Parsed.Skipped) return Outcome.Skipped(parsed.reason)
        val receipt = (parsed as Parsed.Complete).receipt
        // The provider has not supplied a transaction reference. Keep a local
        // receipt identity for a repeated delivery, separate from bank records.
        val reference = "sms-" + UUID.nameUUIDFromBytes(
            (messageIdentity + "\n" + receipt.canonical("")).toByteArray(Charsets.UTF_8),
        ).toString().replace("-", "")
        return Outcome.Captured(Evidence(reference, receipt.canonical(reference)))
    }

    /** A chosen share has no trusted delivery date or identity: require a full date. */
    fun fromShare(text: String): String? {
        val receipt = (parse(text, null, null) as? Parsed.Complete)?.receipt ?: return null
        val reference = "sms-" + UUID.randomUUID().toString().replace("-", "")
        return receipt.canonical(reference)
    }

    private fun parse(text: String, sender: String?, receivedAt: Instant?): Parsed {
        if (text.length !in 1..512 || text.any { it.isISOControl() }) return Parsed.Skipped("invalid_fields")
        val notice = text.trim()
        var bankName: String? = null
        var body: String? = null
        signed@ for (bank in banks) {
            if (sender != null && sender != bank.sender) continue
            for (label in bank.labels) {
                for (marker in listOf("【$label】", "〖$label〗")) {
                    val candidate = when {
                        notice.startsWith(marker) -> notice.removePrefix(marker).trim()
                        notice.endsWith(marker) -> notice.removeSuffix(marker).trim()
                        else -> continue
                    }
                    bankName = bank.name
                    body = candidate
                    break@signed
                }
            }
        }
        val content = body ?: return Parsed.Skipped("bank_signature_missing")
        val match = tailFirst.matchEntire(content)
        val fields = if (match != null) {
            listOf(match.groupValues[1], match.groupValues[2], match.groupValues[3], match.groupValues[4])
        } else {
            val other = cardFirst.matchEntire(content) ?: return Parsed.Skipped("unsupported_line")
            listOf(other.groupValues[2], other.groupValues[1], other.groupValues[3], other.groupValues[4])
        }
        val (tail, card, timestamp, price) = fields
        val at = parseDate(timestamp, receivedAt) ?: return Parsed.Skipped("invalid_time")
        val value = price.toBigDecimalOrNull()?.takeIf { it > BigDecimal.ZERO } ?: return Parsed.Skipped("invalid_amount")
        return Parsed.Complete(Receipt(
            bank = bankName ?: return Parsed.Skipped("bank_signature_missing"),
            card = if (card == "信用卡") "信用卡" else "储蓄卡",
            tail = tail,
            at = at,
            amount = value.setScale(2).toPlainString(),
        ))
    }

    private fun parseDate(value: String, receivedAt: Instant?): LocalDateTime? {
        val match = datePattern.matchEntire(value) ?: isoDatePattern.matchEntire(value) ?: return null
        val fields = match.groupValues
        val rawYear = fields[1]
        val month = fields[2]
        val day = fields[3]
        val hour = fields[4]
        val minute = fields[5]
        val seconds = fields[6]
        fun dateIn(year: Int): LocalDateTime? = runCatching {
            LocalDate.of(year, month.toInt(), day.toInt()).atTime(
                hour.toInt(), minute.toInt(), seconds.ifEmpty { "0" }.toInt(),
            )
        }.getOrNull()
        if (rawYear.isNotEmpty()) {
            val at = rawYear.toInt().takeIf { it in 1900..9999 }?.let(::dateIn) ?: return null
            return at.takeIf { receivedAt == null || !it.isAfter(receivedAt.atZone(zone).toLocalDateTime().plusMinutes(5)) }
        }
        val received = receivedAt?.atZone(zone)?.toLocalDateTime() ?: return null
        // Require a unique date within 48h before the receive time; tolerate
        // five minutes of sender/receiver clock skew around a year boundary.
        return listOf(received.year - 1, received.year, received.year + 1)
            .mapNotNull(::dateIn)
            .singleOrNull { !it.isBefore(received.minusDays(2)) && !it.isAfter(received.plusMinutes(5)) }
    }
}
