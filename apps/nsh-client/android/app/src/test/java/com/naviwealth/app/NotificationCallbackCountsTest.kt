package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Test

class NotificationCallbackCountsTest {
    @Test
    fun countersDistinguishNonPaymentCallbacksDisabledAndEligibleSources() {
        val counts = NotificationCallbackCounts()
        val empty = mapOf("callbacks" to 0, "allowlisted_callbacks" to 0, "disabled_callbacks" to 0)
        assertEquals(empty, counts.snapshot())
        counts.record(false, false)
        counts.record(true, false)
        counts.record(true, true)
        assertEquals(mapOf("callbacks" to 3, "allowlisted_callbacks" to 2, "disabled_callbacks" to 1), counts.snapshot())
        counts.reset()
        assertEquals(empty, counts.snapshot())
    }
}
