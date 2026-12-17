package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PaymentScanScheduleTest {
    @Test
    fun noticeOnlyNudgesAnIdleRecentWalletAndDoesNotStartPolling() {
        val schedule = PaymentScanSchedule()
        assertNull(schedule.afterNotice("wechat", 1000))
        schedule.offer("wechat", true, 1000)
        assertNull(schedule.afterNotice("wechat", 1010))
        val first = schedule.take(1120)!!
        assertNull(schedule.afterNotice("alipay", 1200))
        val extra = schedule.afterNotice("wechat", 1200)!!
        assertEquals(first.generation, extra.generation)
        assertNull(schedule.take(1469))
        assertEquals(extra, schedule.take(1470))
        assertFalse(schedule.retry(extra, 1500))
        assertNull(schedule.afterNotice("wechat", 11001))
        schedule.clear()
        assertNull(schedule.afterNotice("wechat", 1800))
    }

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

    @Test
    fun coalescedEventsAndSettlingRetryShareOneTrace() {
        var ids = 0
        val schedule = PaymentScanSchedule { "trace-${++ids}" }
        val first = schedule.offer("wechat", true, 1000)!!.request
        assertNull(schedule.offer("wechat", false, 1010))
        val initialScan = schedule.take(1120)!!
        assertEquals(first.traceId, initialScan.traceId)
        assertEquals(1000L, initialScan.queuedAt)
        assertTrue(schedule.retry(first, 1150))
        assertNull(schedule.offer("wechat", false, 1200))
        val retry = schedule.take(1500)!!
        assertEquals(first.traceId, retry.traceId)
        assertEquals(1150L, retry.queuedAt)
        assertFalse(retry.mayRetry)
        val second = schedule.offer("wechat", false, 1510)!!.request
        val next = schedule.offer("alipay", true, 1520)!!
        assertEquals(second.traceId, next.superseded!!.traceId)
        assertEquals("trace-3", next.request.traceId)
        assertEquals(1520L, next.request.queuedAt)
        assertEquals(next.request.traceId, schedule.clear()!!.traceId)
    }
}
