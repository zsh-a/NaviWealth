//! Bounded projections of the owner's native records. The query reads
//! confirmed rows (and explicitly declared drafts), not private app tables.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

use jiff::{
    Span,
    civil::{Date, Time},
};
use serde::{Deserialize, Serialize};

use crate::{
    EventValue, Page, RecordKind, ReviewWearableSync, WearableDayInput,
    io::{civil, exact_integer, required_nullable},
    valid_extension_id,
};

/// Compact JSON upper bound for a complete native record page with its
/// optional day index. Conservative schema maximum: 218,000 bytes (16
/// maximal 13,240-byte rows, 5,956-byte index and header). This includes
/// escaped 2 KiB source detail/version strings, maximal posting/record
/// identities, Unicode titles and wide day amounts. Other query families
/// remain on their own limits.
pub const MAX_RECORDS_RESULT_BYTES: usize = 224 * 1024;

/// Maximum declared record history. Paged reads may address this entire
/// window without increasing the row or payload limit of a single response.
const MAX_RECORD_HISTORY_DAYS: u16 = 3660;

/// One leap year of daily summaries, never full journal entries.
pub const MAX_CALENDAR_DAYS: u16 = 366;

/// Match a single own posting by name and absolute native amount. Category
/// is an income or expense posting on the same transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordMoneyFilter {
    pub account: Option<String>,
    pub category: Option<String>,
    pub currency: Option<String>,
    pub min_minor: Option<String>,
    pub max_minor: Option<String>,
}

impl RecordMoneyFilter {
    pub(crate) fn check(&self, kinds: &[RecordType]) -> Result<(), String> {
        let amount = |text: &String| {
            text.parse::<u64>()
                .ok()
                .filter(|n| n.to_string() == *text && *n <= i64::MIN.unsigned_abs())
                .ok_or("invalid amount bound")
        };
        let min = self.min_minor.as_ref().map(amount).transpose()?;
        let max = self.max_minor.as_ref().map(amount).transpose()?;
        if kinds != [RecordType::Transaction]
            || [&self.account, &self.category]
                .into_iter()
                .flatten()
                .any(|v| v.trim().is_empty() || !bounded_text(v, 160))
            || self
                .currency
                .as_deref()
                .is_some_and(|v| !matches!(v, "CNY" | "HKD" | "USD"))
            || (min.is_some() || max.is_some()) && self.currency.is_none()
            || min.zip(max).is_some_and(|(a, b)| a > b)
        {
            return Err("invalid transaction filters".into());
        }
        Ok(())
    }
}

/// Exact native record categories that a package asks permission to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordType {
    Transaction,
    Meal,
    Weight,
    Garmin,
    Event,
    Draft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordReadSpec {
    /// Inclusive civil-day window ending today.
    pub days: u16,
    pub kinds: Vec<RecordType>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub day_index: bool,
}

pub const CONFIRMED_RECORD_KINDS: [RecordType; 5] = [
    RecordType::Transaction,
    RecordType::Meal,
    RecordType::Weight,
    RecordType::Garmin,
    RecordType::Event,
];

impl RecordReadSpec {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=MAX_RECORD_HISTORY_DAYS).contains(&self.days) || !valid_kinds(&self.kinds) {
            return Err("records require 1–3660 inclusive days and unique kinds".into());
        }
        Ok(())
    }

    pub fn check_day_index(&self) -> Result<(), String> {
        if !self.day_index {
            return Err("record day index needs explicit declaration".into());
        }
        Ok(())
    }
}

/// A native record identity, including its effective civil date.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordRef {
    pub kind: RecordType,
    pub id: String,
    pub day: String,
}

