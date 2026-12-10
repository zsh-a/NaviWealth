package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PaymentScanScheduleTest {
    @Test
    fun continuousContentEventsDoNotPostponeTheFirstScanOrExceedTheRateLimit() {
        val schedule = PaymentScanSchedule()
        schedule.offer("alipay", true, 1000)
        for (now in 1010L..1110L step 10) schedule.offer("alipay", false, now)
        assertEquals(1120L, schedule.dueAt)
        assertNull(schedule.take(1119))
        assertTrue(schedule.take(1120)!!.mayRetry)
        for (now in 1130L..1460L step 10) schedule.offer("alipay", false, now)
        assertEquals(1470L, schedule.dueAt)
        assertFalse(schedule.take(1470)!!.mayRetry)
        assertNull(schedule.dueAt)
    }

    @Test
    fun retryIsBoundedAndDoesNotPollAfterCompletion() {
        val schedule = PaymentScanSchedule()
        schedule.offer("alipay", true, 1000)
        val first = schedule.take(1120)!!
        schedule.retry(first, 1200)
        assertEquals(1550L, schedule.dueAt)
        val retry = schedule.take(1550)!!
        assertFalse(retry.mayRetry)
        schedule.retry(retry, 1600)
        assertNull(schedule.dueAt)
    }

    @Test
    fun newerEventsAndDisableSupersedeOldRetries() {
        val schedule = PaymentScanSchedule()
        schedule.offer("alipay", true, 1000)
        val first = schedule.take(1120)!!
        schedule.offer("wechat", true, 1200)
        schedule.retry(first, 1210)
        val next = schedule.take(1470)!!
        assertEquals("wechat", next.packageName)
        assertTrue(next.mayRetry)
        schedule.clear()
        schedule.retry(next, 1500)
        assertNull(schedule.dueAt)
    }
}
