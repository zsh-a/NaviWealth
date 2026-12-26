//! Reminders: owner-confirmed rules checked on the phone, with no model call.
//! The app plans the coming notices; Android only shows what was planned.
use navi_storage::TableSpec;
mod data;
mod rule;
mod schedule;
#[cfg(test)]
mod tests;
mod tools;
pub(crate) mod ui;

pub(crate) use data::Data;
pub(crate) use rule::{Rule, When};
pub(crate) use schedule::{Past, past};
pub(crate) use tools::{prepare, propose, read, schema};

use crate::infrastructure::{
    clock,
    database::{self as db, Store},
    tasks,
};
use jiff::civil::{Date, DateTime};
use nsh_core::prelude::*;
use rule::Value;
use rusqlite::{Connection, OptionalExtension, params};
use schedule::Notice;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::HashSet, time::Duration};

pub(crate) const MAX_ACTIVE: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    On,
    Paused,
    Done,
}
impl State {
    fn name(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Paused => "paused",
            Self::Done => "done",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reminder {
    pub id: String,
    pub rule: Rule,
    pub state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_on: Option<Date>,
    /// Runtime bookkeeping, never part of what the owner confirms.
    #[serde(skip)]
    pub muted_on: Option<Date>,
    #[serde(skip)]
    matched: bool,
}
impl Reminder {
    pub fn new(id: String, rule: Rule) -> Self {
        Self {
            id,
            rule,
            state: State::On,
            resume_on: None,
            muted_on: None,
            matched: false,
        }
    }
    pub(crate) fn snapshot(mut self) -> Self {
        self.muted_on = None;
        self.matched = false;
        self
    }
    pub fn valid(&self) -> bool {
        !self.id.is_empty() && self.id.len() <= 128 && self.rule.check().is_ok()
    }
    /// The parts an owner sees and confirms.
    pub fn same(&self, other: &Self) -> bool {
        (&self.id, &self.rule, self.state, self.resume_on)
            == (&other.id, &other.rule, other.state, other.resume_on)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Event {
    pub at: DateTime,
    pub state: String,
    pub text: String,
}

#[derive(Default, Clone, PartialEq)]
struct Revision(u64);
pub(crate) fn changed() {
    global::<Revision>().update(|v| v.0 += 1);
}

fn bad<E: std::error::Error + Send + Sync + 'static>(error: E) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Reminder> {
    let day = |i| -> rusqlite::Result<Option<Date>> {
        r.get::<_, Option<String>>(i)?
            .map(|d| d.parse().map_err(bad))
            .transpose()
    };
    Ok(Reminder {
        id: r.get(0)?,
        rule: serde_json::from_str(&r.get::<_, String>(1)?).map_err(bad)?,
        state: match r.get::<_, String>(2)?.as_str() {
            "on" => State::On,
            "paused" => State::Paused,
            "done" => State::Done,
            _ => return Err(rusqlite::Error::InvalidQuery),
        },
        resume_on: day(3)?,
        muted_on: day(4)?,
        matched: r.get(5)?,
    })
}
const COLUMNS: &str = "SELECT id,rule,state,resume_on,muted_on,matched FROM reminders";

fn load(c: &Connection) -> rusqlite::Result<Vec<Reminder>> {
    c.prepare(&format!(
        "{COLUMNS} ORDER BY state='done',created_at_ms DESC,id"
    ))?
    .query_map([], row)?
    .collect()
}
pub(crate) fn find(c: &Connection, id: &str) -> rusqlite::Result<Option<Reminder>> {
    c.query_row(&format!("{COLUMNS} WHERE id=?1"), [id], row)
        .optional()
}
/// Saved reminders, newest first, with finished ones last (tracked).
pub(crate) fn all() -> Vec<Reminder> {
    let _ = global::<Revision>().get();
    db::with(load).and_then(Result::ok).unwrap_or_default()
}
fn events(c: &Connection, id: &str, limit: u32) -> rusqlite::Result<Vec<Event>> {
    c.prepare("SELECT at,state,text FROM reminder_events WHERE reminder=?1 AND state<>'planned' ORDER BY at DESC LIMIT ?2")?
        .query_map(params![id, limit], |r| {
            Ok(Event {
                at: r.get::<_, String>(0)?.parse().map_err(bad)?,
                state: r.get(1)?,
                text: r.get(2)?,
            })
        })?
        .collect()
}
pub(crate) fn history(id: &str) -> Vec<Event> {
    db::with(|c| events(c, id, 5))
        .and_then(Result::ok)
        .unwrap_or_default()
}
pub(crate) fn upcoming(id: &str) -> Option<DateTime> {
    let _ = global::<Revision>().get();
    db::with(|c| {
        c.query_row(
            "SELECT MIN(at) FROM reminder_events WHERE reminder=?1 AND state='planned'",
            [id],
            |r| r.get::<_, Option<String>>(0),
        )
    })?
    .ok()??
    .parse()
    .ok()
}

/// Replace what the owner confirmed. An already-true change rule waits for
/// its next change, so saving never rings by itself.
pub(crate) fn put(tx: &Connection, next: &Reminder, data: &Data) -> rusqlite::Result<()> {
    let matched = next.rule.when.time().is_none()
        && next
            .rule
            .condition
            .as_ref()
            .is_some_and(|c| data.holds(c, data.now) == Ok(true));
    tx.execute(
        "INSERT INTO reminders(id,rule,state,resume_on,matched,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(id) DO UPDATE SET rule=excluded.rule,state=excluded.state,
            resume_on=excluded.resume_on,matched=excluded.matched,muted_on=NULL",
        params![
            next.id,
            serde_json::to_string(&next.rule).map_err(bad)?,
            next.state.name(),
            next.resume_on.map(|d| d.to_string()),
            matched,
            clock::now_ms(),
        ],
    )?;
    tx.execute(
        "DELETE FROM reminder_events WHERE reminder=?1 AND state='planned'",
        [&next.id],
    )?;
    Ok(())
}
pub(crate) fn remove(tx: &Connection, id: &str) -> rusqlite::Result<usize> {
    tx.execute("DELETE FROM reminders WHERE id=?1", [id])
}

/// Direct owner controls in the list; the conversation uses confirmed cards.
fn set_state(id: &str, state: State) -> bool {
    let saved = db::with(|c| {
        c.execute(
            "UPDATE reminders SET state=?2,resume_on=NULL WHERE id=?1",
            params![id, state.name()],
        )
    });
    let ok = matches!(saved, Some(Ok(1)));
    if ok {
        changed();
    }
    ok
}

pub(crate) fn rename_account(
    tx: &Connection,
    old: &navi_finance::account::Account,
    new: &navi_finance::account::Account,
) -> rusqlite::Result<()> {
    for mut row in load(tx)? {
        let before = row.rule.clone();
        if let Some(condition) = &mut row.rule.condition {
            condition.values_mut(&mut |value| match value {
                Value::Balance { account } | Value::Repayment { account } if account == old => {
                    *account = new.clone()
                }
                _ => {}
            });
        }
        if row.rule != before {
            tx.execute(
                "UPDATE reminders SET rule=?2 WHERE id=?1",
                params![row.id, serde_json::to_string(&row.rule).map_err(bad)?],
            )?;
        }
    }
    Ok(())
}

pub(crate) fn validate(c: &Connection) -> Result<(), String> {
    let invalid = |_| "Invalid reminder".to_owned();
    for row in load(c).map_err(invalid)? {
        if !row.valid() {
            return Err("Invalid reminder".into());
        }
        events(c, &row.id, u32::MAX).map_err(invalid)?;
    }
    Ok(())
}

pub(crate) const STORE: Store = Store {
    validate,
    ..Store::new(&[
        TableSpec::portable(
            "reminders",
            "id, rule, state, resume_on, muted_on, matched, created_at_ms",
        ),
        TableSpec::portable("reminder_events", "reminder, at, state, text"),
    ])
};

/// A reminder that spoke today and has no answer yet.
#[derive(Clone, PartialEq)]
pub(crate) struct Due {
    pub id: String,
    pub at: DateTime,
    pub rule: Rule,
    pub text: String,
}

/// Today's unanswered reminders, latest first and one per rule (tracked).
pub(crate) fn outstanding() -> Vec<Due> {
    let today = clock::today().0;
    let current = std::cell::OnceCell::new();
    let mut due: Vec<_> = all()
        .into_iter()
        .filter(|r| r.state != State::Paused && r.muted_on != Some(today))
        .filter_map(|r| {
            let last = history(&r.id).into_iter().next()?;
            if last.state != "shown" || last.at.date() != today {
                return None;
            }
            if let Some(condition) = &r.rule.condition {
                let data = current.get_or_init(Data::capture);
                if data.holds(condition, data.now) != Ok(true) {
                    return None;
                }
            }
            Some(Due {
                rule: r.rule,
                id: r.id,
                at: last.at,
                text: last.text,
            })
        })
        .collect();
    due.sort_by_key(|d| std::cmp::Reverse(d.at));
    due
}

/// A tap and its Undo refer to this occurrence only. An older toast must
/// never acknowledge a newer notification or re-open a changed rule.
fn set_completed(due: &Due, completed: bool) -> Result<(), String> {
    use crate::i18n::catalog::copy;
    let (from, to) = if completed {
        ("shown", "done")
    } else {
        ("done", "shown")
    };
    let today = clock::today().0;
    let saved = db::with(|c| {
        let Some(row) = find(c, &due.id)? else {
            return Ok(0);
        };
        if due.at.date() != today
            || row.rule != due.rule
            || row.state == State::Paused
            || row.muted_on == Some(today)
        {
            return Ok(0);
        }
        c.execute(
            "UPDATE reminder_events SET state=?4 WHERE reminder=?1 AND at=?2 AND state=?3
             AND at=(SELECT MAX(at) FROM reminder_events WHERE reminder=?1 AND state<>'planned')",
            params![due.id, due.at.to_string(), from, to],
        )
    });
    match saved {
        Some(Ok(1)) => {
            changed();
            Ok(())
        }
        Some(Ok(_)) => Err(copy("This reminder has changed.", "这条提醒已变更。").into()),
        _ => Err(copy("Could not save", "保存失败").into()),
    }
}

/// One pass over every rule. Returns the plan for Android and whether anything
/// the owner can see moved.
fn check(
    c: &Connection,
    rows: &mut [Reminder],
    data: &Data,
) -> rusqlite::Result<(Vec<Notice>, bool)> {
    let tx = c.unchecked_transaction()?;
    let now = data.now;
    let second = now.date().at(now.hour(), now.minute(), now.second(), 0);
    // Android had the same plan, so a passed notice was shown while we were away.
    let mut spoke: HashSet<String> = tx
        .prepare("SELECT reminder FROM reminder_events WHERE state='planned' AND at<=?1")?
        .query_map([second.to_string()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = tx.execute(
        "UPDATE reminder_events SET state='shown' WHERE state='planned' AND at<=?1",
        [second.to_string()],
    )? > 0;
    let mut urgent = Vec::new();
    for row in rows.iter_mut().filter(|r| r.state != State::Done) {
        let timed = row.rule.when.time().is_some();
        if !timed && let Some(condition) = &row.rule.condition {
            let result = data.holds(condition, now);
            // A resolved condition must not speak later just because it
            // originally crossed during quiet hours.
            if result != Ok(true) {
                moved |= tx.execute(
                    "DELETE FROM reminder_events WHERE reminder=?1 AND state='planned'",
                    [&row.id],
                )? > 0;
            }
            // Missing data does not re-arm a rule.
            if let Ok(matched) = result
                && matched != row.matched
            {
                row.matched = matched;
                tx.execute(
                    "UPDATE reminders SET matched=?2 WHERE id=?1",
                    params![row.id, matched],
                )?;
                if matched && row.awake(now.date()) {
                    let at = schedule::after_quiet(second);
                    let notice = schedule::notice(row, data, now, at);
                    let state = if at > second { "planned" } else { "shown" };
                    tx.execute(
                        "INSERT OR IGNORE INTO reminder_events(reminder,at,state,text) VALUES(?1,?2,?3,?4)",
                        params![row.id, at.to_string(), state, notice.text],
                    )?;
                    if at == second {
                        urgent.push(notice);
                        spoke.insert(row.id.clone());
                    }
                    moved = true;
                }
            }
        }
        let over = row.rule.until.is_some_and(|d| d < now.date())
            || matches!(row.rule.when, When::Once { at } if at <= now)
            || (row.rule.once && spoke.contains(&row.id));
        if over {
            row.state = State::Done;
            tx.execute("UPDATE reminders SET state='done' WHERE id=?1", [&row.id])?;
            moved = true;
        }
    }
    let planned = || -> rusqlite::Result<Vec<(String, String)>> {
        tx.prepare("SELECT reminder,at FROM reminder_events WHERE state='planned' ORDER BY 1,2")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    };
    let before = planned()?;
    let plan = schedule::ahead(rows, data);
    tx.execute(
        "DELETE FROM reminder_events WHERE state='planned' AND reminder IN
            (SELECT id FROM reminders WHERE json_extract(rule,'$.when.kind')<>'change')",
        [],
    )?;
    let mut notices = urgent;
    for row in rows
        .iter()
        .filter(|r| r.rule.when.time().is_none() && r.state != State::Paused)
    {
        let waiting: Vec<(String, String)> = tx
            .prepare("SELECT at,text FROM reminder_events WHERE reminder=?1 AND state='planned'")?
            .query_map([&row.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (at, text) in waiting {
            let at = at.parse().map_err(bad)?;
            notices.push(Notice {
                text,
                ..schedule::notice(row, data, now, at)
            });
        }
    }
    for notice in &plan {
        tx.execute(
            "INSERT OR IGNORE INTO reminder_events(reminder,at,state,text) VALUES(?1,?2,'planned',?3)",
            params![notice.reminder, notice.at.to_string(), notice.text],
        )?;
    }
    notices.extend(plan);
    moved |= planned()? != before;
    tx.commit()?;
    Ok((notices, moved))
}

#[derive(Deserialize)]
struct Answer {
    rule: String,
    at: DateTime,
    action: String,
}

/// What the owner did on a notification while the app was closed.
fn answered(c: &Connection, log: &[Answer]) -> rusqlite::Result<bool> {
    let tx = c.unchecked_transaction()?;
    let mut moved = 0;
    for Answer { rule, at, action } in log {
        let at_text = at.to_string();
        moved += match action.as_str() {
            "missed" => tx.execute(
                "UPDATE reminder_events SET state='missed' WHERE reminder=?1 AND at=?2 AND state='shown'",
                params![rule, at_text],
            )?,
            "done" => tx.execute(
                "UPDATE reminder_events SET state='done' WHERE reminder=?1 AND state='shown' AND at=
                    (SELECT MAX(at) FROM reminder_events WHERE reminder=?1 AND state='shown' AND at<=?2)",
                params![rule, at_text],
            )?,
            "mute" => tx.execute(
                "UPDATE reminders SET muted_on=?2 WHERE id=?1",
                params![rule, at.date().to_string()],
            )?,
            _ => 0,
        };
    }
    tx.commit()?;
    Ok(moved > 0)
}

fn deliver(rows: &[Reminder], notices: Vec<Notice>, data: Option<&Data>) {
    let live: HashSet<&str> = rows
        .iter()
        .filter(|r| {
            r.state != State::Paused
                && r.rule
                    .condition
                    .as_ref()
                    .is_none_or(|c| data.is_some_and(|d| d.holds(c, d.now) == Ok(true)))
        })
        .map(|r| r.id.as_str())
        .collect();
    let plan = json!({
        "live": live,
        "notices": notices.iter().filter(|n| !n.silent).map(|n| json!({
            "rule": n.reminder, "at": n.at.to_string(), "title": n.title,
            "text": n.text, "category": n.category,
        })).collect::<Vec<_>>(),
    })
    .to_string();
    tasks::spawn_app(async move {
        // Only the Android host answers; elsewhere reminders stay in the app.
        let Ok(serde_json::Value::String(log)) = host_call("reminders.sync", json!(plan)).await
        else {
            return;
        };
        let log: Vec<Answer> = serde_json::from_str(&log).unwrap_or_default();
        if !log.is_empty() && matches!(db::with(|c| answered(c, &log)), Some(Ok(true))) {
            changed();
        }
    });
}

/// Check on every committed change, on resume, and when a notice falls due.
fn watch() {
    let idle = std::cell::Cell::new(false);
    effect(move || {
        if lifecycle() != nsh_core::platform::Lifecycle::Active {
            return;
        }
        let mut rows = all();
        if rows.iter().all(|r| r.state == State::Done) {
            // Clear Android's plan once, then cost nothing until a rule exists.
            if !idle.get() {
                idle.set(true);
                untracked(|| deliver(&rows, Vec::new(), None));
            }
            return;
        }
        idle.set(false);
        clock::today();
        let data = Data::capture();
        // Subscribe to the current goal (including its provider, dates and
        // revisions) before entering the non-reactive write transaction.
        for id in rows
            .iter()
            .filter(|r| r.state == State::On)
            .filter_map(|r| r.rule.goal_id())
        {
            data.goal(id);
        }
        let result = untracked(|| db::with(|c| check(c, &mut rows, &data)));
        let Some(Ok((notices, moved))) = result else {
            log::error!("reminders: the check was not saved");
            return;
        };
        if let Some(next) = notices
            .iter()
            .map(|n| n.at)
            .filter(|at| *at > data.now)
            .min()
        {
            let wait = next.duration_since(data.now).as_secs().clamp(0, 86_400) as u64 + 1;
            let timeout = set_timeout(Duration::from_secs(wait), changed);
            cleanup(move || timeout.cancel());
        }
        untracked(|| deliver(&rows, notices, Some(&data)));
        if moved {
            tasks::spawn_app(async { changed() });
        }
    });
}

/// A local confirmation has no conversation receipt. Use the same optimistic
/// checks and only let the scheduler see a committed rule.
fn manual(
    expected: &Option<Reminder>,
    target: &Option<Reminder>,
    undo: bool,
) -> Result<(), String> {
    use crate::i18n::catalog::copy;
    let data = Data::capture();
    if let Some(next) = target {
        if !next.valid() {
            return Err(copy("Check the reminder.", "请检查提醒内容。").into());
        }
        if !undo && next.rule.until.is_some_and(|day| day < data.now.date()) {
            return Err(copy("That date has passed.", "截止日期已过。").into());
        }
    }
    let failure = copy("Could not save reminder", "提醒保存失败");
    db::with(|db| -> Result<(), String> {
        let tx = db.unchecked_transaction().map_err(|_| failure)?;
        apply_change(&tx, expected, target, &data, undo)?;
        tx.commit().map_err(|_| failure.into())
    })
    .ok_or(failure)??;
    changed();
    Ok(())
}

pub(crate) fn apply_change(
    tx: &Connection,
    expected: &Option<Reminder>,
    target: &Option<Reminder>,
    data: &Data,
    undo: bool,
) -> Result<(), String> {
    use crate::features::assistant::copy;
    let failure = || copy("The reminder was not saved.", "提醒没有保存成功。");
    let saved = expected
        .as_ref()
        .or(target.as_ref())
        .map(|r| find(tx, &r.id))
        .transpose()
        .map_err(|_| failure())?
        .flatten();
    let unchanged = match (expected, &saved) {
        (Some(a), Some(b)) => a.same(b) || (undo && a.rule == b.rule),
        (None, None) => true,
        _ => false,
    };
    if !unchanged {
        return Err(copy(
            "This reminder has changed since. Nothing was updated.",
            "这条提醒之后又改过，本次没有修改。",
        ));
    }
    match target {
        Some(row) => {
            if row.state == State::On
                && let Some(id) = row.rule.goal_id()
            {
                if data.goal(id).is_none() {
                    return Err(copy("The goal is not active.", "目标未启用。"));
                }
                if load(tx).map_err(|_| failure())?.iter().any(|other| {
                    other.id != row.id
                        && other.state == State::On
                        && other.rule.goal_id() == Some(id)
                }) {
                    return Err(copy(
                        "This goal already has a reminder.",
                        "这个目标已有提醒。",
                    ));
                }
            }
            if row.state != State::Done
                && expected.as_ref().is_none_or(|old| old.state == State::Done)
                && load(tx)
                    .map_err(|_| failure())?
                    .iter()
                    .filter(|r| r.state != State::Done)
                    .count()
                    >= MAX_ACTIVE
            {
                return Err(copy("Too many active reminders.", "启用的提醒过多。"));
            }
            if let When::Once { at } = row.rule.when
                && at <= data.now
            {
                return Err(copy("That time has passed.", "这个时间已经过了。"));
            }
            put(tx, row, data)
        }
        None => remove(tx, &saved.expect("checked above").id).map(|_| ()),
    }
    .map_err(|_| failure())?;
    Ok(())
}
