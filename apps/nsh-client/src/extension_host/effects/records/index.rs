//! Worker-only immutable record indexes. Source identity, the authorized civil
//! window and timezone form the base revision; a search/filter view is a
//! second, small cache over those shared per-kind indexes.
use std::{
    cmp::Reverse,
    collections::{BTreeMap, VecDeque},
    ops::Range,
    sync::{Arc, Mutex},
};

use super::{
    Cancellation, Day, DraftIndex, Lang, Meal, NativeRecord, RecordDay, RecordRef, RecordType,
    TimeZone, Transaction, WearableDay, Weight, extensions, project_day,
};

const BASE_LIMIT: usize = 18;
const MATCH_LIMIT: usize = 6;
const CHECK_INTERVAL: usize = 256;

#[derive(Clone)]
pub(super) enum Source {
    Transactions(Arc<Vec<Transaction>>),
    Meals(Arc<Vec<Meal>>),
    Weights(Arc<Vec<Weight>>),
    Garmin(Arc<BTreeMap<Day, WearableDay>>),
    Events(extensions::storage::events::VisibleEvents),
    Drafts(Vec<DraftIndex>),
}

impl Source {
    fn kind(&self) -> RecordType {
        match self {
            Self::Transactions(_) => RecordType::Transaction,
            Self::Meals(_) => RecordType::Meal,
            Self::Weights(_) => RecordType::Weight,
            Self::Garmin(_) => RecordType::Garmin,
            Self::Events(_) => RecordType::Event,
            Self::Drafts(_) => RecordType::Draft,
        }
    }

