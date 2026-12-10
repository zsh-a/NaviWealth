package com.naviwealth.app

import android.content.Context
import android.os.SystemClock

/** Fixed diagnostic vocabulary; never passes receipt text or references to the logger. */
internal object PaymentDiagnostics {
    fun source(packageName: String): String? = when (packageName) {
        PaymentScreenExtractor.PACKAGE_WECHAT -> "wechat"
        PaymentScreenExtractor.PACKAGE_ALIPAY -> "alipay"
        else -> null
    }

    fun persist(
        context: Context,
        spool: AccessibilityReceiptSpool,
        source: String,
        reference: String,
        canonicalText: String,
        traceId: String,
    ): AccessibilityReceiptSpool.WriteResult {
        val start = SystemClock.elapsedRealtime()
        val result = spool.write(source, reference, canonicalText, traceId)
        val (outcome, reason, evicted) = when (result) {
            is AccessibilityReceiptSpool.WriteResult.Written -> Triple("success", null, result.evicted)
            is AccessibilityReceiptSpool.WriteResult.Skipped -> Triple(
                if (result.failure == AccessibilityReceiptSpool.Failure.DUPLICATE) "duplicate" else "failed",
                result.failure.code,
                result.evicted,
            )
        }
        if (evicted > 0) {
            Diagnostics.record(context, "payment.spool", "spool.evicted", "success",
                traceId = traceId, count = evicted, source = source)
        }
        Diagnostics.record(context, "payment.spool", "spool.written", outcome, reason,
            traceId = traceId, durationMs = SystemClock.elapsedRealtime() - start, source = source)
        return result
    }
}
