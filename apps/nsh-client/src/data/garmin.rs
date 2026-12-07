//! Garmin daily data through the official Personal API: the user's own
//! key, read-only, pulled when the app starts or comes back (at most every
//! 30 minutes unless asked) and backfilled in bounded 30-day chunks on
//! demand or from Settings. Imported days are kept in SQLite and stay
//! visible when disconnected or when an update fails. The key stays in
//! app-private storage under its own entry; the 24-hour token only in
//! memory; closed-range sync coverage is device-local cache.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::Duration,
};

use navi_health::garmin::{self, DateSpan, GarminDay, MAX_SPAN_DAYS, Region};
use nsh_core::{
    platform::{HttpRequest, Lifecycle},
    prelude::*,
    storage::Storage,
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{clock, db, tasks};
use crate::domain::meal::Day;

const KEY_SECRET: &str = "secret.garmin-key.v1";
const KEY_LINK: &str = "garmin.v1";
const KEY_COVERAGE: &str = "garmin.coverage.v1";
/// Coverage format version (v2 includes daily energy expenditure fields).
const COVERAGE_SCHEMA: u32 = 2;
/// How often a foreground pull may run on its own.
const FRESH_MS: i64 = 30 * 60 * 1000;
/// Days pulled the first time.
const FIRST_DAYS: i32 = 30;
/// Maximum automatic gap catch-up on foreground open (older dates backfill on demand).
const AUTO_GAP_MAX_DAYS: i32 = 365;
/// Maximum historical lookback horizon (10 years).
const MAX_LOOKBACK_DAYS: i32 = 3650;

/// Recent days that remain mutable while the watch finishes syncing.
const HOT_WINDOW_DAYS: i32 = 3;
/// A token is renewed this long before Garmin's 24 hours run out.
const TOKEN_MS: i64 = 23 * 60 * 60 * 1000;
/// Backoff after HTTP 429 before automatic/on-demand pulls retry.
const RATE_LIMIT_COOLDOWN_MS: i64 = 5 * 60 * 1000;
/// Delay between consecutive 30-day chunks to respect rate limits.
const CHUNK_PACE_MS: u64 = 300;

/// Why Garmin gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The key does not exist (in either region), expired or was revoked.
    KeyRejected,
    /// Garmin asked us to slow down (HTTP 429).
    RateLimited,
    /// The request did not complete.
    Network,
    /// Garmin answered something unreadable or an error.
    Unreadable,
}

/// Where the last pull is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyncState {
    #[default]
    Idle,
    Syncing,
    Failed(Failure),
}

/// Chunk progress of an active sync / backfill batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub completed: usize,
    pub total: usize,
}

fn history_floor(today: Day) -> Day {
    today.plus_days(1 - MAX_LOOKBACK_DAYS)
}

/// Exact native history horizon; projections must not silently clamp a
/// requested sync the way the legacy convenience request does.
#[cfg(feature = "extensions")]
pub(super) fn review_sync_supported(from: Day, to: Day, today: Day) -> bool {
    from <= to && from >= history_floor(today) && to <= today
}

#[cfg(feature = "extensions")]
pub(super) fn sync_floor(today: Day) -> Day {
    history_floor(today)
}

/// One typed wire projection for both Review and Records.
#[cfg(feature = "extensions")]
pub(super) fn projected_sync_state(
    sync: SyncState,
    progress: Option<Progress>,
) -> navi_extensions::ReviewGarminSync {
    use navi_extensions::{ReviewGarminFailure, ReviewGarminSync, ReviewSyncProgress};
    match sync {
        SyncState::Idle => ReviewGarminSync::Idle,
        SyncState::Syncing => ReviewGarminSync::Syncing {
            progress: progress.map(|progress| ReviewSyncProgress {
                completed: u32::try_from(progress.completed).unwrap_or(u32::MAX),
                total: u32::try_from(progress.total).unwrap_or(u32::MAX),
            }),
        },
        SyncState::Failed(failure) => ReviewGarminSync::Failed {
            reason: match failure {
                Failure::KeyRejected => ReviewGarminFailure::KeyRejected,
                Failure::RateLimited => ReviewGarminFailure::RateLimited,
                Failure::Network => ReviewGarminFailure::Network,
                Failure::Unreadable => ReviewGarminFailure::Unreadable,
            },
        },
    }
}

