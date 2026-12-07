//! Grant-scoped projection of the same saved records and pending drafts as the
//! native timeline. The native repositories retain all write authority.
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use crate::{
    data::{capture, clock, extensions, finance, garmin, meals, weights},
    domain::{
        capture::Status,
        meal::{Day, Meal, MealSlot},
        recognition::Lang,
        weight::Weight,
    },
    i18n::s,
    pages::record_actions,
};
use jiff::{Timestamp, civil::Time, tz::TimeZone};
use navi_extensions::{
    GarminDayInput, Manifest, Page, PageRequest, PendingDraftsResult, RecordDateSpan, RecordDay,
    RecordDaySpending, RecordDaysResult, RecordGarminStatus, RecordIndex, RecordOrigin,
    RecordPosting, RecordRef, RecordRow, RecordSummary, RecordType, RecordsResult,
    ReviewGarminSync, Scope,
};
use navi_finance::{
    currency::Currency,
    holdings::Book,
    journal::{Source, Transaction},
    review::{self as finance_review, FlowKind},
};
use navi_health::garmin::GarminDay;

#[derive(Clone, PartialEq)]
struct DraftIndex {
    id: String,
    day: Day,
    at_ms: i64,
    status: Status,
    count: u32,
}

/// Keep actual native data (not a truncated page) in the scheduler's freshness
/// key. Drafts only need their public index; the unsent input/transcript is not
/// part of this capability. Changes to quotes/trades can change transaction UI.
#[derive(Clone, PartialEq)]
pub(in crate::data::extensions) struct RecordSnapshot {
    rows: Vec<NativeRecord>,
    zone: TimeZone,
    lang: Lang,
    holdings: Option<Rc<Book>>,
    first: Day,
    last: Day,
    today: Day,
    kinds: Vec<RecordType>,
    day_index: bool,
    garmin: Option<GarminIndex>,
}

#[derive(Clone, PartialEq)]
struct GarminIndex {
    connected: bool,
    coverage: garmin::ReviewCoverage,
    earliest: Option<Day>,
    state: ReviewGarminSync,
}

impl GarminIndex {
    fn current() -> Self {
        Self {
            connected: garmin::connected(),
            coverage: garmin::review_coverage(),
            earliest: garmin::coverage_bounds().map(|(from, _)| from),
            state: garmin::projected_sync_state(garmin::sync_state(), garmin::progress()),
        }
    }

    fn status(
        &self,
        requested: (Day, Day),
        authorized: (Day, Day),
        today: Day,
    ) -> RecordGarminStatus {
        let anchor = self.earliest.unwrap_or(today);
        let to = anchor.plus_days(-1).min(authorized.1);
        let from = to
            .plus_days(-89)
            .max(authorized.0)
            .max(garmin::sync_floor(today));
        let earlier = (from <= to).then(|| RecordDateSpan {
            from: from.to_string(),
            to: to.to_string(),
        });
        RecordGarminStatus {
            connected: self.connected,
            covered: self.coverage.covers(requested.0, requested.1, today),
            sync_supported: requested.1.days_since(requested.0) < 90
                && garmin::review_sync_supported(requested.0, requested.1, today),
            state: self.state.clone(),
            earlier,
        }
    }
}

#[derive(Clone, PartialEq)]
enum NativeRecord {
    Transaction(Transaction),
    Meal(Meal),
    Weight(Weight),
    Garmin(Day, GarminDay),
    Event(extensions::EventRecord),
    Draft(DraftIndex),
}

