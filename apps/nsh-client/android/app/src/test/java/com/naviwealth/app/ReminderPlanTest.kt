package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDateTime
import java.time.ZoneId

class ReminderPlanTest {
    private val now = LocalDateTime.parse("2026-12-22T21:00")
    private fun notice(rule: String, at: LocalDateTime, snoozed: Boolean = false) =
        ReminderNotice(rule, at, "Title $rule", "Text", "Money", snoozed)

    @Test fun storedPlansRoundTripAndDamageIsEmpty() {
        val plan = ReminderPlan(listOf(notice("a", now)), listOf(ReminderLog("a", now, "shown")))
        assertEquals(plan, ReminderPlan.parse(plan.json()))
        assertEquals(ReminderPlan(), ReminderPlan.parse("{"))
    }

    @Test fun aPhoneThatWasOffSaysEachRuleOnceAndDropsOldOnes() {
        val plan = ReminderPlan(listOf(
            notice("daily", now.minusDays(1).plusMinutes(1)), notice("daily", now),
            notice("old", now.minusDays(3)), notice("later", now.plusMinutes(1)),
        ))
        val (ready, rest) = plan.due(now)
        assertEquals(listOf(notice("daily", now)), ready)
        assertEquals(listOf("later"), rest.notices.map { it.rule })
        assertEquals(listOf("shown", "missed"), rest.log.map { it.action })
    }

    @Test fun replacingAPlanKeepsOnlyLiveSnoozes() {
        val plan = ReminderPlan(listOf(notice("a", now), notice("a", now, true), notice("gone", now, true)))
        val next = plan.replace(listOf(notice("b", now.plusDays(1))), setOf("a", "b"))
        assertEquals(listOf("a" to true, "b" to false), next.notices.map { it.rule to it.snoozed })
    }

    @Test fun actionsSnoozeFinishOrSilenceTheDay() {
        val plan = ReminderPlan(listOf(notice("a", now.plusHours(2)), notice("a", now.plusDays(1))))
        val snoozed = plan.act("a", "snooze", notice("a", now), now)
        assertEquals(now.plusHours(1), snoozed.next()?.at)
        assertEquals(2, snoozed.act("a", "done", null, now).notices.size)
        assertEquals(listOf(now.plusDays(1)), snoozed.act("a", "mute", null, now).notices.map { it.at })
        assertEquals(plan, plan.act("a", "unknown", null, now))
    }

    @Test fun wallTimeFollowsTheZone() {
        val a = notice("a", now)
        assertTrue(a.millis(ZoneId.of("Asia/Shanghai")) < a.millis(ZoneId.of("Europe/London")))
    }
}
