use super::{Goal, Kind, Native, Plan, State};
use crate::{
    extension_host::allocation_targets,
    features::{assistant, finance::ledger, metrics::Metric, settings::preferences},
    infrastructure::{
        clock,
        database::{self as db, Store},
    },
};
use navi_finance::repository;
use navi_storage::TableSpec;
use nsh_core::prelude::*;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const STORE: Store = Store {
    validate,
    ..Store::new(&[TableSpec::portable(
        "personal_goal_versions",
        "goal_id,revision,body",
    )])
};

#[derive(Clone, Default, PartialEq)]
struct Version(u64);

pub(crate) fn changed() {
    global::<Version>().update(|v| v.0 = v.0.wrapping_add(1));
}

fn observe() {
    global::<Version>().with(|_| ());
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    pub before: Option<Goal>,
    pub after: Goal,
}

impl Change {
    pub fn valid(&self) -> bool {
        self.after.valid()
            && self.after.revision > 0
            && match &self.before {
                Some(old) => {
                    old.valid()
                        && old.id == self.after.id
                        && old.revision.checked_add(1) == Some(self.after.revision)
                        && old.plan.spec == self.after.plan.spec
                        && old.plan != self.after.plan
                }
                None => {
                    (self.after.revision == 1 || self.after.plan.native().is_some())
                        && self.after.plan.state == State::Active
                }
            }
    }
}

const BAD: &str = "invalid_goal";
const STALE: &str = "goal_changed";
const STORAGE: &str = "goal_storage";

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Goal> {
    let id: String = row.get(0)?;
    let version: u32 = row.get(1)?;
    let raw: String = row.get(2)?;
    let goal: Goal = serde_json::from_str(&raw).map_err(|_| rusqlite::Error::InvalidQuery)?;
    if goal.id != id || goal.revision != version || version == 0 || !goal.valid() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(goal)
}

fn validate(c: &Connection) -> Result<(), String> {
    let mut q = c
        .prepare(
            "SELECT goal_id,revision,body FROM personal_goal_versions ORDER BY goal_id,revision",
        )
        .map_err(|_| STORAGE)?;
    let mut previous: Option<Goal> = None;
    for row in q.query_map([], read_row).map_err(|_| STORAGE)? {
        let goal = row.map_err(|_| BAD)?;
        if let Some(before) = previous.as_ref().filter(|p| p.id == goal.id) {
            if before.revision.checked_add(1) != Some(goal.revision)
                || before.plan.spec != goal.plan.spec
            {
                return Err(BAD.into());
            }
        } else if goal.revision != 1 {
            return Err(BAD.into());
        }
        previous = Some(goal);
    }
    Ok(())
}

