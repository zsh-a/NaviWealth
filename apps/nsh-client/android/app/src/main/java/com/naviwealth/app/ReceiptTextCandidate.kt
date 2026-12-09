package com.naviwealth.app

/** Normalizes complete, explicitly supplied OCR receipts. No field is guessed. */
internal object ReceiptTextCandidate {
    private val fields = setOf(
        "交易类型", "交易状态", "支付时间", "实付金额", "交易单号", "交易订单号", "交易对方", "支付方式",
    )
    private val fieldLine = Regex("^([^:：]+)[:：]\\s*(.*)$")

    fun fromLines(lines: List<Pair<String, Float>>): String? {
        if (lines.size !in 6..32 || lines.any { !it.second.isFinite() || it.second < 0.92f }) return null
        val text = lines.map { it.first.trim() }.filter { it.isNotEmpty() }
        val heading = text.firstOrNull() ?: return null
        if (heading != "微信支付" && heading != "支付宝") return null
        val result = mutableListOf(heading)
        val seen = mutableSetOf<String>()
        var index = 1
        while (index < text.size) {
            val line = text[index++]
            val match = fieldLine.matchEntire(line)
            val key = (match?.groupValues?.get(1) ?: line).trim()
            if (key !in fields || !seen.add(key)) return null
            val value = match?.groupValues?.get(2)?.trim().orEmpty().ifEmpty {
                text.getOrNull(index++) ?: return null
            }
            if (value.isEmpty() || value.length > 256 || value.any { it.isISOControl() }) return null
            if (value in fields || fieldLine.matchEntire(value)?.groupValues?.get(1) in fields) return null
            result += "$key：$value"
        }
        val reference = if (heading == "微信支付") "交易单号" else "交易订单号"
        if (!seen.containsAll(setOf("交易类型", "交易状态", "支付时间", "实付金额", reference))) return null
        return result.joinToString("\n").takeIf { it.length < 4000 }
    }
}