fn local_time(ms: i64, zone: &TimeZone) -> Time {
    Timestamp::from_millisecond(ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(zone.clone())
        .time()
}

fn label(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect()
}

fn origin(kind: &str, detail: Option<String>, version: Option<String>) -> RecordOrigin {
    RecordOrigin {
        kind: kind.into(),
        detail,
        version,
    }
}
fn optional_label(value: &str) -> Option<String> {
    (!value.trim().is_empty() && value.len() <= 2048 && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
}
fn transaction_origin(source: &Source) -> RecordOrigin {
    match source {
        Source::Manual => origin("manual", None, None),
        Source::Statement { provider, .. } => origin("statement", optional_label(provider), None),
        Source::Recognition {
            model,
            prompt_version,
        } => origin(
            "recognition",
            optional_label(model),
            optional_label(prompt_version),
        ),
        Source::Extension { id, version } => {
            origin("extension", Some(id.clone()), Some(version.clone()))
        }
        Source::BalanceCheck => origin("balance-check", None, None),
        Source::Investment { trade_id } => origin("investment", Some(trade_id.clone()), None),
    }
}
fn meal_origin(meal: &Meal) -> RecordOrigin {
    if let Some(receipt) = &meal.extension_origin {
        origin(
            "extension",
            Some(receipt.id.clone()),
            Some(receipt.version.clone()),
        )
    } else if meal.model.is_some() || meal.prompt_version.is_some() {
        origin(
            "recognition",
            meal.model.as_deref().and_then(optional_label),
            meal.prompt_version.as_deref().and_then(optional_label),
        )
    } else {
        origin("manual", None, None)
    }
}

impl NativeRecord {
    fn day(&self) -> Day {
        match self {
            Self::Transaction(row) => Day(row.at.date()),
            Self::Meal(row) => row.day,
            Self::Weight(row) => row.day,
            Self::Garmin(day, _) => *day,
            Self::Event(row) => row.day,
            Self::Draft(row) => row.day,
        }
    }
    fn kind(&self) -> RecordType {
        match self {
            Self::Transaction(_) => RecordType::Transaction,
            Self::Meal(_) => RecordType::Meal,
            Self::Weight(_) => RecordType::Weight,
            Self::Garmin(..) => RecordType::Garmin,
            Self::Event(_) => RecordType::Event,
            Self::Draft(_) => RecordType::Draft,
        }
    }
    fn reference(&self) -> RecordRef {
        RecordRef {
            kind: self.kind(),
            id: match self {
                Self::Transaction(row) => row.id.clone(),
                Self::Meal(row) => row.id.clone(),
                Self::Event(row) => row.id.clone(),
                Self::Draft(row) => row.id.clone(),
                Self::Weight(_) | Self::Garmin(..) => self.day().to_string(),
            },
            day: self.day().to_string(),
        }
    }
    fn time(&self, zone: &TimeZone) -> Option<Time> {
        match self {
            Self::Transaction(row) => Some(row.at.time()),
            Self::Meal(row) => Some(local_time(row.logged_at_ms, zone)),
            Self::Weight(row) => Some(local_time(row.logged_at_ms, zone)),
            Self::Garmin(..) => None,
            Self::Event(row) => Some(local_time(row.at_ms, zone)),
            Self::Draft(row) => Some(local_time(row.at_ms, zone)),
        }
    }
    fn wire_time(&self, zone: &TimeZone) -> Option<String> {
        self.time(zone)
            .map(|t| format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second()))
    }
    fn title(&self) -> String {
        let title = match self {
            Self::Transaction(row) => crate::pages::finance::transaction_title(row),
            Self::Meal(row) => crate::pages::today::meal_title(row),
            Self::Weight(_) => s().weight.to_owned(),
            Self::Garmin(..) => s().garmin.to_owned(),
            Self::Event(row) => row.name.clone(),
            Self::Draft(row) => match row.status {
                Status::Editing => s().capture_prompt,
                Status::Analyzing => s().capture_reading,
                Status::Ready => s().capture_review,
                Status::Failed => s().capture_failed,
            }
            .to_owned(),
        };
        label(&title)
    }
    fn matches(&self, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        let contains = |text: &str| text.to_lowercase().contains(needle);
        match self {
            Self::Transaction(row) => {
                contains(&row.payee)
                    || contains(&row.note)
                    || row.postings.iter().any(|p| contains(p.account.as_str()))
            }
            Self::Meal(row) => {
                row.title.as_deref().is_some_and(contains)
                    || row.foods.iter().any(|f| contains(&f.name))
            }
            Self::Event(row) => contains(&row.name) || contains(&row.extension_name),
            // A draft never exposes the owner's unsent text or transcript.
            Self::Weight(_) | Self::Garmin(..) | Self::Draft(_) => contains(&self.title()),
        }
    }
    fn project(&self, zone: &TimeZone) -> RecordRow {
        let record = self.reference();
        let summary = match self {
            Self::Transaction(row) => RecordSummary::Transaction {
                postings: row
                    .own_postings()
                    .take(8)
                    .map(|p| RecordPosting {
                        account: p.account.as_str().into(),
                        currency: p.account.currency().to_string(),
                        minor: p.amount.to_string(),
                    })
                    .collect(),
                posting_count: row.own_postings().count() as u32,
                source: transaction_origin(&row.source),
            },
            Self::Meal(row) => RecordSummary::Meal {
                slot: match row.slot {
                    MealSlot::Breakfast => "breakfast",
                    MealSlot::Lunch => "lunch",
                    MealSlot::Dinner => "dinner",
                    MealSlot::Snack => "snack",
                }
                .into(),
                kcal: row.total().kcal,
                food_count: row.foods.len() as u32,
                has_photo: row.photo.is_some(),
                source: meal_origin(row),
            },
            Self::Weight(row) => RecordSummary::Weight { kg: row.kg },
            Self::Garmin(day, row) => {
                let mut summary = crate::data::ext_inputs::garmin_day(*day, row.clone())
                    .unwrap_or_else(|| GarminDayInput {
                        day: day.to_string(),
                        ..Default::default()
                    });
                summary.sanitize();
                RecordSummary::Garmin { summary }
            }
            Self::Event(row) => RecordSummary::Event {
                owner: row.extension_id.clone(),
                kind: row.recorded_kind().clone(),
                value: row.value,
            },
            Self::Draft(row) => RecordSummary::Draft {
                status: match row.status {
                    Status::Editing => "editing",
                    Status::Analyzing => "analyzing",
                    Status::Ready => "ready",
                    Status::Failed => "failed",
                }
                .into(),
                record_count: row.count,
            },
        };
        let time = self.wire_time(zone);
        RecordRow {
            actions: record_actions::available(&record),
            record,
            time,
            title: self.title(),
            summary,
        }
    }
}

fn authorized_window(manifest: &Manifest, scope: &Scope, today: Day) -> Option<(Day, Day)> {
    let spec = manifest.inputs.records.as_ref()?;
    let mut first = today.plus_days(1 - i32::from(spec.days));
    let mut last = today;
    if let Scope::Review { from, to } = scope {
        first = first.max(from.parse::<Day>().ok()?);
        last = last.min(to.parse::<Day>().ok()?);
    }
    Some((first, last))
}

/// Resolve only the photo of a meal that this record-reading provider may see.
/// The URI stays in native UI; it never crosses the TypeScript capability API.
pub(crate) fn record_photo(
    manifest: &Manifest,
    scope: &Scope,
    record: &RecordRef,
) -> Option<String> {
    if record.kind != RecordType::Meal
        || record.check().is_err()
        || !manifest
            .inputs
            .records
            .as_ref()?
            .kinds
            .contains(&RecordType::Meal)
    {
        return None;
    }
    let (first, last) = authorized_window(manifest, scope, clock::today())?;
    let meal = meals::get(&record.id)?;
    (meal.day.to_string() == record.day && (first..=last).contains(&meal.day))
        .then_some(meal.photo)
        .flatten()
}

/// One declared date window; the kernel independently checks every requested
/// range, kind, and command. No ungranted category is loaded into this index.
pub(in crate::data::extensions) fn snapshot(
    manifest: &Manifest,
    scope: &Scope,
) -> Option<RecordSnapshot> {
    let spec = manifest.inputs.records.as_ref()?;
    let zone = clock::zone();
    let today = clock::today();
    let (first, last) = authorized_window(manifest, scope, today)?;
    let allowed = |day: Day| (first..=last).contains(&day);
    let mut rows = Vec::new();
    let has = |kind| spec.kinds.contains(&kind);
    if has(RecordType::Transaction) {
        rows.extend(
            finance::transactions_snapshot()
                .iter()
                .filter(|t| allowed(Day(t.at.date())))
                .cloned()
                .map(NativeRecord::Transaction),
        );
    }
    if has(RecordType::Meal) {
        rows.extend(
            meals::all()
                .into_iter()
                .filter(|m| allowed(m.day))
                .map(NativeRecord::Meal),
        );
    }
    if has(RecordType::Weight) {
        rows.extend(
            weights::all()
                .into_iter()
                .filter(|w| allowed(w.day))
                .map(NativeRecord::Weight),
        );
    }
    if has(RecordType::Garmin) {
        rows.extend(
            garmin::all()
                .into_iter()
                .filter(|(day, row)| allowed(*day) && !row.is_empty())
                .map(|(day, row)| NativeRecord::Garmin(day, row)),
        );
    }
    if has(RecordType::Event) {
        rows.extend(
            extensions::events()
                .into_iter()
                .filter(|e| allowed(e.day))
                .map(NativeRecord::Event),
        );
    }
    if has(RecordType::Draft) {
        rows.extend(capture::all().into_iter().filter_map(|draft| {
            let day = clock::day_of(draft.created_at_ms);
            allowed(day).then_some(NativeRecord::Draft(DraftIndex {
                id: draft.id,
                day,
                at_ms: draft.created_at_ms,
                status: draft.status,
                count: draft.records.len() as u32,
            }))
        }));
    }
    Some(RecordSnapshot {
        rows,
        zone,
        lang: s().lang,
        holdings: has(RecordType::Transaction).then(finance::holdings_snapshot),
        first,
        last,
        today,
        kinds: spec.kinds.clone(),
        day_index: spec.day_index,
        garmin: (spec.day_index && has(RecordType::Garmin)).then(GarminIndex::current),
    })
}

fn parse_range(from: &str, to: &str, authorized: (Day, Day)) -> Result<(Day, Day), String> {
    let first = from.parse::<Day>().map_err(|_| "invalid record start")?;
    let last = to.parse::<Day>().map_err(|_| "invalid record end")?;
    if first.to_string() != from
        || last.to_string() != to
        || first > last
        || first < authorized.0
        || last > authorized.1
    {
        return Err("record interval outside authorized dates".into());
    }
    Ok((first, last))
}

fn project_day(day: Day, rows: &[&NativeRecord]) -> Result<RecordDay, String> {
    let mut ledger = Vec::new();
    let mut kcal = None;
    let mut weight_kg = None;
    let mut garmin = false;
    for row in rows {
        match row {
            NativeRecord::Transaction(row) => ledger.push(row.clone()),
            NativeRecord::Meal(row) => *kcal.get_or_insert(0.0) += row.total().kcal,
            NativeRecord::Weight(row) => weight_kg = Some(row.kg),
            NativeRecord::Garmin(..) => garmin = true,
            NativeRecord::Event(_) | NativeRecord::Draft(_) => {}
        }
    }
    let spending = Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let flow = finance_review::flow_in(&ledger, day.0, day.0, currency, FlowKind::Spending);
            (flow.records > 0).then(|| RecordDaySpending {
                currency: currency.code().into(),
                minor: flow.total.to_string(),
            })
        })
        .collect();
    Ok(RecordDay {
        day: day.to_string(),
        records: u32::try_from(rows.len()).map_err(|_| "record count exceeds limit")?,
        spending,
        kcal,
        weight_kg,
        garmin,
    })
}

