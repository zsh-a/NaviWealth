//! Estimated body composition per day ([`navi_health::bodycomp`]), kept in
//! the database ([`super::db`]) and mirrored in a signal in day order, like
//! [`super::weights`]. Scale confirmation writes composition and measuring
//! evidence atomically; manually entered weights never produce estimates.

use std::sync::Arc;

use nsh_core::prelude::*;

use crate::infrastructure::{clock, database as db};
use navi_health::{
    bodycomp::BodyMetrics,
    meal::Day,
    store::body::{self, Metric},
};

#[derive(Clone, Default, PartialEq)]
struct Metrics(Arc<Vec<Metric>>);

fn metrics() -> Signal<Metrics> {
    global::<Metrics>()
}

/// Subscribe to committed state changes without copying its rows.
pub(crate) fn observe_changes() {
    metrics().with(|_| ());
    crate::features::health::measurements::observe_changes();
}

pub fn load() -> Result<(), String> {
    let publish = db::with(read_snapshot).ok_or("database unavailable")??;
    publish();
    Ok(())
}

pub(crate) fn read_snapshot(c: &rusqlite::Connection) -> Result<impl FnOnce() + use<>, String> {
    let rows = body::metrics(c).map_err(|e| e.to_string())?;
    Ok(move || {
        metrics().set(Metrics(rows.into()));
    })
}

pub(crate) fn reflect_day(day: Day, metric: Option<Metric>) {
    if untracked(|| on(day)) == metric {
        return;
    }
    metrics().update(|m| {
        let rows = Arc::make_mut(&mut m.0);
        let at = rows.partition_point(|kept| kept.day < day);
        if rows.get(at).is_some_and(|kept| kept.day == day) {
            rows.remove(at);
        }
        if let Some(metric) = metric {
            rows.insert(at, metric);
        }
    });
}

/// The estimate of `day` (tracked).
pub fn on(day: Day) -> Option<Metric> {
    metrics().with(|m| {
        m.0.binary_search_by_key(&day, |m| m.day)
            .ok()
            .map(|i| m.0[i].clone())
    })
}

/// The estimates of the `days` days ending on `day` (tracked).
pub(crate) fn snapshot() -> Arc<Vec<Metric>> {
    metrics().with(|m| m.0.clone())
}

/// The estimates of the bounded requested interval, in day order.
pub fn window(day: Day, days: i32) -> Vec<Metric> {
    if days <= 0 {
        return Vec::new();
    }
    let first = day.plus_days(1 - days);
    metrics().with(|m| {
        let start = m.0.partition_point(|m| m.day < first);
        let end = m.0.partition_point(|m| m.day <= day);
        m.0[start..end].to_vec()
    })
}

/// Keeps `metrics` as `day`'s estimate, replacing it. Refuses invalid
/// values. Used by the preview seed; real scale readings use scale's atomic
/// confirmation service. Nothing estimates it from a manually entered weight.
pub fn set(day: Day, value: BodyMetrics) -> bool {
    let value = BodyMetrics {
        body_fat_percent: rounded(value.body_fat_percent),
        muscle_percent: rounded(value.muscle_percent),
        water_percent: rounded(value.water_percent),
        resistance_ohm: value.resistance_ohm.map(|r| (r * 100.0).round() / 100.0),
        model: value.model,
    };
    if !value.valid() {
        return false;
    }
    let metric = Metric {
        day,
        metrics: value,
        fetched_at_ms: clock::now_ms(),
    };
    let written = db::with(|connection| -> rusqlite::Result<()> {
        let tx = connection.unchecked_transaction()?;
        body::save_metric(&tx, &metric)?;
        tx.commit()
    });
    if !matches!(written, Some(Ok(_))) {
        log::error!("body_metrics: {day} was not kept");
        return false;
    }
    crate::features::health::weights::reflect_day(day);
    true
}

/// Shares are kept to one decimal, as they are shown.
fn rounded(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}