/// What is kept about the connection (not the key).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Link {
    region: Option<Region>,
    last_sync_ms: Option<i64>,
    #[serde(default)]
    energy_history_synced: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct CoverageStore {
    schema: u32,
    spans: Vec<DateSpan>,
}

#[derive(Clone, Default, PartialEq)]
struct State {
    generation: u64,
    link: Link,
    key: String,
    token: Option<(String, i64)>,
    sync: SyncState,
    days: Arc<BTreeMap<Day, GarminDay>>,
    covered: Vec<DateSpan>,
    active: Option<DateSpan>,
    pending: VecDeque<DateSpan>,
    running: bool,
    completed_chunks: usize,
    total_chunks: usize,
    rate_limited_until_ms: Option<i64>,
}

fn state() -> Signal<State> {
    global::<State>()
}

/// Reads the connection, kept days, and device-local coverage ledger;
/// the root calls it once (and restore calls it again).
pub fn load() {
    let days = db::with(|c| {
        read_days(c).unwrap_or_else(|error| {
            log::error!("garmin: cannot read the database: {error}");
            BTreeMap::new()
        })
    })
    .unwrap_or_default();
    publish_loaded(days);
}

pub(crate) async fn load_async() -> Result<(), String> {
    let days = db::read(|c| read_days(c).map_err(|e| e.to_string())).await?;
    publish_loaded(days);
    Ok(())
}

fn publish_loaded(days: BTreeMap<Day, GarminDay>) {
    let generation = state().with_untracked(|s| s.generation.wrapping_add(1));
    let link: Link = Storage::get_item(KEY_LINK)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    let key = Storage::get_item(KEY_SECRET).unwrap_or_default();
    let covered = load_coverage(&link);
    state().set(State {
        generation,
        link,
        key,
        days: days.into(),
        covered,
        ..State::default()
    });
}

fn load_coverage(link: &Link) -> Vec<DateSpan> {
    if !link.energy_history_synced {
        return Vec::new();
    }
    Storage::get_item(KEY_COVERAGE)
        .and_then(|raw| serde_json::from_str::<CoverageStore>(&raw).ok())
        .filter(|store| store.schema == COVERAGE_SCHEMA)
        .map(|store| garmin::merge_spans(store.spans))
        .unwrap_or_default()
}

/// Clears device-local coverage cache (e.g. after restoring a backup).
pub(super) fn clear_coverage() {
    Storage::remove_item(KEY_COVERAGE);
    state().update(|s| {
        s.generation = s.generation.wrapping_add(1);
        s.covered.clear();
        s.active = None;
        s.pending.clear();
        s.running = false;
        s.completed_chunks = 0;
        s.total_chunks = 0;
        s.rate_limited_until_ms = None;
        s.sync = SyncState::Idle;
    });
}

fn read_days(connection: &Connection) -> rusqlite::Result<BTreeMap<Day, GarminDay>> {
    let mut statement = connection.prepare("SELECT day, body FROM garmin_days")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut days = BTreeMap::new();
    for row in rows {
        let (day, body) = row?;
        match (day.parse(), serde_json::from_str::<GarminDay>(&body)) {
            (Ok(date), Ok(summary)) => {
                days.insert(Day(date), summary);
            }
            _ => log::warn!("garmin: dropped unreadable day {day}"),
        }
    }
    Ok(days)
}

fn persist_link(link: &Link) {
    if let Ok(json) = serde_json::to_string(link) {
        let _ = Storage::set_item(KEY_LINK, json);
    }
}

fn persist_coverage(spans: &[DateSpan]) {
    let store = CoverageStore {
        schema: COVERAGE_SCHEMA,
        spans: spans.to_vec(),
    };
    if let Ok(json) = serde_json::to_string(&store) {
        let _ = Storage::set_item(KEY_COVERAGE, json);
    }
}

/// Whether a key is kept (tracked).
pub fn connected() -> bool {
    state().with(|s| !s.key.is_empty() && s.link.region.is_some())
}

/// The connected region (tracked).
pub fn region() -> Option<Region> {
    state().with(|s| s.link.region)
}

/// Where the last pull is (tracked).
pub fn sync_state() -> SyncState {
    state().with(|s| s.sync)
}