impl RecordSnapshot {
    fn range(&self, from: &str, to: &str) -> Result<(Day, Day), String> {
        parse_range(from, to, (self.first, self.last))
    }

    fn matching(
        &self,
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
    ) -> Result<Vec<&NativeRecord>, String> {
        if kinds.is_empty()
            || kinds
                .iter()
                .enumerate()
                .any(|(index, kind)| !self.kinds.contains(kind) || kinds[..index].contains(kind))
        {
            return Err("record kinds outside authorized scope".into());
        }
        if weights_only
            && (!self.day_index
                || kinds.len() != 2
                || !kinds.contains(&RecordType::Weight)
                || !kinds.contains(&RecordType::Garmin))
        {
            return Err("weights-only records require the declared Weight and Garmin index".into());
        }
        let weight_days: BTreeSet<_> = if weights_only {
            self.rows
                .iter()
                .filter(|row| row.kind() == RecordType::Weight)
                .map(NativeRecord::day)
                .collect()
        } else {
            BTreeSet::new()
        };
        let needle = search.unwrap_or_default().trim().to_lowercase();
        Ok(self
            .rows
            .iter()
            .filter(|row| {
                kinds.contains(&row.kind())
                    && (!weights_only || weight_days.contains(&row.day()))
                    && row.matches(&needle)
            })
            .collect())
    }