    fn same_revision(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Transactions(a), Self::Transactions(b)) => Arc::ptr_eq(a, b),
            (Self::Meals(a), Self::Meals(b)) => Arc::ptr_eq(a, b),
            (Self::Weights(a), Self::Weights(b)) => Arc::ptr_eq(a, b),
            (Self::Garmin(a), Self::Garmin(b)) => Arc::ptr_eq(a, b),
            (Self::Events(a), Self::Events(b)) => a.same_revision(b),
            // The public draft projection is small and intentionally excludes
            // the private unsent text. Equal metadata is the same revision.
            (Self::Drafts(a), Self::Drafts(b)) => a == b,
            _ => false,
        }
    }

    fn get(&self, locator: Locator) -> NativeRecord<'_> {
        match (self, locator) {
            (Self::Transactions(rows), Locator::Position(pos)) => {
                NativeRecord::Transaction(&rows[pos])
            }
            (Self::Meals(rows), Locator::Position(pos)) => NativeRecord::Meal(&rows[pos]),
            (Self::Weights(rows), Locator::Position(pos)) => NativeRecord::Weight(&rows[pos]),
            (Self::Garmin(rows), Locator::Day(day)) => NativeRecord::Garmin(day, &rows[&day]),
            (Self::Events(rows), Locator::Position(pos)) => NativeRecord::Event(rows.at(pos)),
            (Self::Drafts(rows), Locator::Position(pos)) => NativeRecord::Draft(&rows[pos]),
            _ => unreachable!("locator belongs to this immutable source"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Locator {
    Position(usize),
    Day(Day),
}

struct Entry {
    day: Day,
    // Wire time has second precision; do not sort on unexposed fractions.
    second: Option<u32>,
    locator: Locator,
}

impl Entry {
    fn key(&self, kind: RecordType) -> (Reverse<Day>, Reverse<Option<u32>>, RecordType) {
        (Reverse(self.day), Reverse(self.second), kind)
    }
}

struct BaseKey {
    source: Source,
    window: (Day, Day),
    zone: TimeZone,
}

impl BaseKey {
    fn same(&self, other: &Self) -> bool {
        self.window == other.window
            && self.zone == other.zone
            && self.source.same_revision(&other.source)
    }
}

pub(super) struct KindIndex {
    source: Source,
    entries: Vec<Entry>,
}

impl KindIndex {
    fn build(key: &BaseKey, cancellation: &Cancellation) -> Result<Self, String> {
        cancellation.check()?;
        let source = key.source.clone();
        let mut entries = Vec::new();
        let mut seen = 0usize;
        let mut add = |locator, row: NativeRecord<'_>| -> Result<(), String> {
            seen += 1;
            if seen.is_multiple_of(CHECK_INTERVAL) {
                cancellation.check()?;
            }
            let day = row.day();
            if !(key.window.0..=key.window.1).contains(&day) {
                return Ok(());
            }
            let second = row.time(&key.zone).map(|time| {
                u32::from(time.hour() as u8) * 3600
                    + u32::from(time.minute() as u8) * 60
                    + u32::from(time.second() as u8)
            });
            entries.push(Entry {
                day,
                second,
                locator,
            });
            Ok(())
        };
        if key.window.0 <= key.window.1 {
            match &source {
                Source::Transactions(rows) => {
                    let start = rows.partition_point(|row| row.at.date() < key.window.0.0);
                    let end = rows.partition_point(|row| row.at.date() <= key.window.1.0);
                    for (i, row) in rows[start..end].iter().enumerate() {
                        add(Locator::Position(start + i), NativeRecord::Transaction(row))?;
                    }
                }
                Source::Meals(rows) => {
                    for (i, row) in rows.iter().enumerate() {
                        add(Locator::Position(i), NativeRecord::Meal(row))?;
                    }
                }
                Source::Weights(rows) => {
                    let start = rows.partition_point(|row| row.day < key.window.0);
                    let end = rows.partition_point(|row| row.day <= key.window.1);
                    for (i, row) in rows[start..end].iter().enumerate() {
                        add(Locator::Position(start + i), NativeRecord::Weight(row))?;
                    }
                }
                Source::Garmin(rows) => {
                    for (&day, row) in rows.range(key.window.0..=key.window.1) {
                        if !row.is_empty() {
                            add(Locator::Day(day), NativeRecord::Garmin(day, row))?;
                        }
                    }
                }
                Source::Events(rows) => {
                    for (i, row) in rows.indexed() {
                        if i.is_multiple_of(CHECK_INTERVAL) {
                            cancellation.check()?;
                        }
                        if let Some(row) = row {
                            add(Locator::Position(i), NativeRecord::Event(row))?;
                        }
                    }
                }
                Source::Drafts(rows) => {
                    for (i, row) in rows.iter().enumerate() {
                        add(Locator::Position(i), NativeRecord::Draft(row))?;
                    }
                }
            }
        }
        cancellation.check()?;
        let kind = source.kind();
        // IDs already live in the snapshot. Borrow them only for exact time
        // ties, never allocate a second copy per historical record.
        entries.sort_by(|a, b| {
            a.key(kind)
                .cmp(&b.key(kind))
                .then_with(|| source.get(a.locator).id().cmp(&source.get(b.locator).id()))
        });
        cancellation.check()?;
        Ok(Self { source, entries })
    }

    fn kind(&self) -> RecordType {
        self.source.kind()
    }

    pub(super) fn detail(&self, record: &RecordRef, day: Day) -> Option<NativeRecord<'_>> {
        // Only inspect this civil day. For duplicate visible event IDs,
        // preserve first-in-source order, independent of the displayed time.
        let start = self.entries.partition_point(|entry| entry.day > day);
        self.entries[start..]
            .iter()
            .take_while(|entry| entry.day == day)
            .filter(|entry| self.source.get(entry.locator).id() == record.id)
            .map(|entry| entry.locator)
            .min()
            .map(|locator| self.source.get(locator))
    }

    fn row(&self, position: usize) -> NativeRecord<'_> {
        self.source.get(self.entries[position].locator)
    }

    fn has_day(&self, day: Day) -> bool {
        let start = self.entries.partition_point(|entry| entry.day > day);
        self.entries
            .get(start)
            .is_some_and(|entry| entry.day == day)
    }
}

struct BaseSlot {
    key: BaseKey,
    value: Mutex<Option<Arc<KindIndex>>>,
}

struct MatchKey {
    kinds: Vec<Arc<KindIndex>>,
    needle: String,
    lang: Lang,
    weights_only: bool,
}

