//! Source-scoped daily health observations. Integrations supply normalized
//! measurements; this repository owns civil dates, provenance, atomic field
//! merges, and the committed view used by the core record and review providers.

use std::{collections::BTreeMap, sync::Arc};

use navi_health::wearable::{DateSpan, WearableDay, merge_spans};
use nsh_core::prelude::*;
use rusqlite::{Connection, OptionalExtension, params};

use super::{clock, db};
use crate::domain::meal::Day;

pub(super) type Days = Arc<BTreeMap<Day, WearableDay>>;

#[derive(Clone, Default, PartialEq)]
struct Observations(BTreeMap<String, Days>);

fn observations() -> Signal<Observations> {
    global::<Observations>()
}

pub(super) fn valid_source(source: &str) -> bool {
    !source.is_empty()
        && source.len() <= 40
        && source
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn read_all(connection: &Connection) -> rusqlite::Result<Observations> {
    let mut statement = connection.prepare("SELECT source, day, body FROM wearable_days")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut result: BTreeMap<String, BTreeMap<Day, WearableDay>> = BTreeMap::new();
    for row in rows {
        let (source, day, body) = row?;
        match (
            day.parse::<Day>(),
            serde_json::from_str::<WearableDay>(&body),
        ) {
            (Ok(date), Ok(summary))
                if valid_source(&source) && summary.day == day && date.to_string() == day =>
            {
                result.entry(source).or_default().insert(date, summary);
            }
            _ => log::warn!("wearable: unreadable observation at {day}"),
        }
    }
    Ok(Observations(
        result
            .into_iter()
            .map(|(source, days)| (source, Arc::new(days)))
            .collect(),
    ))
}

pub fn load() {
    let rows = db::with(|connection| {
        read_all(connection).unwrap_or_else(|error| {
            log::error!("wearable: cannot read observations: {error}");
            Observations::default()
        })
    })
    .unwrap_or_default();
    observations().set(rows);
}

pub(crate) async fn load_async() -> Result<(), String> {
    let rows = db::read(|connection| read_all(connection).map_err(|e| e.to_string())).await?;
    observations().set(rows);
    Ok(())
}

/// Without a selected active provider, retain access to the most recent
/// stored source. The single-source read projection never combines values
/// from different devices on a civil day.
pub(crate) fn stored_source() -> Option<String> {
    observations().with(|rows| {
        rows.0
            .iter()
            .filter_map(|(source, days)| days.keys().next_back().map(|date| (*date, source)))
            .max()
            .map(|(_, source)| source.clone())
    })
}

fn selected_source() -> Option<String> {
    #[cfg(feature = "extensions")]
    if let Some(source) = super::extensions::integrations::health_source() {
        return Some(source);
    }
    stored_source()
}

pub(crate) fn snapshot() -> Days {
    let source = selected_source();
    source.as_deref().map_or_else(Days::default, snapshot_for)
}

/// A publishing integration reads its own source independently of the source
/// selected for the aggregate Today/Review/Records projections.
pub(crate) fn integration_source(manifest: &navi_extensions::Manifest) -> Option<&str> {
    manifest
        .integration
        .as_ref()
        .is_some_and(|spec| spec.health_observations)
        .then_some(manifest.id.as_str())
}

pub(super) fn snapshot_for(source: &str) -> Days {
    observations().with(|rows| rows.0.get(source).cloned().unwrap_or_default())
}

pub(crate) fn observe_sources() {
    observations().with(|_| ());
}

pub fn on(day: Day) -> Option<WearableDay> {
    snapshot().get(&day).cloned()
}

pub fn has_any_data() -> bool {
    snapshot().values().any(|row| !row.is_empty())
}

pub fn all() -> Vec<(Day, WearableDay)> {
    snapshot()
        .iter()
        .map(|(&day, row)| (day, row.clone()))
        .collect()
}

pub fn between(from: Day, to: Day) -> Vec<(Day, WearableDay)> {
    between_source(None, from, to)
}

pub(crate) fn between_source(source: Option<&str>, from: Day, to: Day) -> Vec<(Day, WearableDay)> {
    if from > to {
        return Vec::new();
    }
    let rows = source.map_or_else(snapshot, snapshot_for);
    rows.range(from..=to)
        .map(|(&day, row)| (day, row.clone()))
        .collect()
}

/// The integration runtime checks measurement fields, dates, unique rows,
/// source grant and lease before calling this boundary. Merge only within
/// that source, then publish the completed SQLite transaction.
#[cfg(feature = "extensions")]
pub(crate) fn commit(
    source: &str,
    rows: Vec<navi_extensions::WearableDayInput>,
) -> Result<(), String> {
    if !valid_source(source) {
        return Err("Invalid observation source".into());
    }
    if rows.is_empty() {
        return Ok(());
    }
    let mut incoming = BTreeMap::new();
    for row in rows {
        let day = row
            .day
            .parse::<Day>()
            .map_err(|_| "Invalid observation date")?;
        let value = WearableDay {
            day: row.day,
            sleep_seconds: row.sleep_seconds,
            sleep_score: row.sleep_score,
            resting_hr: row.resting_hr,
            hrv_ms: row.hrv_ms,
            hrv_status: row.hrv_status,
            body_battery_high: row.body_battery_high,
            steps: row.steps,
            stress_avg: row.stress_avg,
            burned_kcal: row.burned_kcal,
            active_burned_kcal: row.active_burned_kcal,
            resting_burned_kcal: row.resting_burned_kcal,
        };
        incoming.insert(day, value);
    }
    let now = clock::now_ms();
    let changed = db::with(|connection| {
        let tx = connection.unchecked_transaction()?;
        let mut changed = BTreeMap::new();
        for (day, row) in incoming {
            let kept: Option<String> = tx
                .query_row(
                    "SELECT body FROM wearable_days WHERE source=?1 AND day=?2",
                    params![source, row.day],
                    |result| result.get(0),
                )
                .optional()?;
            let mut merged: WearableDay = match kept {
                Some(body) => serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?,
                None => WearableDay { day: row.day.clone(), ..WearableDay::default() },
            };
            if merged.day != row.day {
                return Err(rusqlite::Error::InvalidQuery);
            }
            merged.merge_from(&row);
            let body = serde_json::to_string(&merged).map_err(|_| rusqlite::Error::InvalidQuery)?;
            tx.execute(
                "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES(?1,?2,?3,?4)
                 ON CONFLICT(source,day) DO UPDATE SET body=excluded.body,fetched_at_ms=excluded.fetched_at_ms",
                params![source, merged.day, body, now],
            )?;
            changed.insert(day, merged);
        }
        tx.commit()?;
        Ok::<_, rusqlite::Error>(changed)
    })
    .ok_or_else(|| "Observation database unavailable".to_owned())?
    .map_err(|error| error.to_string())?;
    observations().update(|rows| {
        Arc::make_mut(rows.0.entry(source.to_owned()).or_default()).extend(changed);
    });
    Ok(())
}

// Only the read projections retain the established wire labels. Integration
// scheduling, network requests and credentials are independent of this store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    KeyRejected,
    RateLimited,
    Network,
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyncState {
    #[default]
    Idle,
    Syncing,
    Failed(Failure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub completed: usize,
    pub total: usize,
}

pub fn connected() -> bool {
    #[cfg(feature = "extensions")]
    {
        super::extensions::integrations::health_status().connected
    }
    #[cfg(not(feature = "extensions"))]
    {
        false
    }
}

pub fn last_sync_ms() -> Option<i64> {
    #[cfg(feature = "extensions")]
    {
        super::extensions::integrations::health_status().last_success_ms
    }
    #[cfg(not(feature = "extensions"))]
    {
        None
    }
}

pub fn sync_state() -> SyncState {
    #[cfg(feature = "extensions")]
    {
        let status = super::extensions::integrations::health_status();
        if status.running {
            return SyncState::Syncing;
        }
        if let Some(error) = status.error {
            return SyncState::Failed(match error.as_str() {
                "key-rejected" => Failure::KeyRejected,
                "rate-limited" => Failure::RateLimited,
                "network" => Failure::Network,
                _ => Failure::Unreadable,
            });
        }
    }
    SyncState::Idle
}

pub fn progress() -> Option<Progress> {
    #[cfg(feature = "extensions")]
    {
        super::extensions::integrations::health_status()
            .progress
            .map(|progress| Progress {
                completed: progress.completed,
                total: progress.total,
            })
    }
    #[cfg(not(feature = "extensions"))]
    {
        None
    }
}

#[cfg(feature = "extensions")]
pub(super) fn projected_sync_state(
    sync: SyncState,
    progress: Option<Progress>,
) -> navi_extensions::ReviewWearableSync {
    use navi_extensions::{ReviewSyncProgress, ReviewWearableFailure, ReviewWearableSync};
    match sync {
        SyncState::Idle => ReviewWearableSync::Idle,
        SyncState::Syncing => ReviewWearableSync::Syncing {
            progress: progress.map(|progress| ReviewSyncProgress {
                completed: u32::try_from(progress.completed).unwrap_or(u32::MAX),
                total: u32::try_from(progress.total).unwrap_or(u32::MAX),
            }),
        },
        SyncState::Failed(failure) => ReviewWearableSync::Failed {
            reason: match failure {
                Failure::KeyRejected => ReviewWearableFailure::KeyRejected,
                Failure::RateLimited => ReviewWearableFailure::RateLimited,
                Failure::Network => ReviewWearableFailure::Network,
                Failure::Unreadable => ReviewWearableFailure::Unreadable,
            },
        },
    }
}

fn coverage() -> Vec<DateSpan> {
    #[cfg(feature = "extensions")]
    {
        super::extensions::integrations::health_coverage()
    }
    #[cfg(not(feature = "extensions"))]
    {
        Vec::new()
    }
}

pub fn synced_spans() -> Vec<DateSpan> {
    let days = snapshot();
    merge_spans(
        coverage()
            .into_iter()
            .chain(days.keys().map(|&day| DateSpan { from: day, to: day })),
    )
}

pub fn coverage_bounds() -> Option<(Day, Day)> {
    let spans = synced_spans();
    Some((spans.first()?.from, spans.last()?.to))
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct ReviewCoverage(Vec<DateSpan>);

impl ReviewCoverage {
    pub(super) fn new(covered: Vec<DateSpan>) -> Self {
        Self(merge_spans(covered))
    }

    pub(super) fn covers(&self, from: Day, to: Day, today: Day) -> bool {
        DateSpan::new(from, to.min(today)).is_none_or(|span| span.uncovered(&self.0).is_empty())
    }
}

pub(super) fn review_coverage() -> ReviewCoverage {
    ReviewCoverage::new(coverage())
}

pub fn is_range_covered(from: Day, to: Day) -> bool {
    review_coverage().covers(from, to, clock::today())
}

/// Bounds of the existing day-index projection. Service jobs independently
/// validate their declared range; this is not transport admission.
#[cfg(feature = "extensions")]
pub(super) fn sync_floor(today: Day) -> Day {
    today.plus_days(-3649)
}

#[cfg(feature = "extensions")]
pub(super) fn review_sync_supported(from: Day, to: Day, today: Day) -> bool {
    from <= to && from >= sync_floor(today) && to <= today
}

#[cfg(all(test, feature = "extensions"))]
mod tests {
    use super::*;
    use navi_extensions::WearableDayInput;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn StoreProbe() -> impl IntoElement {
        db::open().unwrap();
        load();
        let today = clock::today();
        let day = today.to_string();
        commit(
            "source-a",
            vec![WearableDayInput {
                day: day.clone(),
                sleep_seconds: Some(24_000),
                steps: Some(0),
                ..Default::default()
            }],
        )
        .unwrap();
        commit(
            "source-a",
            vec![WearableDayInput {
                day: day.clone(),
                steps: Some(8400),
                ..Default::default()
            }],
        )
        .unwrap();
        let kept = on(today).unwrap();
        assert_eq!(kept.sleep_seconds, Some(24_000));
        assert_eq!(kept.steps, Some(8400));
        commit(
            "source-b",
            vec![WearableDayInput {
                day: today.plus_days(-1).to_string(),
                burned_kcal: Some(1700),
                ..Default::default()
            }],
        )
        .unwrap();
        assert_eq!(stored_source().as_deref(), Some("source-a"));
        assert_eq!(on(today), Some(kept.clone()));
        assert!(on(today.plus_days(-1)).is_none());
        let own = between_source(Some("source-b"), today.plus_days(-1), today);
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].1.burned_kcal, Some(1700));
        assert!(between_source(Some("source-b"), today, today).is_empty());
        db::with(|c| {
            c.execute_batch(
                "CREATE TEMP TRIGGER reject_wearable_update BEFORE UPDATE ON wearable_days
             WHEN NEW.source='source-a' BEGIN SELECT RAISE(ABORT,'fixture write rejected'); END;",
            )
        })
        .unwrap()
        .unwrap();
        assert!(
            commit(
                "source-a",
                vec![
                    WearableDayInput {
                        day: today.plus_days(-1).to_string(),
                        steps: Some(11),
                        ..Default::default()
                    },
                    WearableDayInput {
                        day: day.clone(),
                        steps: Some(12),
                        ..Default::default()
                    },
                ],
            )
            .is_err()
        );
        assert_eq!(on(today), Some(kept));
        assert!(on(today.plus_days(-1)).is_none());
        assert_eq!(
            db::with(
                |c| c.query_row("SELECT count(*) FROM wearable_days", [], |row| row
                    .get::<_, i64>(0),)
            )
            .unwrap()
            .unwrap(),
            2
        );
        text("wearable source merge and atomic validation checked")
    }

    #[test]
    fn source_scoped_commit_is_atomic_and_keeps_omitted_fields() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<StoreProbe>())).unwrap();
        app.wait_for("wearable source merge and atomic validation checked")
            .unwrap();
    }
}