pub(crate) fn history(id: &str) -> Result<Vec<Goal>, String> {
    observe();
    db::with(|c| {
        let mut q = c.prepare_cached(
            "SELECT goal_id,revision,body FROM personal_goal_versions
             WHERE goal_id=?1 ORDER BY revision DESC",
        )?;
        q.query_map([id], read_row)?
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .ok_or(STORAGE)?
    .map_err(|_| STORAGE.into())
}

fn append(c: &Connection, goal: &Goal) -> Result<(), String> {
    if !goal.valid() {
        return Err(BAD.into());
    }
    let body = serde_json::to_string(goal).map_err(|_| BAD)?;
    c.execute(
        "INSERT INTO personal_goal_versions(goal_id,revision,body) VALUES(?1,?2,?3)",
        params![goal.id, goal.revision, body],
    )
    .map_err(|_| STORAGE)?;
    Ok(())
}

/// Record the effective threshold when the original owner edits its setting.
/// Always inside the source transaction; reads continue to use the source.
pub(crate) fn sync_native(
    tx: &Transaction<'_>,
    source: Native,
    before: Option<i64>,
    after: Option<i64>,
) -> Result<(), String> {
    if before == after {
        return Ok(());
    }
    let id = source.id();
    let previous = tx
        .query_row(
            "SELECT goal_id,revision,body FROM personal_goal_versions
         WHERE goal_id=?1 ORDER BY revision DESC LIMIT 1",
            [&id],
            read_row,
        )
        .optional()
        .map_err(|_| STORAGE)?;
    let revision = previous
        .as_ref()
        .map_or(0, |g| g.revision)
        .checked_add(1)
        .ok_or(BAD)?;
    let value = after.or(before).ok_or(BAD)?;
    let mut plan = match previous {
        Some(old) if before.is_some() => old.plan,
        _ => source.plan(value),
    };
    plan.value = value;
    if plan.kind == Kind::Range {
        plan.upper = Some(value);
    }
    if after.is_none() {
        plan.state = State::Archived;
    }
    let today = clock::today();
    if plan.kind == Kind::Reach {
        plan.baseline = plan.initial(today);
        if plan.state == State::Completed && after.is_some() {
            plan.state = State::Active;
        }
    }
    append(
        tx,
        &Goal {
            id,
            revision,
            effective: Some(today),
            plan,
        },
    )
}

fn heads(c: &Connection) -> Result<BTreeMap<String, Goal>, String> {
    let mut q = c
        .prepare_cached(
            "SELECT g.goal_id,g.revision,g.body FROM personal_goal_versions g
        JOIN (SELECT goal_id,max(revision) AS revision FROM personal_goal_versions GROUP BY goal_id)
        USING(goal_id,revision)",
        )
        .map_err(|_| STORAGE)?;
    q.query_map([], read_row)
        .map_err(|_| STORAGE)?
        .map(|row| row.map(|g| (g.id.clone(), g)).map_err(|_| BAD.into()))
        .collect()
}

struct NativeValues {
    budget: Option<i64>,
    energy: Option<f64>,
    weight: Option<f64>,
}

fn project(
    mut stored: BTreeMap<String, Goal>,
    native: NativeValues,
    c: &Connection,
) -> Result<Vec<Goal>, String> {
    let mut configured: Vec<_> = [
        (Native::Budget, native.budget),
        (Native::Energy, native.energy.map(|v| v.round() as i64)),
        (
            Native::Weight,
            native.weight.map(|v| (v * 10.).round() as i64),
        ),
    ]
    .into_iter()
    .filter_map(|(source, value)| value.map(|v| (source, v)))
    .collect();
    configured.extend(
        allocation_targets::read(c)?
            .into_iter()
            .map(|(key, v)| (Native::Allocation(key), v)),
    );
    let mut visible = Vec::new();
    for (source, value) in configured {
        let id = source.id();
        let mut goal = stored.remove(&id).unwrap_or_else(|| Goal {
            id,
            revision: 0,
            effective: None,
            plan: source.plan(value),
        });
        // A change outside Goals always wins. A crossed weight target must not
        // silently change direction when the owner sets a new target elsewhere.
        if goal.plan.value != value {
            goal.plan.value = value;
            if goal.plan.kind == Kind::Range {
                goal.plan.upper = Some(value);
            }
            goal.plan.baseline = None;
        }
        visible.push(goal);
    }
    // A cleared native setting or disabled provider must not be resurrected
    // from the old audit snapshot.
    visible.extend(stored.into_values().filter(|g| g.plan.native().is_none()));
    Ok(visible)
}

pub(crate) fn all() -> Result<Vec<Goal>, String> {
    observe();
    allocation_targets::observe();
    let native = NativeValues {
        budget: ledger::monthly_budget(),
        energy: preferences::goal(),
        weight: preferences::goal_kg(),
    };
    db::with(|c| project(heads(c)?, native, c)).ok_or(STORAGE)?
}

pub(crate) fn prepare(mut plan: Plan, before: Option<Goal>) -> Result<Change, String> {
    if !plan.valid() {
        return Err(BAD.into());
    }
    if plan.state == State::Active && !plan.spec.available() {
        return Err("tracker_unavailable".into());
    }
    let today = clock::today();
    if plan.kind == Kind::Reach && plan.baseline.is_none() {
        plan.baseline = plan.initial(today);
    }
    let id = if let Some(source) = plan.native() {
        source.id()
    } else if let Some(g) = &before {
        g.id.clone()
    } else {
        format!("goal-{}", assistant::new_id())
    };
    let before = if before.is_none() && plan.native().is_some() {
        all()?.into_iter().find(|g| g.id == id)
    } else {
        before
    };
    if before.as_ref().is_some_and(|g| g.plan == plan) {
        return Err("goal_unchanged".into());
    }
    let previous = match &before {
        Some(old) => old.revision,
        None if plan.native().is_some() => history(&id)?.first().map_or(0, |g| g.revision),
        None => 0,
    };
    let revision = previous.checked_add(1).ok_or(BAD)?;
    let change = Change {
        before,
        after: Goal {
            id,
            revision,
            effective: Some(today),
            plan,
        },
    };
    if !change.valid() {
        return Err(BAD.into());
    }
    Ok(change)
}

/// The caller commits this with the conversation receipt. No reactive mirror
/// can be changed until the transaction has succeeded.
pub(crate) fn apply(
    tx: &Transaction<'_>,
    changes: &[Change],
    undo: bool,
) -> Result<impl FnOnce() + use<>, String> {
    if !(1..=6).contains(&changes.len()) {
        return Err(BAD.into());
    }
    let today = clock::today();
    let native = preferences::read(tx)?.unwrap_or_default();
    let values = NativeValues {
        budget: repository::monthly_budget(tx).map_err(|_| STORAGE)?,
        energy: native.goal_kcal,
        weight: native.goal_kg,
    };
    let stored = heads(tx)?;
    let current = project(stored.clone(), values, tx)?;
    let mut budget = None;
    let mut energy = None;
    let mut weight = None;
    let mut allocation = Vec::new();
    for (index, change) in changes.iter().enumerate() {
        let after = &change.after;
        if !change.valid() || changes[..index].iter().any(|c| c.after.id == after.id) {
            return Err(BAD.into());
        }
        let (expected, target) = if undo {
            (Some(after), change.before.as_ref())
        } else {
            (change.before.as_ref(), Some(after))
        };
        if expected != current.iter().find(|g| g.id == after.id) {
            return Err(STALE.into());
        }
        if !undo {
            if current.iter().any(|g| {
                g.id != after.id
                    && g.plan.overlaps(&after.plan)
                    && !changes.iter().any(|item| item.after.id == g.id)
            }) || changes[..index]
                .iter()
                .any(|item| item.after.plan.overlaps(&after.plan))
            {
                return Err("duplicate_goal".into());
            }
            if after.plan.state == State::Active && !after.plan.spec.available() {
                return Err("tracker_unavailable".into());
            }
            if after.plan.state == State::Active
                && after.plan.deadline.is_some_and(|day| day < today)
            {
                return Err("goal_expired".into());
            }
            if after.plan.spec.metric == Metric::Allocation
                && after.plan.native().is_some()
                && !allocation_targets::available()
            {
                return Err("allocation_unavailable".into());
            }
        }
        let value = target.map(|g| g.plan.value);
        if expected.map(|g| g.plan.value) != value {
            match after.plan.native() {
                Some(Native::Budget) => {
                    repository::set_monthly_budget(tx, value).map_err(|_| STORAGE)?;
                    budget = Some(value);
                }
                Some(Native::Weight) => weight = Some(value.map(|v| v as f64 / 10.)),
                Some(Native::Energy) => energy = Some(value.map(|v| v as f64)),
                Some(Native::Allocation(bucket)) => {
                    allocation.push((bucket, value));
                }
                None => {}
            }
        }
        if undo {
            let count = tx
                .execute(
                    "DELETE FROM personal_goal_versions WHERE goal_id=?1 AND revision=?2",
                    params![after.id, after.revision],
                )
                .map_err(|_| STORAGE)?;
            if count != 1 {
                return Err(STALE.into());
            }
        } else {
            if stored
                .get(&after.id)
                .map_or(0, |g| g.revision)
                .checked_add(1)
                != Some(after.revision)
                || after.effective != Some(today)
            {
                return Err(STALE.into());
            }
            append(tx, after)?;
        }
    }
    if !allocation.is_empty() {
        allocation_targets::set(tx, &allocation)?;
    }
    if weight.is_some() || energy.is_some() {
        preferences::edit_in(tx, |settings| {
            if let Some(v) = weight {
                settings.goal_kg = v;
            }
            if let Some(v) = energy {
                settings.goal_kcal = v;
            }
            Ok(())
        })?;
    }
    Ok(move || {
        batch(|| {
            if let Some(v) = budget {
                ledger::publish_budget(v);
            }
            if weight.is_some() || energy.is_some() {
                preferences::publish_edits(|s| {
                    if let Some(v) = weight {
                        s.goal_kg = v;
                    }
                    if let Some(v) = energy {
                        s.goal_kcal = v;
                    }
                });
            }
            if !allocation.is_empty() {
                allocation_targets::changed();
            }
            changed();
        })
    })
}

pub(crate) fn manual(change: Change) -> Result<(), String> {
    let update = db::with(|c| -> Result<_, String> {
        let tx = c.unchecked_transaction().map_err(|_| STORAGE)?;
        let publish = apply(&tx, &[change], false)?;
        tx.commit().map_err(|_| STORAGE)?;
        Ok(publish)
    })
    .ok_or(STORAGE)??;
    update();
    Ok(())
}