/// Active multi-chunk backfill progress, if running (tracked).
pub fn progress() -> Option<Progress> {
    state().with(|s| {
        (s.sync == SyncState::Syncing && s.total_chunks > 1).then_some(Progress {
            completed: s.completed_chunks.min(s.total_chunks),
            total: s.total_chunks,
        })
    })
}

/// Epoch ms of the last successful sync covering today (tracked).
pub fn last_sync_ms() -> Option<i64> {
    state().with(|s| s.link.last_sync_ms)
}

/// What Garmin measured on `day` (tracked).
pub fn on(day: Day) -> Option<GarminDay> {
    state().with(|s| s.days.get(&day).cloned())
}

/// Whether any local Garmin day exists, even when disconnected (tracked).
pub fn has_any_data() -> bool {
    state().with(|s| !s.days.is_empty())
}

/// Share committed Garmin observations with background queries.
pub(super) fn snapshot() -> Arc<BTreeMap<Day, GarminDay>> {
    state().with(|s| s.days.clone())
}

/// All stored Garmin days in ascending day order (tracked).
pub fn all() -> Vec<(Day, GarminDay)> {
    snapshot().iter().map(|(&d, g)| (d, g.clone())).collect()
}

/// Stored Garmin days within `from..=to`, ascending (tracked).
pub fn between(from: Day, to: Day) -> Vec<(Day, GarminDay)> {
    if from > to {
        return Vec::new();
    }
    state().with(|s| {
        s.days
            .range(from..=to)
            .map(|(&d, g)| (d, g.clone()))
            .collect()
    })
}

/// Earliest and latest local Garmin date across synced coverage and stored rows (tracked).
pub fn coverage_bounds() -> Option<(Day, Day)> {
    let today = clock::today();
    state().with(|s| {
        let mut min_day = s.days.keys().next().copied();
        let mut max_day = s.days.keys().next_back().copied();
        for span in &s.covered {
            min_day = Some(min_day.map_or(span.from, |d| d.min(span.from)));
            max_day = Some(max_day.map_or(span.to, |d| d.max(span.to)));
        }
        if s.link.last_sync_ms.is_some() {
            let hot_from = today.plus_days(1 - HOT_WINDOW_DAYS);
            min_day = Some(min_day.map_or(hot_from, |d| d.min(hot_from)));
            max_day = Some(max_day.map_or(today, |d| d.max(today)));
        }
        min_day.zip(max_day)
    })
}

/// Merged synced date spans for assistant diagnostics and UI coverage notes (tracked).
pub fn synced_spans() -> Vec<DateSpan> {
    let today = clock::today();
    state().with(|s| {
        let mut spans = s.covered.clone();
        for &day in s.days.keys() {
            spans.push(DateSpan { from: day, to: day });
        }
        if s.link.last_sync_ms.is_some() {
            spans.push(DateSpan {
                from: today.plus_days(1 - HOT_WINDOW_DAYS),
                to: today,
            });
        }
        garmin::merge_spans(spans)
    })
}

/// Whether `day` has already been fetched (either we have data, it falls in
/// closed coverage, or it's in the hot window and we have synced before) (tracked).
pub fn is_day_covered(day: Day) -> bool {
    let today = clock::today();
    if day > today {
        return false;
    }
    let hot_start = today.plus_days(1 - HOT_WINDOW_DAYS);
    state().with(|s| {
        if s.days.contains_key(&day) {
            return true;
        }
        if day >= hot_start {
            return s.link.last_sync_ms.is_some();
        }
        s.covered.iter().any(|span| span.contains(day))
    })
}

/// Whether every date in `from..=to` (clamped to `today`) is covered (tracked).
pub fn is_range_covered(from: Day, to: Day) -> bool {
    let today = clock::today();
    state().with(|s| range_covered(from, to, today, &s.covered, s.link.last_sync_ms.is_some()))
}

fn range_covered(from: Day, to: Day, today: Day, covered: &[DateSpan], synced: bool) -> bool {
    let to = to.min(today);
    if from > to {
        return true;
    }
    let hot_start = today.plus_days(1 - HOT_WINDOW_DAYS);
    if let Some(cold) = DateSpan::new(from, to.min(hot_start.plus_days(-1)))
        && !cold.uncovered(covered).is_empty()
    {
        return false;
    }
    !(to >= hot_start && !synced)
}