    fn ordered_page<'a>(
        &self,
        mut matching: Vec<&'a NativeRecord>,
        page: &PageRequest,
    ) -> Result<(u32, Vec<&'a NativeRecord>), String> {
        page.check()?;
        matching.sort_by_cached_key(|row| {
            (
                Reverse(row.day()),
                Reverse(row.wire_time(&self.zone)),
                row.kind(),
                row.reference().id,
            )
        });
        let total = u32::try_from(matching.len()).map_err(|_| "record count exceeds limit")?;
        let items = matching
            .into_iter()
            .skip(page.offset as usize)
            .take(usize::from(page.limit))
            .collect();
        Ok((total, items))
    }

    fn index(
        &self,
        requested: (Day, Day),
        kinds: &[RecordType],
        matching: &[&NativeRecord],
        days: Vec<Day>,
    ) -> Result<RecordIndex, String> {
        let mut groups: BTreeMap<_, Vec<&NativeRecord>> =
            days.iter().copied().map(|day| (day, Vec::new())).collect();
        let mut previous = None;
        let mut next = None;
        for &row in matching {
            let day = row.day();
            if day < requested.0 {
                previous = Some(previous.map_or(day, |old: Day| old.max(day)));
            } else if day > requested.1 {
                next = Some(next.map_or(day, |old: Day| old.min(day)));
            }
            if let Some(rows) = groups.get_mut(&day) {
                rows.push(row);
            }
        }
        let days = days
            .into_iter()
            .map(|day| project_day(day, &groups[&day]))
            .collect::<Result<_, _>>()?;
        let garmin = if kinds.contains(&RecordType::Garmin) {
            Some(
                self.garmin
                    .as_ref()
                    .ok_or("Garmin index unavailable")?
                    .status(requested, (self.first, self.last), self.today),
            )
        } else {
            None
        };
        Ok(RecordIndex {
            days,
            previous: previous.map(|day| day.to_string()),
            next: next.map(|day| day.to_string()),
            garmin,
        })
    }

    pub(super) fn query(
        &self,
        from: &str,
        to: &str,
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
        page: &PageRequest,
    ) -> Result<RecordsResult, String> {
        let requested = self.range(from, to)?;
        let matching = self.matching(kinds, search, weights_only)?;
        let selected = matching
            .iter()
            .copied()
            .filter(|row| (requested.0..=requested.1).contains(&row.day()))
            .collect();
        let (total, native) = self.ordered_page(selected, page)?;
        let index = if self.day_index && !kinds.contains(&RecordType::Draft) {
            let mut days = Vec::new();
            for row in &native {
                let day = row.day();
                if days.last().copied() != Some(day) {
                    days.push(day);
                }
            }
            Some(self.index(requested, kinds, &matching, days)?)
        } else {
            None
        };
        let items = native
            .into_iter()
            .map(|row| row.project(&self.zone))
            .collect();
        Ok(RecordsResult {
            from: from.into(),
            to: to.into(),
            kinds: kinds.to_vec(),
            page: Page {
                offset: page.offset,
                limit: page.limit,
                total,
                items,
            },
            index,
        })
    }

    pub(super) fn detail(&self, record: &RecordRef) -> Result<RecordRow, String> {
        let row = self
            .rows
            .iter()
            .find(|row| &row.reference() == record)
            .ok_or("record no longer available")?;
        Ok(row.project(&self.zone))
    }

    pub(super) fn days(
        &self,
        from: &str,
        to: &str,
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
    ) -> Result<RecordDaysResult, String> {
        if !self.day_index || kinds.contains(&RecordType::Draft) {
            return Err("record calendar requires the declared confirmed-record index".into());
        }
        let requested = self.range(from, to)?;
        if requested.1.days_since(requested.0) >= 42 {
            return Err("record calendar requires at most 42 inclusive days".into());
        }
        let matching = self.matching(kinds, search, weights_only)?;
        let days = (0..=requested.1.days_since(requested.0))
            .map(|offset| requested.0.plus_days(offset))
            .collect();
        Ok(RecordDaysResult {
            from: from.into(),
            to: to.into(),
            kinds: kinds.to_vec(),
            index: self.index(requested, kinds, &matching, days)?,
        })
    }

    pub(super) fn pending_drafts(&self, page: &PageRequest) -> Result<PendingDraftsResult, String> {
        if !self.day_index || !self.kinds.contains(&RecordType::Draft) {
            return Err("pending drafts require the declared Draft index".into());
        }
        let selected = self
            .rows
            .iter()
            .filter(|row| row.kind() == RecordType::Draft)
            .collect();
        let (total, rows) = self.ordered_page(selected, page)?;
        Ok(PendingDraftsResult {
            page: Page {
                offset: page.offset,
                limit: page.limit,
                total,
                items: rows
                    .into_iter()
                    .map(|row| row.project(&self.zone))
                    .collect(),
            },
        })
    }
}

