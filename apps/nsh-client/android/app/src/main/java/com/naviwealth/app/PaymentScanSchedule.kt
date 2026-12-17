package com.naviwealth.app

import java.util.UUID

/** Main-thread schedule: one pending check, fixed deadlines and one settling retry. */
internal class PaymentScanSchedule(private val newTrace: () -> String = {
    UUID.randomUUID().toString().replace("-", "")
}) {
    companion object {
        private const val FIRST_DELAY_MS = 120L
        private const val MIN_SCAN_INTERVAL_MS = 350L
        private const val RETRY_DELAY_MS = 350L
    }

    data class Request(val packageName: String, val generation: Long, val mayRetry: Boolean, val traceId: String,
        val queuedAt: Long)
    data class Offered(val request: Request, val superseded: Request?)

    private var pending: Request? = null
    private var generation = 0L
    private var observedPackage: String? = null
    private var lastEventAt = 0L
    private var nextAllowedAt = 0L
    var dueAt: Long? = null
        private set

    fun offer(packageName: String, windowChanged: Boolean, now: Long): Offered? {
        lastEventAt = now
        val newWindow = windowChanged || packageName != observedPackage
        if (newWindow) generation++
        observedPackage = packageName
        val previous = pending
        val coalesced = previous?.takeIf { it.generation == generation }
        val request = Request(packageName, generation, newWindow || coalesced?.mayRetry == true,
            coalesced?.traceId ?: newTrace(), coalesced?.queuedAt ?: now)
        pending = request
        // Subsequent content events replace the request, not its deadline.
        if (dueAt == null) dueAt = maxOf(now + FIRST_DELAY_MS, nextAllowedAt)
        return if (coalesced == null) Offered(request, previous) else null
    }

    // A notice can arrive just as the QR scanner switches to the result.
    // Nudge only a recently observed wallet. Never preempt a pending scan,
    // manufacture a window change or extend the activity window with notices.
    fun afterNotice(packageName: String, now: Long): Request? {
        if (observedPackage != packageName || pending != null || now - lastEventAt !in 0..10_000L) return null
        val request = Request(packageName, generation, false, newTrace(), now)
        pending = request
        dueAt = maxOf(now + FIRST_DELAY_MS, nextAllowedAt)
        return request
    }

    fun take(now: Long): Request? {
        if (now < (dueAt ?: return null)) return null
        val request = pending ?: return null
        pending = null
        dueAt = null
        nextAllowedAt = now + MIN_SCAN_INTERVAL_MS
        return request
    }

    fun retry(request: Request, now: Long): Boolean {
        if (!request.mayRetry || request.generation != generation || pending != null) return false
        pending = request.copy(mayRetry = false, queuedAt = now)
        dueAt = maxOf(now + RETRY_DELAY_MS, nextAllowedAt)
        return true
    }

    fun clear(): Request? {
        val previous = pending
        generation++
        pending = null
        dueAt = null
        observedPackage = null
        return previous
    }
}