/// Native range coverage is stricter than merged diagnostic spans (which
/// also contain individual stored rows). Keep the actual fetched ledger.
#[cfg(feature = "extensions")]
#[derive(Clone, Default, PartialEq)]
pub(super) struct ReviewCoverage {
    covered: Vec<DateSpan>,
    synced: bool,
}
#[cfg(feature = "extensions")]
impl ReviewCoverage {
    pub(super) fn new(covered: Vec<DateSpan>, synced: bool) -> Self {
        Self { covered, synced }
    }
    pub(super) fn covers(&self, from: Day, to: Day, today: Day) -> bool {
        range_covered(from, to, today, &self.covered, self.synced)
    }
}
#[cfg(feature = "extensions")]
pub(super) fn review_coverage() -> ReviewCoverage {
    state().with(|s| ReviewCoverage::new(s.covered.clone(), s.link.last_sync_ms.is_some()))
}

/// Connects `key`: finds its region by exchanging it for a token and keeps
/// it. The root's [`refresh`] then pulls the last 30 days. Both tasks live
/// under the app root so closing Settings does not interrupt them. Nothing is
/// kept when it fails.
pub async fn connect(key: String) -> Result<Region, Failure> {
    let key = key.trim().to_owned();
    if key.is_empty() {
        return Err(Failure::KeyRejected);
    }
    let mut last = Failure::KeyRejected;
    for region in Region::ALL {
        match exchange(region, &key).await {
            Ok(token) => {
                let _ = Storage::set_item(KEY_SECRET, key.clone());
                Storage::remove_item(KEY_COVERAGE);
                state().update(|s| {
                    s.generation = s.generation.wrapping_add(1);
                    s.key = key.clone();
                    s.link = Link {
                        region: Some(region),
                        ..Link::default()
                    };
                    s.token = Some((token, clock::now_ms() + TOKEN_MS));
                    s.covered.clear();
                    s.pending.clear();
                    s.running = false;
                    s.completed_chunks = 0;
                    s.total_chunks = 0;
                    s.rate_limited_until_ms = None;
                    s.sync = SyncState::Idle;
                    persist_link(&s.link);
                });
                return Ok(region);
            }
            // A key of the other region: try it there.
            Err(Failure::KeyRejected) => last = Failure::KeyRejected,
            Err(failure) => return Err(failure),
        }
    }
    Err(last)
}

/// Forgets the key, token and device-local coverage cache; imported days stay.
pub fn disconnect() {
    Storage::remove_item(KEY_SECRET);
    Storage::remove_item(KEY_COVERAGE);
    state().update(|s| {
        s.generation = s.generation.wrapping_add(1);
        s.key.clear();
        s.token = None;
        s.link = Link::default();
        s.covered.clear();
        s.active = None;
        s.pending.clear();
        s.running = false;
        s.completed_chunks = 0;
        s.total_chunks = 0;
        s.rate_limited_until_ms = None;
        s.sync = SyncState::Idle;
        persist_link(&s.link);
    });
}

/// Stops any active backfill without disconnecting or deleting saved days.
pub fn stop_backfill() {
    state().update(|s| {
        s.generation = s.generation.wrapping_add(1);
        s.active = None;
        s.pending.clear();
        s.running = false;
        s.completed_chunks = 0;
        s.total_chunks = 0;
        if s.sync == SyncState::Syncing {
            s.sync = SyncState::Idle;
        }
    });
}

/// Pulls recent days when connected: always when `force`, else only when
/// the last pull is older than 30 minutes. Splits multi-month offline gaps
/// into bounded 30-day chunks. One worker at a time.
pub async fn refresh(force: bool) {
    let today = clock::today();
    let now = clock::now_ms();
    let chunks = state().with_untracked(|s| {
        if s.key.is_empty() || s.link.region.is_none() {
            return None;
        }
        if !force {
            if s.rate_limited_until_ms.is_some_and(|until| now < until) {
                return None;
            }
            if s.link.last_sync_ms.is_some_and(|at| now - at < FRESH_MS)
                && s.link.energy_history_synced
            {
                return None;
            }
        }
        let first_window = today.plus_days(1 - FIRST_DAYS);
        let max_auto = today.plus_days(1 - AUTO_GAP_MAX_DAYS);
        let fill_history = force || !s.link.energy_history_synced;
        let start = if fill_history {
            first_window
        } else {
            s.days
                .keys()
                .next_back()
                .copied()
                .map(|latest| latest.plus_days(-2).max(max_auto).min(today))
                .unwrap_or(first_window)
        };
        DateSpan::new(start, today).map(|span| span.split_newest_first(MAX_SPAN_DAYS))
    });
    let Some(chunks) = chunks else {
        return;
    };
    if chunks.is_empty() {
        return;
    }
    enqueue_chunks(chunks, force, force);
    run_queue().await;
}

