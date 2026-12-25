//! When rules speak: the coming notices, and what the same rule would have
//! said before. Both use one evaluator, so a preview cannot disagree with life.
use super::{Reminder, State, data::Data, rule::*};
use jiff::{
    ToSpan,
    civil::{Date, DateTime},
};

/// Without a fresh look at the data, a plan stops speaking after this long.
pub(super) const HORIZON_DAYS: i64 = 60;
const MAX_NOTICES: usize = 400;
/// A change noticed at night waits for the morning. A chosen time never moves.
const QUIET: (i8, i8) = (22, 8);

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Notice {
    pub reminder: String,
    pub at: DateTime,
    pub title: String,
    pub text: String,
    pub category: &'static str,
    pub silent: bool,
}

pub(super) fn notice(row: &Reminder, data: &Data, observed: DateTime, at: DateTime) -> Notice {
    let facts = data.facts(&row.rule, observed);
    Notice {
        reminder: row.id.clone(),
        at,
        title: row.rule.heading(),
        text: if facts.is_empty() {
            row.rule.when.label()
        } else {
            facts
                .into_iter()
                .map(|(label, value)| format!("{label} {value}"))
                .collect::<Vec<_>>()
                .join(" · ")
        },
        category: row.rule.category(),
        silent: row.rule.silent,
    }
}

pub(super) fn after_quiet(at: DateTime) -> DateTime {
    let day = if at.hour() >= QUIET.0 {
        at.date().tomorrow().unwrap_or(at.date())
    } else {
        at.date()
    };
    if at.hour() >= QUIET.0 || at.hour() < QUIET.1 {
        day.at(QUIET.1, 0, 0, 0)
    } else {
        at
    }
}

impl Reminder {
    /// Whether the owner wants to hear from it on `day`.
    pub(super) fn awake(&self, day: Date) -> bool {
        self.rule.until.is_none_or(|end| day <= end)
            && self.muted_on != Some(day)
            && match self.state {
                State::On => true,
                State::Paused => self.resume_on.is_some_and(|from| day >= from),
                State::Done => false,
            }
    }
}

/// Every scheduled moment still ahead, given what is recorded now.
pub(super) fn ahead(rows: &[Reminder], data: &Data) -> Vec<Notice> {
    let mut notices = Vec::new();
    for row in rows.iter().filter(|r| r.state != State::Done) {
        let last = match &row.rule.when {
            When::Once { at } => at.date(),
            _ => data.now.date().saturating_add(HORIZON_DAYS.days()),
        };
        let mut day = match &row.rule.when {
            When::Once { at } => at.date().max(data.now.date()),
            _ => data.now.date(),
        };
        while day <= last {
            if let Some(at) = row.rule.when.on(day)
                && at > data.now
                && row.awake(day)
                && row
                    .rule
                    .condition
                    .as_ref()
                    .is_none_or(|c| data.holds(c, at) == Ok(true))
            {
                notices.push(notice(row, data, at, at));
                if row.rule.once {
                    break;
                }
            }
            let Ok(next) = day.tomorrow() else { break };
            day = next;
        }
    }
    notices.sort_by(|a, b| a.at.cmp(&b.at).then(a.reminder.cmp(&b.reminder)));
    notices.truncate(MAX_NOTICES);
    notices
}

/// How often the rule would have spoken, over days that have records.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Past {
    pub days: i64,
    pub times: usize,
    pub last: Option<Date>,
    pub known: usize,
    /// Checks that lacked data; they neither fire nor count as quiet days.
    pub unknown: usize,
}

pub(crate) fn past(rule: &Rule, data: &Data) -> Option<Past> {
    if rule.goal_id().is_some() {
        return None;
    }
    let condition = rule.condition.as_ref()?;
    let span = match rule.when {
        When::Once { .. } => return None,
        When::Monthly { .. } => 180,
        _ => 30,
    };
    let today = data.now.date();
    let first = today.saturating_sub(span.days()).max(data.since()?);
    let mut result = Past {
        days: i64::from(navi_health::meal::Day(today).days_since(navi_health::meal::Day(first))),
        ..Default::default()
    };
    if result.days == 0 {
        return None;
    }
    let mut before = None;
    let mut day = first;
    while day < today {
        let at = if rule.when.time().is_none() {
            Some(day.at(23, 59, 59, 0))
        } else {
            rule.when.on(day)
        };
        if let Some(at) = at {
            match data.holds(condition, at) {
                Ok(now) => {
                    result.known += 1;
                    // A change speaks on the day it becomes true, not every day after.
                    if now && (rule.when.time().is_some() || before == Some(false)) {
                        result.times += 1;
                        result.last = Some(day);
                    }
                    before = Some(now);
                }
                Err(_) => result.unknown += 1,
            }
        }
        day = day.tomorrow().ok()?;
    }
    Some(result)
}
