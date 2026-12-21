//! Body weight entries, kept in the database ([`super::db`]) and mirrored
//! in a signal in day order. Pages change them only with [`set`] and
//! [`remove`]; each change is written before the signal moves.

use crate::features::records::attachments;
use std::sync::Arc;

use nsh_core::prelude::*;
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    features::health::{body_metrics, measurements},
    infrastructure::{clock, database as db},
};
use navi_health::{
    meal::Day,
    weight::{records as weight, records::Weight},
};

#[derive(Clone, Default, PartialEq)]
struct Weights(Arc<Vec<Weight>>);

fn weights() -> Signal<Weights> {
    global::<Weights>()
}

/// Subscribe to committed state changes without copying its rows.
pub(crate) fn observe_changes() {
    weights().with(|_| ());
}

pub fn load() -> Result<(), String> {
    let publish = db::with(read_snapshot).ok_or("database unavailable")??;
    publish();
    Ok(())
}

pub(crate) fn read_snapshot(c: &rusqlite::Connection) -> Result<impl FnOnce() + use<>, String> {
    let (rows, evidence) = read_with_evidence(c).map_err(|e| e.to_string())?;
    Ok(move || {
        publish(rows, evidence);
    })
}

fn publish(rows: Vec<Weight>, evidence: measurements::EvidenceSnapshot) {
    batch(|| {
        weights().set(Weights(rows.into()));
        measurements::publish_snapshot(evidence);
    });
}

fn read_with_evidence(
    c: &Connection,
) -> rusqlite::Result<(Vec<Weight>, measurements::EvidenceSnapshot)> {
    let rows = read_all(c)?;
    let evidence = measurements::read_snapshot(c).unwrap_or_else(|error| {
        log::error!("measurement provenance unavailable: {error}");
        measurements::EvidenceSnapshot::default()
    });
    Ok((rows, evidence))
}

/// Publish only the civil day affected by an already committed measurement
/// transaction. Weight and its derived composition become visible together.
pub(crate) fn reflect_day(day: Day) {
    let read = db::with(|c| -> rusqlite::Result<_> {
        let tx = c.unchecked_transaction()?;
        let weight = tx
            .query_row(
                "SELECT kg, logged_at_ms, occurrence FROM weights WHERE day=?1",
                [day.to_string()],
                |row| {
                    Ok(Weight {
                        day,
                        kg: row.get(0)?,
                        logged_at_ms: row.get(1)?,
                        occurrence: read_occurrence(row, 2)?,
                    })
                },
            )
            .optional()?;
        let metric = body_metrics::read_day(&tx, day)?;
        let evidence = measurements::read_day_update(&tx, day).unwrap_or_else(|error| {
            log::error!("measurement provenance refresh failed for {day}: {error}");
            measurements::EvidenceUpdate::Replace(measurements::EvidenceSnapshot::default())
        });
        tx.commit()?;
        Ok((weight, metric, evidence))
    });
    match read {
        Some(Ok((weight, metric, evidence))) => batch(|| {
            if untracked(|| on(day)) != weight {
                weights().update(|state| {
                    let rows = Arc::make_mut(&mut state.0);
                    let at = rows.partition_point(|w| w.day < day);
                    if rows.get(at).is_some_and(|row| row.day == day) {
                        rows.remove(at);
                    }
                    if let Some(weight) = weight {
                        rows.insert(at, weight);
                    }
                });
            }
            body_metrics::reflect_day(day, metric);
            measurements::publish_update(evidence);
        }),
        Some(Err(error)) => log::error!("weights: committed day {day} could not refresh: {error}"),
        None => log::error!("weights: database unavailable after commit"),
    }
}

pub(crate) fn read_occurrence(
    row: &rusqlite::Row<'_>,
    index: usize,
) -> rusqlite::Result<navi_health::meal::Occurrence> {
    row.get::<_, Option<String>>(index)?
        .map(|v| serde_json::from_str(&v).map_err(|_| rusqlite::Error::InvalidQuery))
        .transpose()
        .map(Option::unwrap_or_default)
}