/// Resumes any paused queue work when returning to the foreground.
pub fn resume() {
    let has_pending = state().with_untracked(|s| {
        !s.key.is_empty() && s.link.region.is_some() && !s.pending.is_empty() && !s.running
    });
    if has_pending && lifecycle() == Lifecycle::Active {
        tasks::spawn_app(run_queue());
    }
}

/// On-demand historical pull for an inspected date range (`from..=to`).
/// Skips closed dates already in the local coverage ledger; enqueues
/// uncovered chunks newest-first without overwriting `last_sync_ms` unless
/// a chunk includes today.
pub fn request_range(from: Day, to: Day, force: bool) {
    untracked(|| {
        let today = clock::today();
        let now = clock::now_ms();
        let floor = history_floor(today);
        let from = from.max(floor);
        let to = to.min(today);
        let Some(span) = DateSpan::new(from, to) else {
            return;
        };
        let chunks = state().with_untracked(|s| {
            if s.key.is_empty() || s.link.region.is_none() {
                return Vec::new();
            }
            if !force && s.rate_limited_until_ms.is_some_and(|until| now < until) {
                return Vec::new();
            }
            if force {
                return span.split_newest_first(MAX_SPAN_DAYS);
            }
            let hot_start = today.plus_days(1 - HOT_WINDOW_DAYS);
            let mut missing = Vec::new();
            if let Some(cold) = DateSpan::new(span.from, span.to.min(hot_start.plus_days(-1))) {
                missing.extend(cold.uncovered(&s.covered));
            }
            if let Some(hot) = DateSpan::new(span.from.max(hot_start), span.to)
                && (s.link.last_sync_ms.is_none_or(|at| now - at >= FRESH_MS)
                    || !s.link.energy_history_synced)
            {
                missing.push(hot);
            }
            let merged = garmin::merge_spans(missing);
            let mut chunks = Vec::new();
            for part in merged.into_iter().rev() {
                chunks.extend(part.split_newest_first(MAX_SPAN_DAYS));
            }
            chunks
        });
        if chunks.is_empty() {
            return;
        }
        enqueue_chunks(chunks, true, force);
        if lifecycle() == Lifecycle::Active {
            tasks::spawn_app(run_queue());
        }
    });
}

/// Explicit historical backfill from Settings (e.g. last 90 or 365 days).
pub fn backfill_days(days: i32) {
    let days = days.clamp(FIRST_DAYS, MAX_LOOKBACK_DAYS);
    let today = clock::today();
    let from = today.plus_days(1 - days);
    // Bypass rate-limit cooldown on explicit user action, but still skip already-covered cold spans.
    let chunks = state().with_untracked(|s| {
        if s.key.is_empty() || s.link.region.is_none() {
            return Vec::new();
        }
        let hot_start = today.plus_days(1 - HOT_WINDOW_DAYS);
        let mut missing = Vec::new();
        if let Some(cold) = DateSpan::new(from, hot_start.plus_days(-1)) {
            missing.extend(cold.uncovered(&s.covered));
        }
        missing.push(DateSpan {
            from: from.max(hot_start),
            to: today,
        });
        let merged = garmin::merge_spans(missing);
        let mut chunks = Vec::new();
        for part in merged.into_iter().rev() {
            chunks.extend(part.split_newest_first(MAX_SPAN_DAYS));
        }
        chunks
    });
    if chunks.is_empty() {
        return;
    }
    enqueue_chunks(chunks, false, true);
    tasks::spawn_app(run_queue());
}