/// Explicit native owner command, never a query side effect. Recheck exact
/// authorized dates and the live connection before enqueuing a forced retry.
pub(super) fn sync_garmin(
    manifest: &Manifest,
    scope: &Scope,
    from: &str,
    to: &str,
) -> Result<(), String> {
    let spec = manifest
        .inputs
        .records
        .as_ref()
        .ok_or("record index unavailable")?;
    if !spec.day_index || !spec.kinds.contains(&RecordType::Garmin) {
        return Err("record Garmin sync requires the declared Garmin index".into());
    }
    let today = clock::today();
    let (from, to) = parse_range(
        from,
        to,
        authorized_window(manifest, scope, today).ok_or("record scope unavailable")?,
    )?;
    if to.days_since(from) >= 90 || !garmin::review_sync_supported(from, to, today) {
        return Err("record Garmin sync range is unsupported".into());
    }
    if !garmin::connected() || garmin::sync_state() == garmin::SyncState::Syncing {
        return Err("record Garmin sync is no longer available".into());
    }
    garmin::request_range(from, to, true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::nutrition::{Food, FoodSource, Nutrients};
    use navi_extensions::Scope;
    use navi_finance::{
        account::{Account, AccountKind},
        journal::{self, Entry},
    };
    use nsh_core::{prelude::*, storage::Storage};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use serde_json::json;

    fn reader(index: bool) -> Manifest {
        Manifest::parse(&json!({
            "id":"record-index-test","name":"Record index fixture","version":"1","api":"3",
            "slots":["extension-page"],"permissions":["read-records"],
            "inputs":{"records":{"days":100,"kinds":["transaction","meal","weight","garmin","draft"],"day_index":index}}
        }).to_string()).unwrap()
    }

    fn timestamp(day: Day, hour: i8) -> i64 {
        day.0
            .at(hour, 0, 0, 0)
            .to_zoned_datetime(clock::zone())
            .unwrap()
            .timestamp()
            .as_millisecond()
    }

    fn spending(id: &str, day: Day, amount: i64, currency: Currency, payee: &str) {
        let cash = Account::new_in(AccountKind::Assets, "Fixture cash", currency).unwrap();
        let expense = Account::new_in(AccountKind::Expenses, "Fixture expense", currency).unwrap();
        let mut entry = journal::spend(
            Entry {
                id: id.into(),
                at: day.0.at(12, 0, 0, 0),
                payee: payee.into(),
                note: String::new(),
                source: Source::Manual,
            },
            &cash,
            &expense,
            amount.abs(),
        )
        .unwrap();
        if amount < 0 {
            for posting in &mut entry.postings {
                posting.amount = -posting.amount;
            }
        }
        finance::save(entry).unwrap();
    }

    fn meal(id: &str, day: Day, title: &str, kcal: f64) {
        meals::save(Meal {
            id: id.into(),
            day,
            logged_at_ms: timestamp(day, 13),
            slot: MealSlot::Lunch,
            title: Some(title.into()),
            foods: vec![Food {
                id: 1,
                name: title.into(),
                grams: 100.0,
                per_100g: Nutrients::new(kcal, 1.0, 1.0, 1.0),
                source: FoodSource::Manual,
                confidence: None,
                estimated_grams: None,
            }],
            photo: None,
            model: None,
            prompt_version: None,
            extension_origin: None,
        })
        .unwrap();
    }

    fn garmin_day(day: Day, steps: u32) {
        let body = serde_json::to_string(&GarminDay {
            day: day.to_string(),
            steps: Some(steps),
            ..Default::default()
        })
        .unwrap();
        crate::data::db::with(|connection| {
            connection.execute(
                "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,?3)",
                rusqlite::params![day.to_string(), body, clock::now_ms()],
            )
        })
        .unwrap()
        .unwrap();
    }

    fn draft(id: &str, day: Day) {
        let mut draft = capture::new();
        draft.id = id.into();
        draft.created_at_ms = timestamp(day, 10);
        draft.input = "Unsent private fixture input".into();
        draft.correction = "Private correction".into();
        capture::put(draft).unwrap();
    }

    #[component]
    fn Probe() -> impl IntoElement {
        use RecordType as Kind;
        crate::data::db::open().unwrap();
        finance::load().unwrap();
        let today = clock::today();
        let focus = today.plus_days(-3);
        let first = today.plus_days(-99);
        for index in 0..16 {
            spending(
                &format!("txn-{index:02}"),
                focus,
                100,
                Currency::CNY,
                if index < 2 { "Tea" } else { "Lunch" },
            );
        }
        spending("huge", focus, i64::MAX, Currency::CNY, "Wide");
        spending("extra", focus, 1, Currency::CNY, "Wide");
        spending("usd", focus, 200, Currency::USD, "Foreign");
        spending("refund", focus, -50, Currency::USD, "Foreign refund");
        let earlier = today.plus_days(-10);
        let later = today.plus_days(-1);
        spending("earlier", earlier, 10, Currency::CNY, "Tea");
        spending("later", later, 20, Currency::CNY, "Tea");
        meal("meal-tea", focus, "Tea", 300.0);
        meal("meal-lunch", focus, "Lunch", 200.0);
        assert!(weights::set(today.plus_days(-5), 71.0));
        assert!(weights::set(focus, 70.0));
        garmin_day(focus, 6000);
        garmin_day(today.plus_days(-4), 3000);
        garmin::load();
        draft("draft-recent", focus);
        draft("draft-old", today.plus_days(-80));
        draft("draft-outside", today.plus_days(-120));

        let manifest = reader(true);
        let snap = snapshot(&manifest, &Scope::Page).unwrap();
        let kinds = [Kind::Transaction, Kind::Meal, Kind::Weight, Kind::Garmin];
        let focused = focus.to_string();
        let result = snap
            .query(
                &focused,
                &focused,
                &kinds,
                None,
                false,
                &PageRequest {
                    offset: 0,
                    limit: 2,
                },
            )
            .unwrap();
        result.check().unwrap();
        assert_eq!(result.page.total, 24);
        assert_eq!(result.page.items.len(), 2);
        let index = result.index.unwrap();
        assert_eq!(index.previous, Some(today.plus_days(-4).to_string()));
        assert_eq!(index.next, Some(later.to_string()));
        assert_eq!(index.days.len(), 1);
        let day = &index.days[0];
        assert_eq!(day.records, 24);
        assert_eq!(day.kcal, Some(500.0));
        assert_eq!(day.weight_kg, Some(70.0));
        assert!(day.garmin);
        assert_eq!(
            day.spending,
            vec![
                RecordDaySpending {
                    currency: "CNY".into(),
                    minor: (i128::from(i64::MAX) + 1601).to_string()
                },
                RecordDaySpending {
                    currency: "USD".into(),
                    minor: "150".into()
                },
            ]
        );
        let tail = snap
            .query(
                &focused,
                &focused,
                &kinds,
                None,
                false,
                &PageRequest {
                    offset: 22,
                    limit: 2,
                },
            )
            .unwrap();
        tail.check().unwrap();
        assert_eq!(tail.index.unwrap().days, vec![day.clone()]);
        let empty = snap
            .query(
                &focused,
                &focused,
                &kinds,
                None,
                false,
                &PageRequest {
                    offset: 24,
                    limit: 2,
                },
            )
            .unwrap();
        assert!(empty.index.unwrap().days.is_empty());
        let status = index.garmin.unwrap();
        assert!(!status.connected && !status.covered && status.sync_supported);
        assert_eq!(status.state, ReviewGarminSync::Idle);
        assert_eq!(
            status.earlier,
            Some(RecordDateSpan {
                from: today.plus_days(-94).to_string(),
                to: today.plus_days(-5).to_string(),
            })
        );

        let searched = snap
            .query(
                &focused,
                &focused,
                &kinds,
                Some(" tea "),
                false,
                &PageRequest {
                    offset: 0,
                    limit: 1,
                },
            )
            .unwrap();
        searched.check().unwrap();
        let searched_index = searched.index.unwrap();
        assert_eq!(searched_index.previous, Some(earlier.to_string()));
        assert_eq!(searched_index.next, Some(later.to_string()));
        let searched_day = &searched_index.days[0];
        assert_eq!(searched_day.records, 3);
        assert_eq!(searched_day.kcal, Some(300.0));
        assert_eq!(searched_day.weight_kg, None);
        assert!(!searched_day.garmin);
        assert_eq!(
            searched_day.spending,
            vec![RecordDaySpending {
                currency: "CNY".into(),
                minor: "200".into()
            }]
        );

        let body = [Kind::Weight, Kind::Garmin];
        let start = today.plus_days(-5).to_string();
        let end = today.plus_days(-2).to_string();
        let filtered = snap
            .query(
                &start,
                &end,
                &body,
                None,
                true,
                &PageRequest {
                    offset: 0,
                    limit: 16,
                },
            )
            .unwrap();
        filtered.check().unwrap();
        assert_eq!(filtered.page.total, 3);
        let body_index = filtered.index.unwrap();
        assert_eq!(
            body_index
                .days
                .iter()
                .map(|day| day.day.clone())
                .collect::<Vec<_>>(),
            [focused.clone(), start.clone()]
        );
        assert!(body_index.days[0].garmin);
        assert!(!body_index.days[1].garmin);
        let calendar = snap.days(&start, &end, &body, None, true).unwrap();
        calendar.check().unwrap();
        assert_eq!(calendar.index.days.len(), 4);
        let blank = &calendar.index.days[1];
        assert_eq!(blank.day, today.plus_days(-4).to_string());
        assert_eq!(blank.records, 0);
        assert_eq!(blank.kcal, None);
        assert_eq!(blank.weight_kg, None);
        assert!(blank.spending.is_empty() && !blank.garmin);
        let search_garmin = snap
            .days(&start, &end, &body, Some("Garmin"), true)
            .unwrap();
        assert_eq!(search_garmin.index.days[2].records, 1);
        assert!(search_garmin.index.days[2].garmin);
        assert_eq!(search_garmin.index.days[2].weight_kg, None);
        assert!(
            snap.days(&start, &end, &[Kind::Weight], None, true)
                .is_err()
        );
        assert!(
            snap.days(&first.to_string(), &today.to_string(), &body, None, false)
                .is_err()
        );
        let legacy = snapshot(&reader(false), &Scope::Page).unwrap();
        assert!(
            legacy
                .query(
                    &focused,
                    &focused,
                    &kinds,
                    None,
                    false,
                    &PageRequest {
                        offset: 0,
                        limit: 2
                    }
                )
                .unwrap()
                .index
                .is_none()
        );
        assert!(legacy.days(&start, &end, &body, None, false).is_err());
        assert!(
            legacy
                .pending_drafts(&PageRequest {
                    offset: 0,
                    limit: 2
                })
                .is_err()
        );

        let drafts = snap
            .pending_drafts(&PageRequest {
                offset: 0,
                limit: 1,
            })
            .unwrap();
        drafts.check().unwrap();
        assert_eq!(drafts.page.total, 2);
        assert_eq!(drafts.page.items[0].record.id, "draft-recent");
        let old = snap
            .pending_drafts(&PageRequest {
                offset: 1,
                limit: 1,
            })
            .unwrap();
        assert_eq!(old.page.items[0].record.id, "draft-old");
        let wire = serde_json::to_string(&old).unwrap();
        assert!(
            !wire.contains("Unsent private fixture input") && !wire.contains("Private correction")
        );
        let mixed = snap
            .query(
                &focused,
                &focused,
                &[Kind::Draft],
                None,
                false,
                &PageRequest {
                    offset: 0,
                    limit: 16,
                },
            )
            .unwrap();
        assert!(mixed.index.is_none());
        assert_eq!(
            snap.detail(&old.page.items[0].record).unwrap(),
            old.page.items[0]
        );

        let scope = Scope::Review {
            from: today.plus_days(-4).to_string(),
            to: today.plus_days(-2).to_string(),
        };
        let scoped = snapshot(&manifest, &scope).unwrap();
        assert_eq!(
            scoped
                .pending_drafts(&PageRequest {
                    offset: 0,
                    limit: 16
                })
                .unwrap()
                .page
                .total,
            1
        );
        assert!(
            scoped
                .query(
                    &earlier.to_string(),
                    &focused,
                    &kinds,
                    None,
                    false,
                    &PageRequest {
                        offset: 0,
                        limit: 16
                    }
                )
                .is_err()
        );
        let exact = scoped
            .days(&focused, &focused, &[Kind::Transaction], None, false)
            .unwrap();
        assert_eq!(exact.index.previous, None);
        assert_eq!(exact.index.next, None);
        assert!(scoped.detail(&old.page.items[0].record).is_err());
        assert!(sync_garmin(&manifest, &scope, &earlier.to_string(), &focused).is_err());
        assert!(
            sync_garmin(
                &manifest,
                &Scope::Page,
                &first.to_string(),
                &today.to_string()
            )
            .is_err()
        );
        assert!(
            sync_garmin(&manifest, &Scope::Page, &focused, &focused).is_err(),
            "disconnected native connection cannot sync"
        );

        // Loading kept connection/coverage metadata is local; no sync is
        // requested by an index query and the new status invalidates a lease.
        Storage::set_item("secret.garmin-key.v1", "fixture-only-key").unwrap();
        Storage::set_item(
            "garmin.v1",
            json!({"region":"china","last_sync_ms":clock::now_ms(),"energy_history_synced":true})
                .to_string(),
        )
        .unwrap();
        Storage::set_item("garmin.coverage.v1",json!({"schema":2,"spans":[{"from":today.plus_days(-20).to_string(),"to":today.plus_days(-3).to_string()}]}).to_string()).unwrap();
        garmin::load();
        let refreshed = snapshot(&manifest, &Scope::Page).unwrap();
        assert!(snap != refreshed);
        let loaded = refreshed
            .days(&focused, &focused, &body, None, false)
            .unwrap()
            .index
            .garmin
            .unwrap();
        assert!(loaded.connected && loaded.covered && loaded.sync_supported);
        assert_eq!(
            loaded.earlier,
            Some(RecordDateSpan {
                from: first.to_string(),
                to: today.plus_days(-21).to_string()
            })
        );
        assert_eq!(loaded.state, ReviewGarminSync::Idle);
        text("Exact record index and native scope checked")
    }

    #[test]
    fn record_index_keeps_complete_filtered_days_and_independent_drafts() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Exact record index and native scope checked")
            .unwrap();
    }
}