fn read_all(connection: &Connection) -> rusqlite::Result<Vec<Weight>> {
    let mut statement =
        connection.prepare("SELECT day, kg, logged_at_ms, occurrence FROM weights ORDER BY day")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, f64>(1)?,
            row.get::<_, i64>(2)?,
            read_occurrence(row, 3)?,
        ))
    })?;
    let mut list = Vec::new();
    for row in rows {
        let (day, kg, logged_at_ms, occurrence) = row?;
        match day.parse() {
            Ok(date) if weight::valid_kg(kg) => list.push(Weight {
                day: Day(date),
                kg,
                logged_at_ms,
                occurrence,
            }),
            _ => log::warn!("weights: dropped unreadable entry for {day}"),
        }
    }
    Ok(list)
}

/// The entry of `day` (tracked).
pub fn on(day: Day) -> Option<Weight> {
    weights().with(|w| {
        w.0.binary_search_by_key(&day, |w| w.day)
            .ok()
            .map(|i| w.0[i])
    })
}

/// The latest entry on or before `day` (tracked).
pub fn latest_until(day: Day) -> Option<Weight> {
    weights().with(|w| {
        w.0.partition_point(|w| w.day <= day)
            .checked_sub(1)
            .map(|i| w.0[i])
    })
}

/// The change over about a week to `latest` (tracked).
pub fn weekly_change(latest: Weight) -> Option<f64> {
    weights().with(|w| {
        let first = latest.day.plus_days(-7);
        let start = w.0.partition_point(|w| w.day < first.plus_days(-6));
        let end = w.0.partition_point(|w| w.day <= latest.day);
        weight::trend_change(&w.0[start..end], first, latest.day)
    })
}

/// Share the committed weights with background queries in ascending day order.
pub(crate) fn snapshot() -> Arc<Vec<Weight>> {
    weights().with(|w| w.0.clone())
}

pub(crate) fn has_any_data() -> bool {
    weights().with(|w| !w.0.is_empty())
}

/// Every entry in day order (tracked).
pub fn all() -> Vec<Weight> {
    (*snapshot()).clone()
}

/// The entries of the `days` days ending on `day` (tracked).
pub fn window(day: Day, days: i32) -> Vec<Weight> {
    if days <= 0 {
        return Vec::new();
    }
    let first = day.plus_days(1 - days);
    weights().with(|w| {
        let start = w.0.partition_point(|w| w.day < first);
        let end = w.0.partition_point(|w| w.day <= day);
        w.0[start..end].to_vec()
    })
}

/// Keeps `kg` (rounded to 0.1) as `day`'s weight, replacing its entry.
/// Refuses a weight outside the accepted range.
pub fn set(day: Day, kg: f64) -> bool {
    let kg = weight::rounded(kg);
    if !weight::valid_kg(kg) {
        return false;
    }
    let entry = Weight {
        day,
        kg,
        logged_at_ms: clock::now_ms(),
        occurrence: Default::default(),
    };
    let written = db::with(|connection| -> rusqlite::Result<()> {
        let tx = connection.unchecked_transaction()?;
        measurements::reconcile_weight_in_transaction(&tx, &day.to_string(), Some(kg))?;
        tx.execute(
            "INSERT INTO weights (day, kg, logged_at_ms) VALUES (?1, ?2, ?3)
             ON CONFLICT (day) DO UPDATE SET kg = excluded.kg, logged_at_ms = excluded.logged_at_ms, occurrence=NULL",
            params![day.to_string(), entry.kg, entry.logged_at_ms],
        )?;
        tx.commit()
    });
    if !matches!(written, Some(Ok(()))) {
        log::error!("weights: could not keep {day}");
        return false;
    }
    reflect_day(day);
    crate::extension_host::runtime::emissions::record(
        navi_extensions::ConfirmedRecordKind::Weight,
        move || on(day) == Some(entry),
    );
    true
}

/// The removed measurement is held only for the current Undo action.
#[derive(Clone, PartialEq)]
pub(crate) struct Removed {
    weight: Weight,
    files: Vec<String>,
    metric: Option<(String, i64)>,
    provenance: Option<(String, String)>,
    revision: i64,
}
#[derive(Clone, Default, PartialEq)]
struct Removals(Vec<Removed>);
fn removals() -> Signal<Removals> {
    global::<Removals>()
}

/// Removes the day's weight and its associated composition in one transaction.
/// Its Rust-owned Undo snapshot is returned through the unchanged Weight API.
pub fn remove(day: Day) -> Option<Weight> {
    let removed = db::with(|connection| remove_in(connection, day))?.ok()??;
    Some(publish_removal(removed))
}