fn enqueue_chunks(chunks: Vec<DateSpan>, priority_front: bool, clear_rate_limit: bool) {
    state().update(|s| {
        if clear_rate_limit {
            s.rate_limited_until_ms = None;
        }
        let mut added = 0usize;
        let iter: Vec<DateSpan> = if priority_front {
            chunks.into_iter().rev().collect()
        } else {
            chunks
        };
        for chunk in iter {
            let already_queued = s
                .active
                .iter()
                .chain(s.pending.iter())
                .any(|p| p.from <= chunk.from && p.to >= chunk.to);
            if already_queued {
                continue;
            }
            if priority_front {
                s.pending.push_front(chunk);
            } else {
                s.pending.push_back(chunk);
            }
            added += 1;
        }
        if added > 0 {
            if !s.running {
                s.completed_chunks = 0;
                s.total_chunks = s.pending.len();
            } else {
                s.total_chunks += added;
            }
        }
    });
}

async fn run_queue() {
    let start = state().with_untracked(|s| {
        if s.running || s.pending.is_empty() || s.key.is_empty() || s.link.region.is_none() {
            return None;
        }
        Some((s.generation, s.key.clone(), s.link.region?))
    });
    let Some((generation, key, region)) = start else {
        return;
    };
    state().update(|s| {
        s.running = true;
        s.sync = SyncState::Syncing;
    });

    let mut processed = 0usize;
    loop {
        if lifecycle() != Lifecycle::Active {
            state().update(|s| {
                if s.generation == generation {
                    s.running = false;
                    if s.sync == SyncState::Syncing {
                        s.sync = SyncState::Idle;
                    }
                }
            });
            return;
        }
        let mut next = None;
        state().update(|s| {
            if s.generation != generation {
                return;
            }
            let Some(chunk) = s.pending.pop_front() else {
                return;
            };
            let now = clock::now_ms();
            let token = s.token.clone().filter(|(_, until)| *until > now);
            s.active = Some(chunk);
            next = Some((chunk, token));
        });
        let Some((chunk, token)) = next else {
            break;
        };
        if processed > 0 {
            timer(Duration::from_millis(CHUNK_PACE_MS)).await;
            if state().with_untracked(|s| s.generation != generation) {
                return;
            }
            if lifecycle() != Lifecycle::Active {
                state().update(|s| {
                    if s.generation == generation {
                        if let Some(paused) = s.active.take() {
                            s.pending.push_front(paused);
                        }
                        s.running = false;
                        if s.sync == SyncState::Syncing {
                            s.sync = SyncState::Idle;
                        }
                    }
                });
                return;
            }
        }

        let result = pull_chunk(region, &key, token, chunk).await;
        // A root task can finish after disconnect, reconnect, stop or restore.
        // It must not write or revive the previous connection's state.
        if state().with_untracked(|s| s.generation != generation) {
            return;
        }
        match result {
            Ok((token, fetched)) => {
                let merged_rows = state().with_untracked(|s| {
                    let mut out = BTreeMap::new();
                    for (day, incoming) in fetched {
                        let mut combined = s.days.get(&day).cloned().unwrap_or_else(|| GarminDay {
                            day: day.to_string(),
                            ..GarminDay::default()
                        });
                        combined.merge_from(&incoming);
                        if !combined.is_empty() {
                            out.insert(day, combined);
                        }
                    }
                    out
                });
                let persisted = match db::with(|c| write_days(c, &merged_rows)) {
                    Some(Ok(())) => true,
                    Some(Err(error)) => {
                        log::error!("garmin: days were not kept: {error}");
                        false
                    }
                    None => false,
                };
                let today = clock::today();
                let now = clock::now_ms();
                let cold_cutoff = today.plus_days(-HOT_WINDOW_DAYS);
                state().update(|s| {
                    if s.generation != generation {
                        return;
                    }
                    s.active = None;
                    s.token = Some(token);
                    Arc::make_mut(&mut s.days).extend(merged_rows);
                    s.completed_chunks += 1;
                    if chunk.contains(today) {
                        s.link.last_sync_ms = Some(now);
                        if persisted && chunk.from <= today.plus_days(1 - FIRST_DAYS) {
                            s.link.energy_history_synced = true;
                        }
                        persist_link(&s.link);
                    }
                    if persisted
                        && let Some(cold) = DateSpan::new(chunk.from, chunk.to.min(cold_cutoff))
                    {
                        s.covered.push(cold);
                        s.covered = garmin::merge_spans(std::mem::take(&mut s.covered));
                        persist_coverage(&s.covered);
                    }
                });
                processed += 1;
            }
            Err(failure) => {
                let now = clock::now_ms();
                state().update(|s| {
                    if s.generation != generation {
                        return;
                    }
                    let failed_chunk = s.active.take();
                    if failure == Failure::KeyRejected {
                        s.token = None;
                        s.pending.clear();
                    } else if failure == Failure::RateLimited {
                        s.rate_limited_until_ms = Some(now + RATE_LIMIT_COOLDOWN_MS);
                        if let Some(c) = failed_chunk {
                            s.pending.push_front(c);
                        }
                    } else {
                        s.pending.clear();
                    }
                    s.running = false;
                    s.completed_chunks = 0;
                    s.total_chunks = 0;
                    s.sync = SyncState::Failed(failure);
                });
                return;
            }
        }
    }

    state().update(|s| {
        if s.generation == generation {
            s.running = false;
            s.completed_chunks = 0;
            s.total_chunks = 0;
            if s.sync == SyncState::Syncing {
                s.sync = SyncState::Idle;
            }
        }
    });
}

