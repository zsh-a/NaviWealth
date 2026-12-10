package com.naviwealth.app

/** Main-thread schedule: one pending check, fixed deadlines and one settling retry. */
internal class PaymentScanSchedule {
    companion object {
        private const val FIRST_DELAY_MS = 120L
        private const val MIN_SCAN_INTERVAL_MS = 350L
        private const val RETRY_DELAY_MS = 350L
    }

    data class Request(val packageName: String, val generation: Long, val mayRetry: Boolean)

    private var pending: Request? = null
    private var generation = 0L
    private var observedPackage: String? = null
    private var nextAllowedAt = 0L
    var dueAt: Long? = null
        private set

    fun offer(packageName: String, windowChanged: Boolean, now: Long) {
        val newWindow = windowChanged || packageName != observedPackage
        if (newWindow) generation++
        observedPackage = packageName
        val previous = pending
        pending = Request(packageName, generation, newWindow ||
            (previous?.generation == generation && previous.mayRetry))
        // Subsequent content events replace the request, not its deadline.
        if (dueAt == null) dueAt = maxOf(now + FIRST_DELAY_MS, nextAllowedAt)
    }

    fun take(now: Long): Request? {
        if (now < (dueAt ?: return null)) return null
        val request = pending ?: return null
        pending = null
        dueAt = null
        nextAllowedAt = now + MIN_SCAN_INTERVAL_MS
        return request
    }

    fun retry(request: Request, now: Long) {
        if (!request.mayRetry || request.generation != generation || pending != null) return
        pending = request.copy(mayRetry = false)
        dueAt = maxOf(now + RETRY_DELAY_MS, nextAllowedAt)
    }

    fun clear() {
        generation++
        pending = null
        dueAt = null
        observedPackage = null
    }
}