pub fn expected_removal(weight: Weight) -> Option<impl FnOnce() -> Option<Weight>> {
    let expected = db::with(|c| snapshot_on(c, weight.day))?.ok()??;
    if expected.weight != weight {
        return None;
    }
    Some(move || {
        let removed = db::with(|c| remove_in_matching(c, weight.day, Some(&expected)))?.ok()??;
        Some(publish_removal(removed))
    })
}

fn publish_removal(removed: Removed) -> Weight {
    let weight = removed.weight;
    let day = weight.day;
    removals().update(|r| {
        r.0.retain(|r| r.weight.day != day);
        r.0.push(removed);
        if r.0.len() > 16 {
            r.0.remove(0);
        }
    });
    reflect_day(day);
    weight
}

fn remove_in(connection: &Connection, day: Day) -> rusqlite::Result<Option<Removed>> {
    remove_in_matching(connection, day, None)
}

fn remove_in_matching(
    connection: &Connection,
    day: Day,
    expected: Option<&Removed>,
) -> rusqlite::Result<Option<Removed>> {
    let tx = connection.unchecked_transaction()?;
    let Some(mut removed) = snapshot_on(&tx, day)? else {
        return Ok(None);
    };
    if expected.is_some_and(|expected| expected != &removed) {
        return Ok(None);
    }
    measurements::reconcile_weight_in_transaction(&tx, &day.to_string(), None)?;
    tx.execute("DELETE FROM weights WHERE day=?1", [day.to_string()])?;
    removed.revision = weight_revision(&tx, day)?;
    tx.commit()?;
    Ok(Some(removed))
}

pub(crate) fn weight_revision(c: &Connection, day: Day) -> rusqlite::Result<i64> {
    Ok(c.query_row(
        "SELECT revision FROM weight_revisions WHERE day=?1",
        [day.to_string()],
        |r| r.get(0),
    )
    .optional()?
    .unwrap_or(0))
}

