//! Grant-scoped projection of the same saved records and pending drafts as the
//! native timeline. The native repositories retain all write authority.
use std::{cmp::Reverse, rc::Rc};

use crate::{
    data::{capture, clock, extensions, finance, garmin, meals, weights},
    domain::{
        capture::Status,
        meal::{Day, Meal, MealSlot},
        weight::Weight,
    },
    i18n::s,
    pages::record_actions,
};
use jiff::{Timestamp, civil::Time, tz::TimeZone};
use navi_extensions::{
    GarminDayInput, Manifest, Page, PageRequest, RecordOrigin, RecordPosting, RecordRef, RecordRow,
    RecordSummary, RecordType, RecordsResult, Scope,
};
use navi_finance::{
    holdings::Book,
    journal::{Source, Transaction},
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
    holdings: Option<Rc<Book>>,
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

/// One declared date window; the kernel independently checks every requested
/// range, kind, and command. No ungranted category is loaded into this index.
pub(in crate::data::extensions) fn snapshot(
    manifest: &Manifest,
    scope: &Scope,
) -> Option<RecordSnapshot> {
    let spec = manifest.inputs.records.as_ref()?;
    let zone = clock::zone();
    let today = clock::today();
    let mut first = today.plus_days(1 - i32::from(spec.days));
    let mut last = today;
    if let Scope::Review { from, to } = scope {
        first = first.max(from.parse::<Day>().ok()?);
        last = last.min(to.parse::<Day>().ok()?);
    }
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
        holdings: has(RecordType::Transaction).then(finance::holdings_snapshot),
    })
}

pub(super) fn query(
    manifest: &Manifest,
    scope: &Scope,
    from: &str,
    to: &str,
    kinds: &[RecordType],
    search: Option<&str>,
    page: &PageRequest,
) -> Result<RecordsResult, String> {
    let first = from.parse::<Day>().map_err(|_| "invalid record start")?;
    let last = to.parse::<Day>().map_err(|_| "invalid record end")?;
    let snap = snapshot(manifest, scope).ok_or("record scope unavailable")?;
    let needle = search.unwrap_or_default().trim().to_lowercase();
    let mut matching = snap
        .rows
        .iter()
        .filter(|row| {
            (first..=last).contains(&row.day())
                && kinds.contains(&row.kind())
                && row.matches(&needle)
        })
        .collect::<Vec<_>>();
    matching.sort_by_cached_key(|row| {
        (
            Reverse(row.day()),
            Reverse(row.wire_time(&snap.zone)),
            row.kind(),
            row.reference().id,
        )
    });
    let total = u32::try_from(matching.len()).map_err(|_| "record count exceeds limit")?;
    let items = matching
        .into_iter()
        .skip(page.offset as usize)
        .take(usize::from(page.limit))
        .map(|row| row.project(&snap.zone))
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
    })
}

pub(super) fn detail(
    manifest: &Manifest,
    scope: &Scope,
    record: &RecordRef,
) -> Result<RecordRow, String> {
    let snap = snapshot(manifest, scope).ok_or("record scope unavailable")?;
    let row = snap
        .rows
        .iter()
        .find(|row| &row.reference() == record)
        .ok_or("record no longer available")?;
    Ok(row.project(&snap.zone))
}