impl MatchKey {
    fn same(&self, other: &Self) -> bool {
        self.needle == other.needle
            && self.lang == other.lang
            && self.weights_only == other.weights_only
            && self.kinds.len() == other.kinds.len()
            && self
                .kinds
                .iter()
                .zip(&other.kinds)
                .all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

#[derive(Clone, Copy)]
struct RowRef {
    kind: usize,
    position: usize,
}

struct DayGroup {
    range: Range<usize>,
    summary: Mutex<Option<RecordDay>>,
}

pub(super) struct MatchIndex {
    kinds: Vec<Arc<KindIndex>>,
    rows: Vec<RowRef>,
    days: BTreeMap<Day, DayGroup>,
}

impl MatchIndex {
    fn build(key: &MatchKey, cancellation: &Cancellation) -> Result<Self, String> {
        cancellation.check()?;
        let kinds = key.kinds.clone();
        let weights = kinds.iter().find(|kind| kind.kind() == RecordType::Weight);
        let mut cursors = vec![0; kinds.len()];
        let mut rows = if key.needle.is_empty() && !key.weights_only {
            Vec::with_capacity(kinds.iter().map(|k| k.entries.len()).sum())
        } else {
            Vec::new()
        };
        let mut days = BTreeMap::<Day, DayGroup>::new();
        let mut visited = 0usize;
        // Merge the already ordered types. No per-query sort over the
        // history, and at most the six known types participate.
        while let Some((kind, entry)) = kinds
            .iter()
            .enumerate()
            .filter_map(|(kind, index)| index.entries.get(cursors[kind]).map(|entry| (kind, entry)))
            .min_by(|(a, entry_a), (b, entry_b)| {
                entry_a
                    .key(kinds[*a].kind())
                    .cmp(&entry_b.key(kinds[*b].kind()))
            })
        {
            let position = cursors[kind];
            cursors[kind] += 1;
            visited += 1;
            if visited.is_multiple_of(CHECK_INTERVAL) {
                cancellation.check()?;
            }
            if key.weights_only && !weights.is_some_and(|index| index.has_day(entry.day)) {
                continue;
            }
            if !key.needle.is_empty() && !kinds[kind].row(position).matches(&key.needle, key.lang) {
                continue;
            }
            let offset = rows.len();
            rows.push(RowRef { kind, position });
            days.entry(entry.day)
                .and_modify(|group| group.range.end = offset + 1)
                .or_insert_with(|| DayGroup {
                    range: offset..offset + 1,
                    summary: Mutex::new(None),
                });
        }
        cancellation.check()?;
        Ok(Self { kinds, rows, days })
    }

    fn entry(&self, row: RowRef) -> &Entry {
        &self.kinds[row.kind].entries[row.position]
    }

    fn native(&self, row: RowRef) -> NativeRecord<'_> {
        self.kinds[row.kind].row(row.position)
    }

    pub(super) fn range(&self, requested: (Day, Day)) -> Range<usize> {
        let start = self
            .rows
            .partition_point(|row| self.entry(*row).day > requested.1);
        let end = self
            .rows
            .partition_point(|row| self.entry(*row).day >= requested.0);
        start..end
    }

    pub(super) fn neighbors(&self, requested: (Day, Day)) -> (Option<Day>, Option<Day>) {
        let range = self.range(requested);
        let previous = self.rows.get(range.end).map(|row| self.entry(*row).day);
        let next = range
            .start
            .checked_sub(1)
            .map(|offset| self.entry(self.rows[offset]).day);
        (previous, next)
    }

    pub(super) fn page(&self, range: Range<usize>) -> impl Iterator<Item = NativeRecord<'_>> {
        self.rows[range].iter().map(|row| self.native(*row))
    }

    #[cfg(test)]
    pub(super) fn cached_days(&self) -> usize {
        self.days
            .values()
            .filter(|group| group.summary.lock().unwrap().is_some())
            .count()
    }

    pub(super) fn summary(
        &self,
        day: Day,
        cancellation: &Cancellation,
    ) -> Result<RecordDay, String> {
        cancellation.check()?;
        let Some(group) = self.days.get(&day) else {
            return project_day(day, &[], cancellation);
        };
        let mut cached = group
            .summary
            .lock()
            .map_err(|_| "record day cache unavailable")?;
        cancellation.check()?;
        if let Some(summary) = cached.as_ref() {
            return Ok(summary.clone());
        }
        // Match the old source-order accumulation (not the reverse timeline
        // order) for exact nutrition floating point and duplicate semantics.
        let mut ordered = self.rows[group.range.clone()].to_vec();
        ordered.sort_unstable_by_key(|row| (row.kind, self.entry(*row).locator));
        cancellation.check()?;
        let native: Vec<_> = ordered.into_iter().map(|row| self.native(row)).collect();
        let summary = project_day(day, &native, cancellation)?;
        cancellation.check()?;
        *cached = Some(summary.clone());
        Ok(summary)
    }
}