type Pulled = ((String, i64), BTreeMap<Day, GarminDay>);

async fn pull_chunk(
    region: Region,
    key: &str,
    token: Option<(String, i64)>,
    span: DateSpan,
) -> Result<Pulled, Failure> {
    let mut token = match token {
        Some(token) => token,
        None => (exchange(region, key).await?, clock::now_ms() + TOKEN_MS),
    };
    let mut merged = BTreeMap::new();
    for (feed, url) in garmin::day_requests(region, &span.from.to_string(), &span.to.to_string()) {
        let mut answer = get(&url, &token.0).await?;
        if matches!(answer.0, 401 | 403) {
            // The token lapsed early: one new token, one retry.
            token = (exchange(region, key).await?, clock::now_ms() + TOKEN_MS);
            answer = get(&url, &token.0).await?;
        }
        match answer.0 {
            200 => garmin::merge(&mut merged, feed, &answer.1).map_err(|error| {
                log::warn!("garmin: {feed:?} answer unreadable: {error}");
                Failure::Unreadable
            })?,
            401 | 403 => return Err(Failure::KeyRejected),
            429 => {
                log::warn!("garmin: {feed:?} rate limited (429)");
                return Err(Failure::RateLimited);
            }
            status => {
                log::warn!("garmin: {feed:?} answered {status}");
                return Err(Failure::Unreadable);
            }
        }
    }
    let days: BTreeMap<Day, GarminDay> = merged
        .into_values()
        .filter(|day| !day.is_empty())
        .filter_map(|day| Some((Day(day.day.parse().ok()?), day)))
        .collect();
    Ok((token, days))
}

fn write_days(connection: &Connection, days: &BTreeMap<Day, GarminDay>) -> rusqlite::Result<()> {
    if days.is_empty() {
        return Ok(());
    }
    let tx = connection.unchecked_transaction()?;
    let now = clock::now_ms();
    for (day, summary) in days {
        let body = serde_json::to_string(summary).unwrap_or_default();
        tx.execute(
            "INSERT INTO garmin_days (day, body, fetched_at_ms) VALUES (?1, ?2, ?3)
             ON CONFLICT (day) DO UPDATE SET body = excluded.body, fetched_at_ms = excluded.fetched_at_ms",
            params![day.to_string(), body, now],
        )?;
    }
    tx.commit()
}

/// Exchanges `key` for a token in `region`.
async fn exchange(region: Region, key: &str) -> Result<String, Failure> {
    let mut request = HttpRequest::new("POST", region.token_url())
        .header("Authorization", garmin::token_authorization(key))
        .body(Vec::new());
    request.follow_redirects = false;
    let response = fetch(request).await.map_err(|_| Failure::Network)?;
    let body = String::from_utf8_lossy(&response.body);
    match response.status() {
        200 => garmin::read_token(&body).ok_or(Failure::Unreadable),
        401 | 403 | 404 => Err(Failure::KeyRejected),
        429 => Err(Failure::RateLimited),
        status => {
            log::warn!("garmin: token endpoint answered {status}");
            Err(Failure::Unreadable)
        }
    }
}

async fn get(url: &str, token: &str) -> Result<(u16, String), Failure> {
    let mut request = HttpRequest::new("GET", url)
        .header("Authorization", garmin::bearer(token))
        .header("Accept", "application/json");
    request.follow_redirects = false;
    let response = fetch(request).await.map_err(|_| Failure::Network)?;
    Ok((
        response.status(),
        String::from_utf8_lossy(&response.body).into_owned(),
    ))
}