impl RecordRef {
    pub fn check(&self) -> Result<(), String> {
        let id_ok = match self.kind {
            RecordType::Weight | RecordType::Garmin => self.id == self.day,
            RecordType::Event => {
                self.id.len() == 32
                    && self
                        .id
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            }
            _ => identity(&self.id),
        };
        if !id_ok || civil(&self.day).is_none() {
            return Err("invalid native record identity or civil day".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordAction {
    Open,
    Photos,
    Edit,
    Delete,
    Review,
    Discard,
}

impl RecordType {
    /// A kind's possible native actions; the app rechecks their current
    /// availability for the exact record before dispatching an owner tap.
    pub fn allows_action(self, action: RecordAction) -> bool {
        use RecordAction::{Delete, Discard, Edit, Open, Photos, Review};
        match self {
            Self::Transaction | Self::Meal | Self::Weight => matches!(action, Open | Edit | Delete),
            Self::Garmin => matches!(action, Open | Photos),
            Self::Event => matches!(action, Open | Delete),
            Self::Draft => matches!(action, Review | Discard),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordPosting {
    pub account: String,
    pub currency: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordOrigin {
    pub kind: String,
    #[serde(deserialize_with = "required_nullable")]
    pub detail: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum RecordSummary {
    Transaction {
        postings: Vec<RecordPosting>,
        /// Full count of own postings before taking the first eight.
        posting_count: u32,
        source: RecordOrigin,
    },
    Meal {
        slot: String,
        kcal: f64,
        food_count: u32,
        /// The host can render the kept photo locally; the path and bytes are never projected.
        source: RecordOrigin,
    },
    Weight {
        kg: f64,
    },
    Garmin {
        summary: WearableDayInput,
    },
    Event {
        owner: String,
        kind: RecordKind,
        value: EventValue,
    },
    Draft {
        status: String,
        record_count: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordRow {
    /// Present only for a same-day, one-meal purchase on a joint ledger timeline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_meal: Option<String>,
    pub record: RecordRef,
    #[serde(deserialize_with = "required_nullable")]
    pub time: Option<String>,
    pub title: String,
    pub summary: RecordSummary,
    pub actions: Vec<RecordAction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordsResult {
    pub from: String,
    pub to: String,
    pub kinds: Vec<RecordType>,
    pub page: Page<RecordRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<RecordIndex>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordDaysResult {
    pub from: String,
    pub to: String,
    pub kinds: Vec<RecordType>,
    pub index: RecordIndex,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordIndex {
    pub days: Vec<RecordDay>,
    #[serde(deserialize_with = "required_nullable")]
    pub previous: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub next: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub garmin: Option<RecordWearableStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordDay {
    pub day: String,
    pub records: u32,
    pub spending: Vec<RecordDaySpending>,
    #[serde(deserialize_with = "required_nullable")]
    pub kcal: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub weight_kg: Option<f64>,
    pub garmin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordDaySpending {
    pub currency: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordDateSpan {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordWearableStatus {
    pub connected: bool,
    pub covered: bool,
    pub sync_supported: bool,
    pub state: ReviewWearableSync,
    #[serde(deserialize_with = "required_nullable")]
    pub earlier: Option<RecordDateSpan>,
}

/// Only the next step is shared; a receipt's contents stay in native review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReceiptAction {
    Account,
    Category,
    Duplicate,
    Details,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingDraftsResult {
    pub page: Page<RecordRow>,
    pub receipt_count: u32,
    pub receipt_action: Option<ReceiptAction>,
    pub statement_pending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordFocus {
    All,
    Transaction,
    Meal,
    Body,
    Weight,
    Garmin,
    Event,
}

impl RecordFocus {
    pub fn kinds(self) -> &'static [RecordType] {
        use RecordType::*;
        match self {
            Self::All => &[Transaction, Meal, Weight, Garmin, Event],
            Self::Transaction => &[Transaction],
            Self::Meal => &[Meal],
            Self::Body => &[Weight, Garmin],
            Self::Weight => &[Weight],
            Self::Garmin => &[Garmin],
            Self::Event => &[Event],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum RecordUtility {
    NewEntry,
    NewEntryOn { day: String },
    QuickExpense { day: String },
    LogWeight { day: String },
    LogMeal { day: String },
    LogEvent { day: String },
    StatementImport,
    ReviewReceipts,
    Tracking,
    AllDays,
    ChooseDay { day: String, filter: RecordFocus },
    ChooseTimelineDay { day: String, filter: RecordFocus },
}

pub(crate) fn valid_kinds(kinds: &[RecordType]) -> bool {
    !kinds.is_empty()
        && kinds.len() <= 6
        && kinds
            .iter()
            .enumerate()
            .all(|(i, kind)| !kinds[..i].contains(kind))
}

fn identity(id: &str) -> bool {
    !id.is_empty() && id.len() <= 180 && !id.chars().any(char::is_control)
}

pub(crate) fn exact_time(value: &str) -> bool {
    value.len() == 8
        && value
            .parse::<Time>()
            .is_ok_and(|time| time.to_string() == value)
}

fn bounded_text(value: &str, max: usize) -> bool {
    value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn provenance(value: Option<&str>) -> bool {
    value
        .is_none_or(|v| !v.trim().is_empty() && v.len() <= 2048 && !v.chars().any(char::is_control))
}

/// Canonical own account identity. Category and equity postings are not
/// part of this projection; the native domain determines the rows.
pub(crate) fn own_account(value: &str, currency: &str) -> bool {
    if !identity(value) {
        return false;
    }
    let Some((prefix, name)) = value.split_once(':') else {
        return false;
    };
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 40
        && !name.chars().any(|c| matches!(c, ':' | '：'))
        && match currency {
            "CNY" => matches!(prefix, "资产" | "负债"),
            "HKD" => matches!(prefix, "资产/HKD" | "负债/HKD"),
            "USD" => matches!(prefix, "资产/USD" | "负债/USD"),
            _ => false,
        }
}

impl RecordOrigin {
    fn check(&self, meal: bool) -> bool {
        let detail = self.detail.as_deref();
        let version = self.version.as_deref();
        if !provenance(detail) || !provenance(version) {
            return false;
        }
        let valid = match self.kind.as_str() {
            "manual" | "balance-check" | "unknown" => detail.is_none() && version.is_none(),
            // Some historical provider strings cannot be projected safely;
            // keep the source kind, but leave its detail explicitly unknown.
            "statement" => version.is_none(),
            "investment" => detail.is_some_and(identity) && version.is_none(),
            // Legacy estimates may not have both pieces of provenance.
            "recognition" => true,
            "extension" => {
                detail.is_some_and(valid_extension_id)
                    && version.is_some_and(|v| {
                        !v.is_empty()
                            && v.len() <= 40
                            && v.bytes().all(|b| {
                                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+')
                            })
                    })
            }
            _ => false,
        };
        valid && (!meal || matches!(self.kind.as_str(), "manual" | "recognition" | "extension"))
    }
}

impl RecordSummary {
    fn check(&self, record: &RecordRef) -> bool {
        match (self, record.kind) {
            (
                Self::Transaction {
                    postings,
                    posting_count,
                    source,
                },
                RecordType::Transaction,
            ) => {
                postings.len() == (*posting_count).min(8) as usize
                    && postings.iter().all(|p| {
                        own_account(&p.account, &p.currency)
                            && exact_integer(&p.minor)
                            && p.minor != "0"
                    })
                    && source.check(false)
            }
            (
                Self::Meal {
                    slot,
                    kcal,
                    food_count,
                    source,
                    ..
                },
                RecordType::Meal,
            ) => {
                matches!(slot.as_str(), "breakfast" | "lunch" | "dinner" | "snack")
                    && kcal.is_finite()
                    && (0.0..=1_000_000_000.0).contains(kcal)
                    && (1..=30).contains(food_count)
                    && source.check(true)
            }
            (Self::Weight { kg }, RecordType::Weight) => crate::health::weight(*kg),
            (Self::Garmin { summary }, RecordType::Garmin) => {
                summary.day == record.day && summary.valid_fields()
            }
            (Self::Event { owner, kind, value }, RecordType::Event) => {
                valid_extension_id(owner) && kind.check().is_ok() && kind.value.accepts(*value)
            }
            (
                Self::Draft {
                    status,
                    record_count,
                },
                RecordType::Draft,
            ) => {
                matches!(
                    status.as_str(),
                    "editing" | "analyzing" | "ready" | "failed"
                ) && *record_count <= 10
            }
            _ => false,
        }
    }
}

impl RecordRow {
    pub fn check(&self) -> Result<(), String> {
        self.record.check()?;
        if self
            .linked_meal
            .as_ref()
            .is_some_and(|id| self.record.kind != RecordType::Transaction || !identity(id))
            || !self.time.as_deref().is_none_or(exact_time)
            || (self.record.kind == RecordType::Garmin && self.time.is_some())
            || !bounded_text(&self.title, 160)
            || !self.summary.check(&self.record)
            || !self.actions.iter().enumerate().all(|(i, action)| {
                self.record.kind.allows_action(*action) && !self.actions[..i].contains(action)
            })
        {
            return Err("invalid native record summary or actions".into());
        }
        Ok(())
    }
}

pub(crate) fn checked_day_interval(from: &str, to: &str, max_days: u16) -> Option<(Date, Date)> {
    let (from, to) = civil(from).zip(civil(to))?;
    (from <= to
        && !from
            .checked_add(Span::new().days(i64::from(max_days.checked_sub(1)?)))
            .is_ok_and(|cap| to > cap))
    .then_some((from, to))
}

pub(crate) fn checked_interval(from: &str, to: &str) -> Option<(Date, Date)> {
    checked_day_interval(from, to, MAX_RECORD_HISTORY_DAYS)
}

fn compare_rows(left: &RecordRow, left_day: Date, right: &RecordRow, right_day: Date) -> Ordering {
    right_day
        .cmp(&left_day)
        .then_with(|| right.time.cmp(&left.time))
        .then_with(|| left.record.kind.cmp(&right.record.kind))
        .then_with(|| left.record.id.cmp(&right.record.id))
}

fn check_page_rows(
    page: &Page<RecordRow>,
    kinds: &[RecordType],
    range: Option<(Date, Date)>,
) -> Result<(), String> {
    page.check()?;
    let mut identities = BTreeSet::new();
    let mut prior = None;
    for row in &page.items {
        row.check()?;
        let day = civil(&row.record.day).ok_or("invalid record day")?;
        if range.is_some_and(|(from, to)| !(from..=to).contains(&day))
            || (row.linked_meal.is_some() && !kinds.contains(&RecordType::Meal))
            || !kinds.contains(&row.record.kind)
            || !identities.insert((row.record.kind, &row.record.id))
            || prior.is_some_and(|(previous, previous_day)| {
                compare_rows(previous, previous_day, row, day) == Ordering::Greater
            })
        {
            return Err("record response violates its date, kind, identity or order".into());
        }
        prior = Some((row, day));
    }
    Ok(())
}

impl RecordUtility {
    pub(crate) fn check(&self, spec: &RecordReadSpec) -> Result<(), String> {
        spec.check_day_index()?;
        match self {
            Self::NewEntryOn { day }
            | Self::LogWeight { day }
            | Self::LogMeal { day }
            | Self::LogEvent { day }
            | Self::QuickExpense { day }
                if civil(day).is_none() =>
            {
                Err("invalid entry date".into())
            }
            Self::ChooseDay { day, filter } | Self::ChooseTimelineDay { day, filter }
                if civil(day).is_none()
                    || !filter.kinds().iter().all(|kind| spec.kinds.contains(kind)) =>
            {
                Err("date picker needs a valid day and declared record kinds".into())
            }
            Self::LogWeight { .. } if !spec.kinds.contains(&RecordType::Weight) => {
                Err("weight entry needs weight records".into())
            }
            Self::LogMeal { .. } if !spec.kinds.contains(&RecordType::Meal) => {
                Err("meal entry needs meal records".into())
            }
            Self::Tracking | Self::LogEvent { .. } if !spec.kinds.contains(&RecordType::Event) => {
                Err("tracking needs event records".into())
            }
            Self::QuickExpense { .. } | Self::StatementImport | Self::ReviewReceipts
                if !spec.kinds.contains(&RecordType::Transaction) =>
            {
                Err("expense and import tools require transaction records".into())
            }
            _ => Ok(()),
        }
    }
}

pub(crate) fn check_day_spending(spending: &[RecordDaySpending]) -> bool {
    let mut currencies = BTreeSet::new();
    spending.iter().all(|item| {
        matches!(item.currency.as_str(), "CNY" | "HKD" | "USD")
            && currencies.insert(&item.currency)
            && item
                .minor
                .parse::<i128>()
                .is_ok_and(|value| value.to_string() == item.minor)
    })
}

impl RecordDay {
    fn check(&self, kinds: &[RecordType]) -> Result<Date, String> {
        let date = civil(&self.day).ok_or("invalid record index day")?;
        let metrics = u32::from(!self.spending.is_empty())
            + u32::from(self.kcal.is_some())
            + u32::from(self.weight_kg.is_some())
            + u32::from(self.garmin);
        if metrics > self.records
            || (!self.spending.is_empty() && !kinds.contains(&RecordType::Transaction))
            || !check_day_spending(&self.spending)
            || self.kcal.is_some_and(|kcal| {
                !kinds.contains(&RecordType::Meal) || !kcal.is_finite() || kcal < 0.0
            })
            || self.weight_kg.is_some_and(|kg| {
                !kinds.contains(&RecordType::Weight) || !crate::health::weight(kg)
            })
            || (self.garmin && !kinds.contains(&RecordType::Garmin))
        {
            return Err("record index metrics disagree with selected kinds or day count".into());
        }
        Ok(date)
    }
}

impl RecordIndex {
    fn check(&self, kinds: &[RecordType], from: Date, to: Date) -> Result<(), String> {
        if kinds.contains(&RecordType::Draft)
            || self.garmin.is_some() != kinds.contains(&RecordType::Garmin)
            || self
                .previous
                .as_ref()
                .is_some_and(|day| !civil(day).is_some_and(|date| date < from))
            || self
                .next
                .as_ref()
                .is_some_and(|day| !civil(day).is_some_and(|date| date > to))
        {
            return Err(
                "record index scope, neighbours or Garmin status disagree with query".into(),
            );
        }
        if let Some(status) = &self.garmin {
            status.state.check()?;
            if status
                .earlier
                .as_ref()
                .is_some_and(|span| checked_day_interval(&span.from, &span.to, 90).is_none())
            {
                return Err("invalid earlier Garmin coverage span".into());
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn check_range(&self, first: Date, last: Date) -> Result<(), String> {
        if [&self.previous, &self.next]
            .into_iter()
            .flatten()
            .any(|day| !civil(day).is_some_and(|date| (first..=last).contains(&date)))
            || self
                .garmin
                .as_ref()
                .and_then(|status| status.earlier.as_ref())
                .is_some_and(|span| {
                    !checked_day_interval(&span.from, &span.to, 90)
                        .is_some_and(|(from, to)| from >= first && to <= last)
                })
        {
            return Err("record index neighbours or coverage exceed authorized dates".into());
        }
        Ok(())
    }

    fn check_page(
        &self,
        kinds: &[RecordType],
        from: Date,
        to: Date,
        page: &Page<RecordRow>,
    ) -> Result<(), String> {
        self.check(kinds, from, to)?;
        let mut day_rows: BTreeMap<Date, Vec<&RecordRow>> = BTreeMap::new();
        for row in &page.items {
            let date = civil(&row.record.day).ok_or("invalid record day")?;
            day_rows.entry(date).or_default().push(row);
        }
        if self
            .days
            .iter()
            .map(|day| u64::from(day.records))
            .sum::<u64>()
            > u64::from(page.total)
        {
            return Err("record index day counts exceed complete query count".into());
        }
        if self.days.len() != day_rows.len() {
            return Err("record index must contain exactly the page's recorded dates".into());
        }
        for (indexed, (date, rows)) in self.days.iter().zip(day_rows.iter().rev()) {
            if indexed.check(kinds)? != *date
                || indexed.records < rows.len() as u32
                || rows.iter().any(|row| match row.summary {
                    RecordSummary::Meal { .. } => indexed.kcal.is_none(),
                    RecordSummary::Weight { kg } => indexed.weight_kg != Some(kg),
                    RecordSummary::Garmin { .. } => !indexed.garmin,
                    _ => false,
                })
            {
                return Err("record index days or metrics disagree with page records".into());
            }
        }
        Ok(())
    }
}

impl RecordsResult {
    pub fn check(&self) -> Result<(), String> {
        let (from, to) = checked_interval(&self.from, &self.to)
            .ok_or("invalid record query response interval")?;
        if !valid_kinds(&self.kinds) {
            return Err("invalid record query response kinds".into());
        }
        check_page_rows(&self.page, &self.kinds, Some((from, to)))?;
        if let Some(index) = &self.index {
            index.check_page(&self.kinds, from, to, &self.page)?;
        }
        Ok(())
    }
}

impl RecordDaysResult {
    pub fn check(&self) -> Result<(), String> {
        let (from, to) = checked_day_interval(&self.from, &self.to, MAX_CALENDAR_DAYS)
            .ok_or("record calendar requires at most 366 inclusive days")?;
        if !valid_kinds(&self.kinds) {
            return Err("invalid record calendar kinds".into());
        }
        self.index.check(&self.kinds, from, to)?;
        if self.index.days.len() != ((to - from).get_days() + 1) as usize {
            return Err("record calendar needs every selected civil day".into());
        }
        for (offset, indexed) in self.index.days.iter().enumerate() {
            let date = indexed.check(&self.kinds)?;
            if from.checked_add(Span::new().days(offset as i64)).ok() != Some(date) {
                return Err("record calendar dates must be consecutive ascending".into());
            }
        }
        Ok(())
    }
}

impl PendingDraftsResult {
    pub fn check(&self) -> Result<(), String> {
        if self.receipt_action.is_some() && (self.receipt_count != 1 || self.statement_pending) {
            return Err("receipt action requires one available payment".into());
        }
        check_page_rows(&self.page, &[RecordType::Draft], None)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn row(
        kind: &str,
        id: &str,
        day: &str,
        time: Value,
        summary: Value,
        actions: &[&str],
    ) -> Value {
        json!({
            "record":{"kind":kind,"id":id,"day":day},
            "time":time,"title":"示例","summary":summary,"actions":actions
        })
    }

    fn transaction() -> Value {
        row(
            "transaction",
            "txn-1",
            "2026-12-06",
            json!("18:01:02"),
            json!({
                "type":"transaction","posting_count":2,"postings":[
                    {"account":"资产:银行卡","currency":"CNY","minor":"-9007199254740993"},
                    {"account":"负债/USD:信用卡","currency":"USD","minor":"100"}
                ],"source":{"kind":"statement","detail":"custom-provider","version":null}
            }),
            &["open", "edit", "delete"],
        )
    }

    fn meal() -> Value {
        row(
            "meal",
            "meal-1",
            "2026-12-06",
            json!("12:00:00"),
            json!({
                "type":"meal","slot":"lunch","kcal":321.5,"food_count":2,
                "source":{"kind":"recognition","detail":"model","version":null}
            }),
            &["open", "delete"],
        )
    }

    fn weight() -> Value {
        row(
            "weight",
            "2026-12-05",
            "2026-12-05",
            json!("07:00:00"),
            json!({"type":"weight","kg":71.2}),
            &["open", "edit"],
        )
    }

    fn garmin() -> Value {
        row(
            "garmin",
            "2026-12-05",
            "2026-12-05",
            json!(null),
            json!({
                "type":"garmin","summary":{"day":"2026-12-05"}
            }),
            &["open"],
        )
    }

    fn event() -> Value {
        row(
            "event",
            "1234567890abcdef1234567890abcdef",
            "2026-12-04",
            json!("01:02:03"),
            json!({
                "type":"event","owner":"other-extension",
                "kind":{"id":"water","name":"Water","value":{"type":"quantity","unit":"ml","step":250}},
                "value":{"type":"quantity","value":500}
            }),
            &["open", "delete"],
        )
    }

    fn draft() -> Value {
        row(
            "draft",
            "draft-1",
            "2026-12-04",
            json!(null),
            json!({
                "type":"draft","status":"editing","record_count":0
            }),
            &["review"],
        )
    }

    fn valid(value: Value) -> bool {
        serde_json::from_value::<RecordRow>(value).is_ok_and(|row| row.check().is_ok())
    }

    fn index_day(day: &str, records: u32) -> Value {
        json!({"day":day,"records":records,"spending":[],"kcal":null,"weight_kg":null,"garmin":false})
    }

    fn indexed_records() -> RecordsResult {
        let mut first = index_day("2026-12-06", 2);
        first["kcal"] = json!(321.5);
        first["spending"] =
            json!([{"currency":"CNY","minor":"170141183460469231731687303715884105727"}]);
        let mut second = index_day("2026-12-05", 2);
        second["weight_kg"] = json!(71.2);
        second["garmin"] = json!(true);
        serde_json::from_value(json!({
            "from":"2026-12-05","to":"2026-12-06","kinds":["transaction","meal","weight","garmin"],
            "page":{"offset":0,"limit":16,"total":4,"items":[transaction(),meal(),weight(),garmin()]},
            "index":{"days":[first,second],"previous":"2026-12-04","next":null,"garmin":{"connected":true,"covered":false,"sync_supported":true,"state":{"status":"idle"},"earlier":{"from":"2026-10-01","to":"2026-12-05"}}}
        })).unwrap()
    }

    pub(crate) fn maximal_records_manifest() -> crate::Manifest {
        crate::Manifest::parse(r#"{"id":"record-index","name":"Records","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-records"],"inputs":{"records":{"days":3660,"kinds":["transaction","meal","weight","garmin","event"],"day_index":true}}}"#).unwrap()
    }

    pub(crate) fn large_indexed_records() -> RecordsResult {
        let end = civil("2026-12-06").unwrap();
        let mut page = Vec::new();
        let mut days = Vec::new();
        for offset in 0..16 {
            let day = end
                .checked_sub(Span::new().days(offset))
                .unwrap()
                .to_string();
            let mut row = transaction();
            row["record"]["day"] = json!(day);
            row["record"]["id"] = json!(format!("{}{:02}", "\"".repeat(178), offset));
            row["title"] = json!("🌿".repeat(160));
            row["summary"]["source"] = json!({"kind":"recognition","detail":"\"".repeat(2048),"version":"\\".repeat(2048)});
            row["summary"]["posting_count"] = json!(8);
            row["summary"]["postings"] = json!(vec![
                json!({"account":format!("资产/USD:{}","🌿".repeat(40)),"currency":"USD","minor":i64::MIN.to_string()});
                8
            ]);
            page.push(row);
            let mut index = index_day(&day, 1);
            index["spending"] = json!(
                ["CNY", "HKD", "USD"]
                    .into_iter()
                    .map(|currency| json!({"currency":currency,"minor":i128::MIN.to_string()}))
                    .collect::<Vec<_>>()
            );
            days.push(index);
        }
        serde_json::from_value(json!({
            "from":end.checked_sub(Span::new().days(15)).unwrap().to_string(),"to":end.to_string(),
            "kinds":["transaction","meal","weight","garmin","event"],
            "page":{"offset":0,"limit":16,"total":16,"items":page},
            "index":{"days":days,"previous":null,"next":null,"garmin":{"connected":true,"covered":false,"sync_supported":true,"state":{"status":"idle"},"earlier":null}}
        })).unwrap()
    }

    #[test]
    fn complete_legal_record_page_uses_dedicated_bound_not_general_query_bound() {
        use crate::{Inputs, Interaction, Permission, QueryKind, Scope, Slot};
        let manifest = maximal_records_manifest();
        let result = large_indexed_records();
        result.check().unwrap();
        let value = serde_json::to_value(&result).unwrap();
        let bytes = serde_json::to_vec(&value).unwrap().len();
        assert!(
            bytes > 160 * 1024 && bytes < MAX_RECORDS_RESULT_BYTES,
            "{bytes}"
        );
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let event = Interaction::QueryResult {
            id: "records".into(),
            query: QueryKind::Records,
            value: value.clone(),
        };
        event
            .check(
                &manifest,
                &[Permission::ReadRecords],
                &inputs,
                Slot::ExtensionPage,
            )
            .unwrap();
        let mut finance = manifest;
        finance.permissions.push(Permission::ReadFinance);
        finance.inputs.transactions_days = Some(10);
        let event = Interaction::QueryResult {
            id: "spend".into(),
            query: QueryKind::Spending,
            value,
        };
        assert!(
            event
                .check(
                    &finance,
                    &[Permission::ReadFinance],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
    }

    #[test]
    fn page_day_index_is_complete_descending_filtered_and_exact() {
        let good = indexed_records();
        assert!(good.check().is_ok());
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, bad) in [
            ("/index/days/0/day", json!("2026-12-05")),
            ("/index/days/0/records", json!(1)),
            ("/index/days/0/records", json!(3)),
            ("/index/days/0/kcal", Value::Null),
            ("/index/days/0/kcal", json!(-1)),
            (
                "/index/days/0/spending/0/minor",
                json!("170141183460469231731687303715884105728"),
            ),
            ("/index/days/0/spending/0/minor", json!("01")),
            ("/index/days/0/spending/0/currency", json!("EUR")),
            ("/index/days/1/weight_kg", json!(71.1)),
            ("/index/days/1/garmin", json!(false)),
            ("/index/previous", json!("2026-12-05")),
            ("/index/next", json!("2026-12-06")),
            ("/index/garmin", Value::Null),
            ("/index/garmin/earlier/from", json!("2026-08-01")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<RecordsResult>(changed)
                    .unwrap()
                    .check()
                    .is_err(),
                "{pointer}"
            );
        }
        let mut duplicate = wire.clone();
        duplicate["index"]["days"][0]["spending"] =
            json!([{"currency":"CNY","minor":"1"},{"currency":"CNY","minor":"2"}]);
        assert!(
            serde_json::from_value::<RecordsResult>(duplicate)
                .unwrap()
                .check()
                .is_err()
        );
        let mut missing = wire;
        missing["index"].as_object_mut().unwrap().remove("previous");
        assert!(serde_json::from_value::<RecordsResult>(missing).is_err());
    }

    #[test]
    fn calendar_has_ascending_complete_days_even_without_records() {
        let mut last = index_day("2026-12-06", 1);
        last["kcal"] = json!(0);
        let result:RecordDaysResult=serde_json::from_value(json!({
            "from":"2026-12-04","to":"2026-12-06","kinds":["meal"],
            "index":{"days":[index_day("2026-12-04",0),index_day("2026-12-05",0),last],"previous":null,"next":null,"garmin":null}
        })).unwrap();
        assert!(result.check().is_ok());
        let mut invalid = result.clone();
        invalid.index.days.swap(0, 1);
        assert!(invalid.check().is_err());
        let mut invalid = result.clone();
        invalid.index.days[0].kcal = Some(0.0);
        assert!(invalid.check().is_err());
        let mut invalid = result.clone();
        invalid.index.days[2].weight_kg = Some(71.2);
        assert!(invalid.check().is_err());
        let mut invalid = result.clone();
        invalid.kinds.push(RecordType::Draft);
        assert!(invalid.check().is_err());
        let mut invalid = result;
        invalid.from = "2025-12-05".into();
        assert!(invalid.check().is_err());
    }

    #[test]
    fn pending_drafts_page_only_accepts_metadata_and_stable_native_order() {
        let mut result: PendingDraftsResult = serde_json::from_value(
            json!({"page":{"offset":0,"limit":16,"total":1,"items":[draft()]},"receipt_count":0,"statement_pending":false}),
        )
        .unwrap();
        assert!(result.check().is_ok());
        result.page.items.push(result.page.items[0].clone());
        result.page.total = 2;
        assert!(result.check().is_err());
        result.page.items[1] = serde_json::from_value(meal()).unwrap();
        assert!(result.check().is_err());
    }

    #[test]
    fn record_index_queries_require_consent_and_scope_even_for_embedded_metadata() {
        use crate::{
            Command, Effect, Inputs, Interaction, Manifest, PageRequest, Permission, Query,
            QueryKind, Scope, Slot,
        };
        let manifest=Manifest::parse(r#"{"id":"record-index","name":"Records","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-records"],"inputs":{"records":{"days":3660,"kinds":["transaction","meal","weight","garmin","event","draft"],"day_index":true}}}"#).unwrap();
        let mut ordinary = manifest.clone();
        ordinary.inputs.records.as_mut().unwrap().day_index = false;
        let grants = [Permission::ReadRecords];
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let page = PageRequest {
            offset: 0,
            limit: 16,
        };
        let records = |kinds, weights_only| Effect::Query {
            id: "records".into(),
            query: Query::Records {
                from: "2026-12-05".into(),
                to: "2026-12-06".into(),
                kinds,
                search: None,
                money: None,
                weights_only,
                page,
            },
        };
        let weight_kinds = vec![RecordType::Weight, RecordType::Garmin];
        assert!(
            records(weight_kinds.clone(), true)
                .check_context(&manifest, &grants, &inputs, None)
                .is_ok()
        );
        assert!(
            records(weight_kinds.clone(), true)
                .check_context(&ordinary, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            records(weight_kinds.clone(), false)
                .check_context(&ordinary, &grants, &inputs, None)
                .is_ok()
        );
        assert!(
            records(vec![RecordType::Weight], true)
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        let days = |from: &str, kinds| Effect::Query {
            id: "days".into(),
            query: Query::RecordDays {
                from: from.into(),
                to: "2026-12-06".into(),
                kinds,
                search: None,
                weights_only: false,
                money: None,
            },
        };
        assert!(
            days("2025-12-06", weight_kinds.clone())
                .check_context(&manifest, &grants, &inputs, None)
                .is_ok()
        );
        assert!(
            days("2025-12-05", weight_kinds.clone())
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            days("2026-12-05", vec![RecordType::Draft])
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            days("2026-12-05", weight_kinds)
                .check_context(&ordinary, &grants, &inputs, None)
                .is_err()
        );
        let pending = Effect::Query {
            id: "drafts".into(),
            query: Query::PendingDrafts { page },
        };
        assert!(
            pending
                .check_context(&manifest, &grants, &inputs, None)
                .is_ok()
        );
        assert!(
            pending
                .check_context(&ordinary, &grants, &inputs, None)
                .is_err()
        );
        let mut no_drafts = manifest.clone();
        no_drafts
            .inputs
            .records
            .as_mut()
            .unwrap()
            .kinds
            .retain(|kind| *kind != RecordType::Draft);
        assert!(
            pending
                .check_context(&no_drafts, &grants, &inputs, None)
                .is_err()
        );
        let event = |result: &RecordsResult| Interaction::QueryResult {
            id: "records".into(),
            query: QueryKind::Records,
            value: serde_json::to_value(result).unwrap(),
        };
        let mut result = indexed_records();
        assert!(
            event(&result)
                .check(&manifest, &grants, &inputs, Slot::ExtensionPage)
                .is_ok()
        );
        assert!(
            event(&result)
                .check(&ordinary, &grants, &inputs, Slot::ExtensionPage)
                .is_err()
        );
        let scoped = Inputs {
            scope: Scope::Review {
                from: "2026-12-04".into(),
                to: "2026-12-06".into(),
            },
            ..inputs.clone()
        };
        assert!(
            event(&result)
                .check(&manifest, &grants, &scoped, Slot::ReviewSections)
                .is_err(),
            "earlier Garmin span exceeds scope"
        );
        result
            .index
            .as_mut()
            .unwrap()
            .garmin
            .as_mut()
            .unwrap()
            .earlier = None;
        assert!(
            event(&result)
                .check(&manifest, &grants, &scoped, Slot::ReviewSections)
                .is_ok()
        );
        result.index = None;
        assert!(
            event(&result)
                .check(&manifest, &grants, &inputs, Slot::ExtensionPage)
                .is_err()
        );
        assert!(
            event(&result)
                .check(&ordinary, &grants, &inputs, Slot::ExtensionPage)
                .is_ok()
        );
        let pending_event = Interaction::QueryResult {
            id: "drafts".into(),
            query: QueryKind::PendingDrafts,
            value: json!({"page":{"offset":0,"limit":16,"total":1,"items":[draft()]},"receipt_count":0,"statement_pending":false}),
        };
        assert!(
            pending_event
                .check(&manifest, &grants, &inputs, Slot::ExtensionPage)
                .is_ok()
        );
        let selected = Inputs {
            scope: Scope::Review {
                from: "2026-12-05".into(),
                to: "2026-12-06".into(),
            },
            ..inputs.clone()
        };
        assert!(
            pending_event
                .check(&manifest, &grants, &selected, Slot::ReviewSections)
                .is_err()
        );
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let utility = |target| Effect::Command {
            command: Command::RecordUtility { target },
        };
        for target in [
            RecordUtility::NewEntry,
            RecordUtility::NewEntryOn {
                day: "2026-12-05".into(),
            },
            RecordUtility::QuickExpense {
                day: "2026-12-05".into(),
            },
            RecordUtility::StatementImport,
            RecordUtility::ReviewReceipts,
            RecordUtility::AllDays,
            RecordUtility::ChooseDay {
                day: "2026-12-05".into(),
                filter: RecordFocus::Transaction,
            },
        ] {
            let effect = utility(target);
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok()
            );
            assert!(
                effect
                    .check_context(&ordinary, &grants, &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &[], &inputs, Some(&action))
                    .is_err()
            );
        }
        for day in ["2026-12-04", "2026-12-07", "not-a-day"] {
            assert!(
                utility(RecordUtility::QuickExpense { day: day.into() })
                    .check_context(&manifest, &grants, &selected, Some(&action))
                    .is_err()
            );
            assert!(
                utility(RecordUtility::NewEntryOn { day: day.into() })
                    .check_context(&manifest, &grants, &selected, Some(&action))
                    .is_err()
            );
        }
        let choose = |day: &str, filter| {
            utility(RecordUtility::ChooseDay {
                day: day.into(),
                filter,
            })
        };
        assert!(
            choose("2026-12-04", RecordFocus::All)
                .check_context(&manifest, &grants, &selected, Some(&action))
                .is_err()
        );
        assert!(
            choose("2026-12-07", RecordFocus::All)
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            choose("2026-12-06", RecordFocus::All)
                .check_context(&manifest, &grants, &selected, Some(&action))
                .is_ok()
        );
        let mut no_garmin = manifest;
        no_garmin
            .inputs
            .records
            .as_mut()
            .unwrap()
            .kinds
            .retain(|kind| *kind != RecordType::Garmin);
        assert!(
            choose("2026-12-06", RecordFocus::Body)
                .check_context(&no_garmin, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            choose("2026-12-06", RecordFocus::Meal)
                .check_context(&no_garmin, &grants, &inputs, Some(&action))
                .is_ok()
        );
    }

    #[test]
    fn validates_all_native_record_shapes_and_explicit_nullable_fields() {
        for row in [transaction(), meal(), weight(), garmin(), event(), draft()] {
            assert!(valid(row.clone()), "{row}");
            let mut missing = row;
            missing.as_object_mut().unwrap().remove("time");
            assert!(!valid(missing));
        }
        for (path, bad) in [
            ("/time", json!("18:1:02")),
            ("/time", json!("18:01:02.1")),
            ("/record/day", json!("2026-12-32")),
            ("/record/id", json!("x".repeat(181))),
            ("/record/id", json!("line\nbreak")),
            ("/title", json!("字".repeat(161))),
            ("/summary/posting_count", json!(1)),
            ("/summary/posting_count", json!(3)),
            ("/summary/postings/0/minor", json!("0")),
            ("/summary/postings/0/minor", json!("010")),
            ("/summary/postings/0/minor", json!(10)),
            ("/summary/postings/0/account", json!("支出:餐饮")),
            ("/summary/postings/1/currency", json!("CNY")),
            ("/summary/source/version", json!("v1")),
            ("/actions", json!(["open", "open"])),
            ("/actions", json!(["review"])),
        ] {
            let mut row = transaction();
            *row.pointer_mut(path).unwrap() = bad;
            assert!(!valid(row), "{path}");
        }
        let mut row = transaction();
        row["summary"]["postings"] = json!([]);
        row["summary"]["posting_count"] = json!(0);
        assert!(
            valid(row.clone()),
            "ledger rows without own postings remain valid"
        );
        let one = json!({"account":"资产:银行卡","currency":"CNY","minor":"10"});
        row["summary"]["postings"] = json!(vec![one.clone(); 8]);
        row["summary"]["posting_count"] = json!(15);
        assert!(valid(row.clone()));
        row["summary"]["postings"] = json!(vec![one; 9]);
        assert!(!valid(row));

        let mut row = transaction();
        row["summary"]["source"]["detail"] = json!(null);
        assert!(valid(row.clone()));
        row["summary"]["source"]["detail"] = json!("x".repeat(2048));
        assert!(valid(row.clone()));
        row["summary"]["source"]["detail"] = json!("x".repeat(2049));
        assert!(!valid(row));
        let mut row = meal();
        row["summary"]["source"] =
            json!({"kind":"extension","detail":"record-source-probe","version":"2.1"});
        assert!(valid(row.clone()));
        row["summary"]["source"]["version"] = json!(null);
        assert!(!valid(row));
        let mut row = meal();
        row["summary"]["food_count"] = json!(31);
        assert!(!valid(row));
        let mut row = meal();
        row["summary"]["source"] = json!({"kind":"statement","detail":"ccb","version":null});
        assert!(!valid(row));
        let mut row: RecordRow = serde_json::from_value(meal()).unwrap();
        let RecordSummary::Meal { kcal, .. } = &mut row.summary else {
            panic!()
        };
        *kcal = f64::NAN;
        assert!(row.check().is_err());

        let mut row = weight();
        row["record"]["id"] = json!("weight-id");
        assert!(!valid(row));
        let mut row = weight();
        row["summary"]["kg"] = json!(19.5);
        assert!(!valid(row));
        let mut row = garmin();
        row["time"] = json!("01:00:00");
        assert!(!valid(row));
        let mut row = garmin();
        row["summary"]["summary"]["sleep_seconds"] = json!(0);
        assert!(!valid(row));
        let mut row = event();
        row["record"]["id"] = json!("1234567890ABCDEF1234567890abcdef");
        assert!(!valid(row));
        let mut row = event();
        row["summary"]["value"]["value"] = json!(499);
        assert!(valid(row));
        let mut row = event();
        row["summary"]["value"]["value"] = json!(0);
        assert!(!valid(row));
        let mut row = draft();
        row["summary"]["record_count"] = json!(11);
        assert!(!valid(row));
        let mut row = draft();
        row["actions"] = json!(["open"]);
        assert!(!valid(row));

        let mut row = transaction();
        row["summary"]["source"]
            .as_object_mut()
            .unwrap()
            .remove("version");
        assert!(!valid(row), "explicit nullable origin version is required");
        let mut row = meal();
        row["record"]["kind"] = json!("weight");
        row["record"]["id"] = row["record"]["day"].clone();
        assert!(!valid(row), "summary must match native identity kind");
    }

    #[test]
    fn page_requires_exact_bounds_declared_kinds_unique_rows_and_native_order() {
        let rows = vec![transaction(), meal(), weight(), garmin(), event(), draft()];
        let result = json!({
            "from":"2026-12-04","to":"2026-12-06",
            "kinds":["transaction","meal","weight","garmin","event","draft"],
            "page":{"offset":0,"limit":16,"total":6,"items":rows}
        });
        let valid = |value: Value| {
            serde_json::from_value::<RecordsResult>(value).is_ok_and(|r| r.check().is_ok())
        };
        assert!(valid(result.clone()));
        let mut changed = result.clone();
        changed["page"]["items"].as_array_mut().unwrap().swap(0, 1);
        assert!(!valid(changed), "time descending");
        let mut changed = result.clone();
        changed["page"]["items"].as_array_mut().unwrap().swap(2, 3);
        assert!(!valid(changed), "null time last");
        let mut changed = result.clone();
        changed["page"]["items"].as_array_mut().unwrap().swap(3, 4);
        assert!(!valid(changed), "day descending");
        let mut changed = result.clone();
        changed["page"]["items"][1] = changed["page"]["items"][0].clone();
        assert!(!valid(changed), "duplicate native identity");
        let mut changed = result.clone();
        changed["kinds"] = json!(["transaction"]);
        assert!(!valid(changed), "undeclared kind in response");
        let mut changed = result.clone();
        changed["from"] = json!("2026-12-05");
        assert!(!valid(changed), "out-of-range response row");
        let mut changed = result.clone();
        changed["page"]["total"] = json!(7);
        assert!(!valid(changed), "incomplete page");
        let mut changed = result;
        changed["page"]["items"][1]["time"] = json!("18:01:02");
        assert!(valid(changed.clone()), "ties use declared kind order");
        changed["page"]["items"].as_array_mut().unwrap().swap(0, 1);
        assert!(!valid(changed), "ties do not reorder record kinds");
    }

    #[test]
    fn record_read_spec_has_exact_bounded_unique_kind_selection() {
        for days in [1, 3660] {
            assert!(
                RecordReadSpec {
                    day_index: false,
                    days,
                    kinds: vec![RecordType::Transaction, RecordType::Event]
                }
                .check()
                .is_ok()
            );
        }
        for days in [0, 3661] {
            assert!(
                RecordReadSpec {
                    day_index: false,
                    days,
                    kinds: vec![RecordType::Draft]
                }
                .check()
                .is_err()
            );
        }
        assert!(
            RecordReadSpec {
                day_index: false,
                days: 1,
                kinds: vec![]
            }
            .check()
            .is_err()
        );
        assert!(
            RecordReadSpec {
                day_index: false,
                days: 1,
                kinds: vec![RecordType::Meal, RecordType::Meal]
            }
            .check()
            .is_err()
        );
    }
}