struct MatchSlot {
    key: MatchKey,
    value: Mutex<Option<Arc<MatchIndex>>>,
}

#[derive(Default)]
struct Slots {
    bases: VecDeque<Arc<BaseSlot>>,
    matches: VecDeque<Arc<MatchSlot>>,
}

/// Engine-local bounded LRU. Only inexpensive slot selection holds the shared
/// lock. Concurrent equivalent work shares one individual's cache lock, and
/// cancelled computations never publish a partial index.
#[derive(Clone, Default)]
pub(super) struct ProjectionCache(Arc<Mutex<Slots>>);

impl PartialEq for ProjectionCache {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl ProjectionCache {
    pub(super) fn kind(
        &self,
        source: Source,
        window: (Day, Day),
        zone: TimeZone,
        cancellation: &Cancellation,
    ) -> Result<Arc<KindIndex>, String> {
        cancellation.check()?;
        let key = BaseKey {
            source,
            window,
            zone,
        };
        let slot = {
            let mut slots = self
                .0
                .lock()
                .map_err(|_| "record index cache unavailable")?;
            let position = slots.bases.iter().position(|slot| slot.key.same(&key));
            let slot = if let Some(position) = position {
                slots.bases.remove(position).expect("known cache position")
            } else {
                // Do not retain many full historical source revisions after
                // a write/restore. Worker-owned Arc values survive eviction;
                // alternate scopes on the same source remain reusable.
                let kind = key.source.kind();
                let current =
                    |source: &Source| source.kind() != kind || source.same_revision(&key.source);
                slots.bases.retain(|slot| current(&slot.key.source));
                slots
                    .matches
                    .retain(|slot| slot.key.kinds.iter().all(|index| current(&index.source)));
                Arc::new(BaseSlot {
                    key,
                    value: Mutex::new(None),
                })
            };
            slots.bases.push_back(slot.clone());
            if slots.bases.len() > BASE_LIMIT {
                slots.bases.pop_front();
            }
            slot
        };
        let mut value = slot
            .value
            .lock()
            .map_err(|_| "record type cache unavailable")?;
        cancellation.check()?;
        if let Some(index) = value.as_ref() {
            return Ok(index.clone());
        }
        let index = Arc::new(KindIndex::build(&slot.key, cancellation)?);
        cancellation.check()?;
        *value = Some(index.clone());
        Ok(index)
    }

    pub(super) fn matching(
        &self,
        mut kinds: Vec<Arc<KindIndex>>,
        needle: String,
        lang: Lang,
        weights_only: bool,
        cancellation: &Cancellation,
    ) -> Result<Arc<MatchIndex>, String> {
        cancellation.check()?;
        kinds.sort_unstable_by_key(|kind| kind.kind());
        let key = MatchKey {
            kinds,
            needle,
            lang,
            weights_only,
        };
        let slot = {
            let mut slots = self
                .0
                .lock()
                .map_err(|_| "record index cache unavailable")?;
            let position = slots.matches.iter().position(|slot| slot.key.same(&key));
            let slot = position
                .and_then(|position| slots.matches.remove(position))
                .unwrap_or_else(|| {
                    Arc::new(MatchSlot {
                        key,
                        value: Mutex::new(None),
                    })
                });
            slots.matches.push_back(slot.clone());
            if slots.matches.len() > MATCH_LIMIT {
                slots.matches.pop_front();
            }
            slot
        };
        let mut value = slot
            .value
            .lock()
            .map_err(|_| "record match cache unavailable")?;
        cancellation.check()?;
        if let Some(index) = value.as_ref() {
            return Ok(index.clone());
        }
        let index = Arc::new(MatchIndex::build(&slot.key, cancellation)?);
        cancellation.check()?;
        *value = Some(index.clone());
        Ok(index)
    }
}