pub(crate) fn snapshot_on(connection: &Connection, day: Day) -> rusqlite::Result<Option<Removed>> {
    let weight = connection
        .query_row(
            "SELECT kg, logged_at_ms, occurrence FROM weights WHERE day=?1",
            [day.to_string()],
            |r| {
                Ok(Weight {
                    day,
                    kg: r.get(0)?,
                    logged_at_ms: r.get(1)?,
                    occurrence: read_occurrence(r, 2)?,
                })
            },
        )
        .optional()?;
    let Some(weight) = weight else {
        return Ok(None);
    };
    let metric = connection
        .query_row(
            "SELECT body, fetched_at_ms FROM body_metrics WHERE day=?1",
            [day.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let provenance = connection
        .query_row(
            "SELECT session_id, body FROM scale_measurements WHERE day=?1",
            [day.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(Some(Removed {
        weight,
        files: attachments::read(connection, "weight", &day.to_string())?,
        metric,
        provenance,
        revision: weight_revision(connection, day)?,
    }))
}

/// Restores exactly a removed weight, composition and provenance, unless another
/// edit has happened since deletion. Never overwrites an intervening measurement.
pub fn restore_removed(weight: Weight) -> Result<bool, String> {
    let Some(removed) =
        removals().with_untracked(|r| r.0.iter().find(|r| r.weight == weight).cloned())
    else {
        return Ok(false);
    };
    let restored = db::with(|c| restore_in(c, &removed))
        .ok_or_else(|| "weight storage unavailable".to_owned())?
        .map_err(|e| e.to_string())?;
    if !restored {
        return Ok(false);
    }
    removals().update(|r| r.0.retain(|r| r.weight != weight));
    reflect_day(weight.day);
    Ok(true)
}
fn restore_in(c: &Connection, removed: &Removed) -> rusqlite::Result<bool> {
    let tx = c.unchecked_transaction()?;
    let day = removed.weight.day.to_string();
    let existing: Option<f64> = tx
        .query_row("SELECT kg FROM weights WHERE day=?1", [&day], |r| r.get(0))
        .optional()?;
    let revision: i64 = tx
        .query_row(
            "SELECT revision FROM weight_revisions WHERE day=?1",
            [&day],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);
    if existing.is_some() || revision != removed.revision {
        return Ok(false);
    }
    insert_snapshot(&tx, removed)?;
    tx.commit()?;
    Ok(true)
}

pub(crate) fn correct_time(
    tx: &rusqlite::Transaction<'_>,
    original: &Weight,
    next: &Weight,
) -> Result<(), String> {
    use crate::i18n::catalog::copy;
    let storage =
        |_: rusqlite::Error| copy("Could not update weight.", "体重修改失败。").to_owned();
    let Some(saved) = snapshot_on(tx, original.day)
        .map_err(storage)?
        .filter(|row| row.weight == *original)
    else {
        return Err(copy(
            "Weight changed. Review it again.",
            "体重已变化，请重新核对。",
        )
        .into());
    };
    if saved.metric.is_some() || saved.provenance.is_some() {
        return Err(copy(
            "Keep the original scale measurement time.",
            "关联体成分或体重秤的测量须保留原始时间。",
        )
        .into());
    }
    if original.day != next.day {
        let occupied: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM weights WHERE day=?1
              UNION ALL SELECT 1 FROM body_metrics WHERE day=?1
              UNION ALL SELECT 1 FROM scale_measurements WHERE day=?1)",
                [next.day.to_string()],
                |row| row.get(0),
            )
            .map_err(storage)?;
        if occupied {
            return Err(copy(
                "That day already has a measurement. Nothing was changed.",
                "目标日期已有测量记录，本次没有修改。",
            )
            .into());
        }
    }
    // Delete/insert advances the revision of both days, invalidating older undo receipts.
    tx.execute(
        "DELETE FROM weights WHERE day=?1",
        [original.day.to_string()],
    )
    .map_err(storage)?;
    insert_snapshot(
        tx,
        &Removed {
            weight: *next,
            ..saved
        },
    )
    .map_err(storage)
}

pub(crate) fn insert_snapshot(
    c: &rusqlite::Transaction<'_>,
    removed: &Removed,
) -> rusqlite::Result<()> {
    let day = removed.weight.day.to_string();
    c.execute(
        "INSERT INTO weights(day,kg,logged_at_ms,occurrence) VALUES(?1,?2,?3,?4)",
        params![
            day,
            removed.weight.kg,
            removed.weight.logged_at_ms,
            serde_json::to_string(&removed.weight.occurrence)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
        ],
    )?;
    attachments::replace(c, "weight", &day, &removed.files)?;
    if let Some((body, at)) = &removed.metric {
        c.execute(
            "INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,?3)",
            params![day, body, at],
        )?;
    }
    if let Some((id, body)) = &removed.provenance {
        c.execute(
            "INSERT INTO scale_measurements(day,session_id,body) VALUES(?1,?2,?3)",
            params![day, id, body],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_health::{bodycomp, measurement::UserProfile};
    fn seed() -> (Connection, Day) {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        let day: Day = "2026-11-18".parse().unwrap();
        c.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,58.1,1)",
            [day.to_string()],
        )
        .unwrap();
        let profile = UserProfile {
            height_cm: 170,
            age_years: 23,
            sex: bodycomp::Sex::Male,
        };
        let metrics = bodycomp::estimate(
            58.05,
            170.0,
            23,
            profile.sex,
            Some(506.0),
            bodycomp::Algorithm::Segal,
        )
        .unwrap();
        c.execute(
            "INSERT INTO body_metrics VALUES(?1,?2,1)",
            params![day.to_string(), serde_json::to_string(&metrics).unwrap()],
        )
        .unwrap();
        let measurement = navi_health::measurement::Measurement {
            weight_grams: 58_050,
            resistance_ohm: Some(506.0),

            metrics: Some(metrics),
            profile,
            algorithm_version: navi_health::measurement::ALGORITHM_VERSION.into(),
        };
        let preview = measurements::Preview {
            source: measurements::Source::default(),
            session_id: "1".repeat(32),
            token: "2".repeat(32),
            day,
            measured_at_ms: 1,
            device: measurements::Device {
                id: "device".into(),
                name: "AFU-WL".into(),
            },
            measurement,
            existing_kg: None,
        };
        let body = serde_json::json!({"preview":preview,"confirmed_at_ms":2}).to_string();
        c.execute(
            "INSERT INTO scale_measurements VALUES(?1,?2,?3)",
            params![day.to_string(), preview.session_id, body],
        )
        .unwrap();
        assert!(measurements::validate_saved(&c).is_ok());
        (c, day)
    }
    fn count(c: &Connection, table: &str) -> i64 {
        c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }
    #[test]
    fn date_change_and_undo_keep_weight_photos_in_order() {
        let (mut c, day) = seed();
        let tx = c.transaction().unwrap();
        tx.execute_batch("DELETE FROM body_metrics; DELETE FROM scale_measurements;")
            .unwrap();
        let files = ["detail.jpg".into(), "scale.jpg".into()];
        attachments::replace(&tx, "weight", &day.to_string(), &files).unwrap();
        let original = snapshot_on(&tx, day).unwrap().unwrap().weight;
        let next = Weight {
            day: "2026-11-17".parse().unwrap(),
            ..original
        };
        correct_time(&tx, &original, &next).unwrap();
        assert!(
            attachments::read(&tx, "weight", &day.to_string())
                .unwrap()
                .is_empty()
        );
        tx.commit().unwrap();
        let removed = remove_in(&c, next.day).unwrap().unwrap();
        assert_eq!(removed.files, files);
        let tx = c.transaction().unwrap();
        insert_snapshot(&tx, &removed).unwrap();
        assert_eq!(
            attachments::read(&tx, "weight", "2026-11-17").unwrap(),
            files
        );
    }

    #[test]
    fn expected_removal_refuses_an_intervening_measurement_change() {
        let (c, day) = seed();
        let expected = snapshot_on(&c, day).unwrap().unwrap();
        c.execute("UPDATE weights SET logged_at_ms=9", []).unwrap();
        assert!(
            remove_in_matching(&c, day, Some(&expected))
                .unwrap()
                .is_none()
        );
        for table in ["weights", "body_metrics", "scale_measurements"] {
            assert_eq!(count(&c, table), 1);
        }
        let changed = snapshot_on(&c, day).unwrap().unwrap();
        assert!(
            remove_in_matching(&c, day, Some(&changed))
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn delete_undo_restores_composition_and_provenance_together() {
        let (c, day) = seed();
        let removed = remove_in(&c, day).unwrap().unwrap();
        for table in ["weights", "body_metrics", "scale_measurements"] {
            assert_eq!(count(&c, table), 0);
        }
        assert!(restore_in(&c, &removed).unwrap());
        for table in ["weights", "body_metrics", "scale_measurements"] {
            assert_eq!(count(&c, table), 1);
        }
        assert!(measurements::validate_saved(&c).is_ok());
        assert!(
            !restore_in(&c, &removed).unwrap(),
            "Undo cannot duplicate an entry"
        );
    }
    #[test]
    fn undo_refuses_any_intervening_weight_edit_even_if_then_deleted() {
        let (c, day) = seed();
        let removed = remove_in(&c, day).unwrap().unwrap();
        c.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,80,5)",
            [day.to_string()],
        )
        .unwrap();
        c.execute("DELETE FROM weights WHERE day=?1", [day.to_string()])
            .unwrap();
        assert!(!restore_in(&c, &removed).unwrap());
        assert_eq!(count(&c, "weights"), 0);
    }
    #[test]
    fn delete_and_undo_roll_back_whole_health_record_on_write_failure() {
        let (c, day) = seed();
        c.execute_batch("CREATE TRIGGER fail_delete BEFORE DELETE ON body_metrics BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
        assert!(remove_in(&c, day).is_err());
        for table in ["weights", "body_metrics", "scale_measurements"] {
            assert_eq!(count(&c, table), 1);
        }
        c.execute_batch("DROP TRIGGER fail_delete").unwrap();
        let removed = remove_in(&c, day).unwrap().unwrap();
        c.execute_batch("CREATE TRIGGER fail_undo BEFORE INSERT ON scale_measurements BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
        assert!(restore_in(&c, &removed).is_err());
        for table in ["weights", "body_metrics", "scale_measurements"] {
            assert_eq!(count(&c, table), 0);
        }
    }
    #[test]
    fn manual_weight_changes_clear_estimates_but_same_value_keeps_them() {
        let (c, day) = seed();
        measurements::reconcile_weight_in_transaction(&c, &day.to_string(), Some(58.1)).unwrap();
        assert_eq!(count(&c, "body_metrics"), 1);
        let tx = c.unchecked_transaction().unwrap();
        measurements::reconcile_weight_in_transaction(&tx, &day.to_string(), Some(60.0)).unwrap();
        tx.execute("UPDATE weights SET kg=60", []).unwrap();
        tx.commit().unwrap();
        assert_eq!(count(&c, "body_metrics"), 0);
        assert_eq!(count(&c, "scale_measurements"), 0);
    }
}
