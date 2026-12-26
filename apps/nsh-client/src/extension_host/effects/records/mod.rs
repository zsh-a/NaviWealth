//! Grant-scoped projection of the same saved records and pending drafts as the
//! native timeline. The native repositories retain all write authority.
use std::sync::Arc;

use crate::extension_host::queries::query_runtime::Cancellation;
mod index;
use index::{KindIndex, MatchIndex, ProjectionCache, Source as IndexSource};

use crate::{
    extension_host as extensions,
    features::{
        capture::{model::Status, workflow as capture},
        health::wearable,
        records::record_projection::ConfirmedRecords,
    },
    i18n::s,
    infrastructure::clock,
    shell::record_actions,
};
use jiff::{Timestamp, civil::Time, tz::TimeZone};
use navi_extensions::{
    Manifest, Page, PageRequest, PendingDraftsResult, RecordDateSpan, RecordDay, RecordDaySpending,
    RecordDaysResult, RecordIndex, RecordOrigin, RecordPosting, RecordRef, RecordRow,
    RecordSummary, RecordType, RecordWearableStatus, RecordsResult, ReviewWearableSync, Scope,
    WearableDayInput,
};
use navi_finance::{
    currency::Currency,
    journal::{Source, Transaction},
    review::{self as finance_review, FlowKind},
};
use navi_health::{
    meal::{Day, Meal, MealSlot},
    recognition::Lang,
    wearable::WearableDay,
    weight::records::Weight,
};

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
pub(in crate::extension_host) struct RecordSnapshot {
    sources: ConfirmedRecords,
    drafts: Vec<DraftIndex>,
    money: Option<Box<navi_extensions::RecordMoneyFilter>>,
    dining_revision: Option<u64>,
    cache: ProjectionCache,
    zone: TimeZone,
    lang: Lang,
    first: Day,
    last: Day,
    today: Day,
    kinds: Vec<RecordType>,
    day_index: bool,
    receipt_count: u32,
    statement_pending: bool,
    garmin: Option<GarminIndex>,
}

#[derive(Clone, PartialEq)]
struct GarminIndex {
    connected: bool,
    coverage: wearable::ReviewCoverage,
    earliest: Option<Day>,
    state: ReviewWearableSync,
}

impl GarminIndex {
    fn current() -> Self {
        Self {
            connected: wearable::connected(),
            coverage: wearable::review_coverage(),
            earliest: wearable::coverage_bounds().map(|(from, _)| from),
            state: wearable::projected_sync_state(wearable::sync_state(), wearable::progress()),
        }
    }

    fn status(
        &self,
        requested: (Day, Day),
        authorized: (Day, Day),
        today: Day,
    ) -> RecordWearableStatus {
        let anchor = self.earliest.unwrap_or(today);
        let to = anchor.plus_days(-1).min(authorized.1);
        let from = to
            .plus_days(-89)
            .max(authorized.0)
            .max(wearable::sync_floor(today));
        let earlier = (from <= to).then(|| RecordDateSpan {
            from: from.to_string(),
            to: to.to_string(),
        });
        RecordWearableStatus {
            connected: self.connected,
            covered: self.coverage.covers(requested.0, requested.1, today),
            sync_supported: requested.1.days_since(requested.0) < 90
                && wearable::review_sync_supported(requested.0, requested.1, today),
            state: self.state.clone(),
            earlier,
        }
    }
}

/// Borrow full domain records while selecting a page. Only selected rows are
/// owned by the result sent back to the UI thread.
#[derive(Clone, Copy)]
enum NativeRecord<'a> {
    Transaction(&'a Transaction),
    Meal(&'a Meal),
    Weight(&'a Weight),
    Garmin(Day, &'a WearableDay),
    Event(&'a extensions::EventRecord),
    Draft(&'a DraftIndex),
}

/// The bounded result transfers ownership of only the selected page.
enum SelectedRecord {
    Transaction(Transaction),
    Meal(Meal),
    Weight(Weight),
    Garmin(Day, WearableDay),
    Event(extensions::EventRecord),
    Draft(DraftIndex),
}

impl SelectedRecord {
    fn project(&self, zone: &TimeZone) -> RecordRow {
        let row = match self {
            Self::Transaction(row) => NativeRecord::Transaction(row),
            Self::Meal(row) => NativeRecord::Meal(row),
            Self::Weight(row) => NativeRecord::Weight(row),
            Self::Garmin(day, row) => NativeRecord::Garmin(*day, row),
            Self::Event(row) => NativeRecord::Event(row),
            Self::Draft(row) => NativeRecord::Draft(row),
        };
        row.project(zone)
    }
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

impl NativeRecord<'_> {
    fn into_owned(self) -> SelectedRecord {
        match self {
            Self::Transaction(row) => SelectedRecord::Transaction(row.clone()),
            Self::Meal(row) => SelectedRecord::Meal(row.clone()),
            Self::Weight(row) => SelectedRecord::Weight(*row),
            Self::Garmin(day, row) => SelectedRecord::Garmin(day, row.clone()),
            Self::Event(row) => SelectedRecord::Event(row.clone()),
            Self::Draft(row) => SelectedRecord::Draft(row.clone()),
        }
    }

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
    fn id(&self) -> std::borrow::Cow<'_, str> {
        match self {
            Self::Transaction(row) => row.id.as_str().into(),
            Self::Meal(row) => row.id.as_str().into(),
            Self::Event(row) => row.id.as_str().into(),
            Self::Draft(row) => row.id.as_str().into(),
            Self::Weight(_) | Self::Garmin(..) => self.day().to_string().into(),
        }
    }
    fn reference(&self) -> RecordRef {
        RecordRef {
            kind: self.kind(),
            id: self.id().into_owned(),
            day: self.day().to_string(),
        }
    }
    fn time(&self, zone: &TimeZone) -> Option<Time> {
        match self {
            Self::Transaction(row) => (!row.time_unknown).then(|| row.at.time()),
            Self::Meal(row) => row.occurrence.time(|| local_time(row.logged_at_ms, zone)),
            Self::Weight(row) => row.occurrence.time(|| local_time(row.logged_at_ms, zone)),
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
            Self::Transaction(row) => {
                crate::features::records::record_labels::transaction_title(row)
            }
            Self::Meal(row) => crate::features::health::meal_labels::meal_title(row),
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
    fn matches(&self, needle: &str, lang: Lang) -> bool {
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
            Self::Weight(_) | Self::Garmin(..) | Self::Draft(_) => {
                let strings = crate::i18n::strings(lang);
                contains(match self {
                    Self::Weight(_) => strings.weight,
                    Self::Garmin(..) => strings.garmin,
                    Self::Draft(row) => match row.status {
                        Status::Editing => strings.capture_prompt,
                        Status::Analyzing => strings.capture_reading,
                        Status::Ready => strings.capture_review,
                        Status::Failed => strings.capture_failed,
                    },
                    _ => unreachable!(),
                })
            }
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
                let mut summary = crate::extension_host::inputs::garmin_day(*day, (*row).clone())
                    .unwrap_or_else(|| WearableDayInput {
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
            linked_meal: None,
            actions: record_actions::available(&record),
            record,
            time,
            title: self.title(),
            summary,
        }
    }
}

fn authorized_window(manifest: &Manifest, scope: &Scope, today: Day) -> Option<(Day, Day)> {
    let days = manifest.inputs.records.as_ref()?.days;
    let range = scope.read_window(today.0, days)?;
    Some((Day(*range.start()), Day(*range.end())))
}

/// Keep file keys native. Resolve the live target and authorization on every mount.
pub(crate) fn record_photos(
    manifest: &Manifest,
    scope: &Scope,
    record: &RecordRef,
) -> Option<Vec<String>> {
    use crate::features::{health::wearable, records::attachments};
    record.check().ok()?;
    if !manifest
        .inputs
        .records
        .as_ref()?
        .kinds
        .contains(&record.kind)
    {
        return None;
    }
    let (first, last) = authorized_window(manifest, scope, clock::today())?;
    let day = record.day.parse::<Day>().ok()?;
    if !(first..=last).contains(&day) || record_actions::available(record).is_empty() {
        return None;
    }
    let kind = match record.kind {
        RecordType::Meal => "meal",
        RecordType::Transaction => "transaction",
        RecordType::Weight => "weight",
        RecordType::Event => "event",
        RecordType::Garmin => {
            return Some(attachments::current(
                "garmin",
                &format!("{}:{day}", wearable::selected_source()?),
            ));
        }
        RecordType::Draft => return None,
    };
    Some(attachments::current(kind, &record.id))
}

/// One declared date window; the kernel independently checks every requested
/// range, kind, and command. No ungranted category is loaded into this index.
pub(super) fn snapshot_for(
    manifest: &Manifest,
    scope: &Scope,
    query: &navi_extensions::Query,
) -> Option<RecordSnapshot> {
    use navi_extensions::Query;
    let (requested, money) = match query {
        Query::Records { kinds, money, .. } | Query::RecordDays { kinds, money, .. } => {
            (kinds.as_slice(), money.clone())
        }
        Query::RecordChoices { .. } => (&[RecordType::Transaction][..], None),
        Query::Record { record } => (std::slice::from_ref(&record.kind), None),
        Query::PendingDrafts { .. } => (&[RecordType::Draft][..], None),
        _ => return None,
    };
    snapshot(
        manifest,
        scope,
        requested,
        money,
        matches!(query, Query::Records { search: None, .. }),
    )
}

fn snapshot(
    manifest: &Manifest,
    scope: &Scope,
    requested: &[RecordType],
    money: Option<Box<navi_extensions::RecordMoneyFilter>>,
    link_meals: bool,
) -> Option<RecordSnapshot> {
    let spec = manifest.inputs.records.as_ref()?;
    let zone = clock::zone();
    let today = clock::today();
    let (first, last) = authorized_window(manifest, scope, today)?;
    let has = |kind| spec.kinds.contains(&kind) && requested.contains(&kind);
    let sources = ConfirmedRecords::capture(has);
    let drafts = if has(RecordType::Draft) {
        capture::project(|drafts| {
            drafts
                .iter()
                .filter_map(|draft| {
                    let day = clock::day_of(draft.created_at_ms);
                    (first..=last).contains(&day).then(|| DraftIndex {
                        id: draft.id.clone(),
                        day,
                        at_ms: draft.created_at_ms,
                        status: draft.status,
                        count: draft.records.len() as u32,
                    })
                })
                .collect()
        })
    } else {
        Vec::new()
    };
    let joint =
        spec.day_index && has(RecordType::Meal) && has(RecordType::Transaction) && link_meals;
    Some(RecordSnapshot {
        sources,
        drafts,
        money,
        dining_revision: joint.then(crate::features::dining::revision),
        cache: nsh_core::prelude::global::<ProjectionCache>().get_untracked(),
        zone,
        lang: s().lang,
        first,
        last,
        today,
        kinds: spec.kinds.clone(),
        day_index: spec.day_index,
        receipt_count: if spec.day_index
            && has(RecordType::Draft)
            && spec.kinds.contains(&RecordType::Transaction)
        {
            crate::features::import::statement_import::receipt_count() as u32
        } else {
            0
        },
        statement_pending: spec.day_index
            && has(RecordType::Draft)
            && spec.kinds.contains(&RecordType::Transaction)
            && crate::features::import::statement_import::statement_pending(),
        garmin: (spec.day_index && has(RecordType::Garmin)).then(GarminIndex::current),
    })
}

/// Project only dates from the same authorized match index as the timeline.
/// The native picker does not send the entire history to the extension.
pub(crate) fn calendar_marks(
    extension: String,
    scope: Scope,
    request: navi_extensions::RecordCalendar,
    active: std::rc::Rc<dyn Fn() -> bool>,
) -> nsh_core::prelude::Memo<std::collections::BTreeSet<Day>> {
    use nsh_core::prelude::*;
    let marks = signal(std::collections::BTreeSet::new());
    effect(move || {
        let kinds = request.filter.kinds();
        let source = extensions::get(&extension)
            .filter(|_| active())
            .and_then(|owner| {
                snapshot(
                    owner.manifest(),
                    &scope,
                    kinds,
                    request.money.clone(),
                    false,
                )
            });
        let Some(source) = source else {
            marks.set(Default::default());
            return;
        };
        let search = request.search.clone();
        let weights_only = request.weights_only;
        let cancel = Cancellation::default();
        let worker = cancel.clone();
        cleanup(move || cancel.cancel());
        spawn(async move {
            let result = blocking(move || {
                source
                    .matching(kinds, search.as_deref(), weights_only, &worker)
                    .map(|index| index.dates())
            })
            .await;
            match result {
                Ok(Ok(days)) => marks.set(days),
                _ => {
                    marks.set(Default::default());
                    crate::ui::toast::show_toast(
                        crate::i18n::catalog::copy(
                            "Couldn't load record dates",
                            "无法加载记录日期",
                        ),
                        None,
                    );
                }
            }
        });
    });
    computed(move || marks.get())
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

fn project_day(
    day: Day,
    rows: &[NativeRecord<'_>],
    cancellation: &Cancellation,
) -> Result<RecordDay, String> {
    let mut ledger = Vec::new();
    let mut kcal = None;
    let mut weight_kg = None;
    let mut garmin = false;
    for (position, row) in rows.iter().enumerate() {
        if position.is_multiple_of(256) {
            cancellation.check()?;
        }
        match row {
            NativeRecord::Transaction(row) => ledger.push(*row),
            NativeRecord::Meal(row) => *kcal.get_or_insert(0.0) += row.total().kcal,
            NativeRecord::Weight(row) => weight_kg = Some(row.kg),
            NativeRecord::Garmin(..) => garmin = true,
            NativeRecord::Event(_) | NativeRecord::Draft(_) => {}
        }
    }
    let mut spending = Vec::new();
    for currency in Currency::ALL {
        cancellation.check()?;
        let flow = finance_review::flow_in_refs(
            ledger.iter().copied(),
            day.0,
            day.0,
            currency,
            FlowKind::Spending,
        );
        if flow.records > 0 {
            spending.push(RecordDaySpending {
                currency: currency.code().into(),
                minor: flow.total.to_string(),
            });
        }
    }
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
    fn kind_index(
        &self,
        kind: RecordType,
        cancellation: &Cancellation,
    ) -> Result<Option<Arc<KindIndex>>, String> {
        let source = match kind {
            RecordType::Transaction => self
                .sources
                .transactions
                .clone()
                .map(IndexSource::Transactions),
            RecordType::Meal => self.sources.meals.clone().map(IndexSource::Meals),
            RecordType::Weight => self.sources.weights.clone().map(IndexSource::Weights),
            RecordType::Garmin => self.sources.garmin.clone().map(IndexSource::Garmin),
            RecordType::Event => self.sources.events.clone().map(IndexSource::Events),
            RecordType::Draft => Some(IndexSource::Drafts(self.drafts.clone())),
        };
        source
            .map(|source| {
                self.cache.kind(
                    source,
                    (self.first, self.last),
                    self.zone.clone(),
                    cancellation,
                )
            })
            .transpose()
    }

    fn range(&self, from: &str, to: &str) -> Result<(Day, Day), String> {
        parse_range(from, to, (self.first, self.last))
    }

    /// Most recently used first. Never enumerate inactive, unposted or
    /// out-of-window account names from the owner's portfolio.
    fn choices(
        &self,
        range: (&str, &str),
        field: navi_extensions::RecordChoiceField,
        search: Option<&str>,
        page: &PageRequest,
        cancellation: &Cancellation,
    ) -> Result<Page<String>, String> {
        use navi_extensions::RecordChoiceField;
        use navi_finance::account::AccountKind;
        let (from, to) = self.range(range.0, range.1)?;
        page.check()?;
        let journal = self
            .sources
            .transactions
            .as_ref()
            .ok_or("transactions outside record scope")?;
        let range = crate::features::finance::ledger::transaction_range(journal, from.0, to.0);
        let needle = search.unwrap_or_default().trim().to_lowercase();
        let mut seen = std::collections::HashSet::new();
        let mut names = Vec::new();
        for (i, tx) in journal[range].iter().rev().enumerate() {
            if i.is_multiple_of(256) {
                cancellation.check()?;
            }
            for p in &tx.postings {
                let kind = p.account.kind();
                if match field {
                    RecordChoiceField::Account => kind.is_own(),
                    RecordChoiceField::Category => {
                        matches!(kind, AccountKind::Expenses | AccountKind::Income)
                    }
                } && seen.insert(p.account.as_str())
                    && (needle.is_empty() || p.account.name().to_lowercase().contains(&needle))
                {
                    names.push(p.account.as_str());
                }
            }
        }
        let total = u32::try_from(names.len()).map_err(|_| "too many record choices")?;
        let items = names
            .into_iter()
            .skip(page.offset as usize)
            .take(usize::from(page.limit))
            .map(str::to_string)
            .collect();
        Ok(Page {
            total,
            offset: page.offset,
            limit: page.limit,
            items,
        })
    }

    fn matching(
        &self,
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
        cancellation: &Cancellation,
    ) -> Result<Arc<MatchIndex>, String> {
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
        let mut indexes = Vec::new();
        for kind in kinds {
            if let Some(index) = self.kind_index(*kind, cancellation)? {
                indexes.push(index);
            }
        }
        self.cache.matching(
            indexes,
            search.unwrap_or_default().trim().to_lowercase(),
            self.lang,
            weights_only,
            self.money.clone(),
            cancellation,
        )
    }

    fn index(
        &self,
        requested: (Day, Day),
        kinds: &[RecordType],
        matching: &MatchIndex,
        days: Vec<Day>,
        cancellation: &Cancellation,
    ) -> Result<RecordIndex, String> {
        let (previous, next) = matching.neighbors(requested);
        let days = days
            .into_iter()
            .map(|day| matching.summary(day, cancellation))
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

    fn prepare_query(
        &self,
        range: (&str, &str),
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
        page: &PageRequest,
        cancellation: &Cancellation,
    ) -> Result<PreparedRecords, String> {
        let (from, to) = range;
        let requested = self.range(from, to)?;
        page.check()?;
        let matching = self.matching(kinds, search, weights_only, cancellation)?;
        let range = matching.range(requested);
        let total = u32::try_from(range.len()).map_err(|_| "record count exceeds limit")?;
        let start = range
            .start
            .saturating_add(page.offset as usize)
            .min(range.end);
        let end = start.saturating_add(usize::from(page.limit)).min(range.end);
        let native: Vec<_> = matching.page(start..end).collect();
        let index = if self.day_index && !kinds.contains(&RecordType::Draft) {
            let mut days = Vec::new();
            for row in &native {
                let day = row.day();
                if days.last().copied() != Some(day) {
                    days.push(day);
                }
            }
            Some(self.index(requested, kinds, &matching, days, cancellation)?)
        } else {
            None
        };
        let items = native.into_iter().map(NativeRecord::into_owned).collect();
        Ok(PreparedRecords {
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

    fn prepare_detail(
        &self,
        record: &RecordRef,
        cancellation: &Cancellation,
    ) -> Result<SelectedRecord, String> {
        let (day, _) = self
            .range(&record.day, &record.day)
            .map_err(|_| "record no longer available")?;
        if !self.kinds.contains(&record.kind) {
            return Err("record no longer available".into());
        }
        self.kind_index(record.kind, cancellation)?
            .and_then(|index| index.detail(record, day).map(NativeRecord::into_owned))
            .ok_or_else(|| "record no longer available".into())
    }

    #[cfg(test)]
    pub(super) fn detail(&self, record: &RecordRef) -> Result<RecordRow, String> {
        Ok(self
            .prepare_detail(record, &Cancellation::default())?
            .project(&self.zone))
    }

    fn prepare_days(
        &self,
        from: &str,
        to: &str,
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
        cancellation: &Cancellation,
    ) -> Result<RecordDaysResult, String> {
        if !self.day_index || kinds.contains(&RecordType::Draft) {
            return Err("record calendar requires the declared confirmed-record index".into());
        }
        let requested = self.range(from, to)?;
        if requested.1.days_since(requested.0) >= navi_extensions::MAX_CALENDAR_DAYS.into() {
            return Err("record calendar requires at most 366 inclusive days".into());
        }
        let matching = self.matching(kinds, search, weights_only, cancellation)?;
        let days = (0..=requested.1.days_since(requested.0))
            .map(|offset| requested.0.plus_days(offset))
            .collect();
        Ok(RecordDaysResult {
            from: from.into(),
            to: to.into(),
            kinds: kinds.to_vec(),
            index: self.index(requested, kinds, &matching, days, cancellation)?,
        })
    }

    #[cfg(test)]
    pub(super) fn days(
        &self,
        from: &str,
        to: &str,
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
    ) -> Result<RecordDaysResult, String> {
        self.prepare_days(
            from,
            to,
            kinds,
            search,
            weights_only,
            &Cancellation::default(),
        )
    }

    fn prepare_drafts(
        &self,
        page: &PageRequest,
        cancellation: &Cancellation,
    ) -> Result<Page<SelectedRecord>, String> {
        if !self.day_index || !self.kinds.contains(&RecordType::Draft) {
            return Err("pending drafts require the declared Draft index".into());
        }
        page.check()?;
        let matching = self.matching(&[RecordType::Draft], None, false, cancellation)?;
        let range = matching.range((self.first, self.last));
        let total = u32::try_from(range.len()).map_err(|_| "record count exceeds limit")?;
        let start = range
            .start
            .saturating_add(page.offset as usize)
            .min(range.end);
        let end = start.saturating_add(usize::from(page.limit)).min(range.end);
        Ok(Page {
            offset: page.offset,
            limit: page.limit,
            total,
            items: matching
                .page(start..end)
                .map(NativeRecord::into_owned)
                .collect(),
        })
    }

    #[cfg(test)]
    pub(super) fn pending_drafts(&self, page: &PageRequest) -> Result<PendingDraftsResult, String> {
        Ok(PendingDraftsResult {
            receipt_count: self.receipt_count,
            receipt_action: None,
            statement_pending: self.statement_pending,
            page: project_page(
                self.prepare_drafts(page, &Cancellation::default())?,
                &self.zone,
            ),
        })
    }

    #[cfg(test)]
    pub(super) fn query(
        &self,
        from: &str,
        to: &str,
        kinds: &[RecordType],
        search: Option<&str>,
        weights_only: bool,
        page: &PageRequest,
    ) -> Result<RecordsResult, String> {
        Ok(self
            .prepare_query(
                (from, to),
                kinds,
                search,
                weights_only,
                page,
                &Cancellation::default(),
            )?
            .project(&self.zone))
    }
}

struct PreparedRecords {
    from: String,
    to: String,
    kinds: Vec<RecordType>,
    page: Page<SelectedRecord>,
    index: Option<RecordIndex>,
}

fn project_page(page: Page<SelectedRecord>, zone: &TimeZone) -> Page<RecordRow> {
    Page {
        offset: page.offset,
        limit: page.limit,
        total: page.total,
        items: page
            .items
            .into_iter()
            .map(|row| row.project(zone))
            .collect(),
    }
}

impl PreparedRecords {
    fn project(self, zone: &TimeZone) -> RecordsResult {
        RecordsResult {
            from: self.from,
            to: self.to,
            kinds: self.kinds,
            page: project_page(self.page, zone),
            index: self.index,
        }
    }
}

/// The worker selects and aggregates immutable rows. Only the returned page
/// consults owner UI state for titles and available actions.
pub(super) async fn native_query(
    snapshot: RecordSnapshot,
    request: navi_extensions::Query,
    cancellation: Cancellation,
) -> Result<serde_json::Value, String> {
    use navi_extensions::Query;
    let link_meals = snapshot.dining_revision.is_some();
    let zone = snapshot.zone.clone();
    let (receipt_count, statement_pending) = (snapshot.receipt_count, snapshot.statement_pending);
    enum Prepared {
        Records(PreparedRecords),
        Detail(SelectedRecord),
        Choices(navi_extensions::RecordChoicesResult),
        Days(RecordDaysResult),
        Drafts(Page<SelectedRecord>),
    }
    let worker_cancellation = cancellation.clone();
    let prepared = nsh_core::prelude::blocking(move || -> Result<Prepared, String> {
        worker_cancellation.check()?;
        Ok(match request {
            Query::Records {
                from,
                to,
                kinds,
                search,
                weights_only,
                page,
                ..
            } => Prepared::Records(snapshot.prepare_query(
                (&from, &to),
                &kinds,
                search.as_deref(),
                weights_only,
                &page,
                &worker_cancellation,
            )?),
            Query::Record { record } => {
                Prepared::Detail(snapshot.prepare_detail(&record, &worker_cancellation)?)
            }
            Query::RecordChoices {
                from,
                to,
                field,
                search,
                page,
            } => Prepared::Choices(navi_extensions::RecordChoicesResult {
                field,
                page: snapshot.choices(
                    (&from, &to),
                    field,
                    search.as_deref(),
                    &page,
                    &worker_cancellation,
                )?,
            }),
            Query::RecordDays {
                from,
                to,
                kinds,
                search,
                weights_only,
                ..
            } => Prepared::Days(snapshot.prepare_days(
                &from,
                &to,
                &kinds,
                search.as_deref(),
                weights_only,
                &worker_cancellation,
            )?),
            Query::PendingDrafts { page } => {
                Prepared::Drafts(snapshot.prepare_drafts(&page, &worker_cancellation)?)
            }
            _ => return Err("not a record query".into()),
        })
    })
    .await
    .map_err(|error| error.to_string())??;
    cancellation.check()?;
    match prepared {
        Prepared::Records(rows) => {
            let mut result = rows.project(&zone);
            if link_meals {
                let ids = result
                    .page
                    .items
                    .iter()
                    .filter(|row| row.record.kind == RecordType::Transaction)
                    .map(|row| row.record.id.as_str())
                    .collect::<Vec<_>>();
                let mut links = crate::features::dining::timeline_links(&ids)?;
                for row in &mut result.page.items {
                    if row.record.kind == RecordType::Transaction {
                        row.linked_meal = links.remove(&row.record.id);
                    }
                }
            }
            serde_json::to_value(result)
        }
        Prepared::Detail(row) => serde_json::to_value(row.project(&zone)),
        Prepared::Choices(page) => serde_json::to_value(page),
        Prepared::Days(days) => serde_json::to_value(days),
        Prepared::Drafts(page) => serde_json::to_value(PendingDraftsResult {
            receipt_count,
            receipt_action: crate::features::import::statement_import::receipt_action(
                receipt_count,
                statement_pending,
            )
            .await?,
            statement_pending,
            page: project_page(page, &zone),
        }),
    }
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{
        finance::ledger as finance,
        health::{meals, weights},
    };
    use navi_extensions::Scope;
    use navi_finance::{
        account::{Account, AccountKind},
        journal::{self, Entry},
    };
    use navi_health::nutrition::{Food, FoodSource, Nutrients};
    use nsh_core::{prelude::*, storage::Storage};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use serde_json::json;

    fn reader(index: bool) -> Manifest {
        Manifest::parse(&json!({
            "id":"record-index-test","name":"Record index fixture","version":"1.0.0","api":"4",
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
            occurrence: Default::default(),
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
            model: None,
            prompt_version: None,
            extension_origin: None,
        })
        .unwrap();
    }

    fn garmin_day(day: Day, steps: u32) {
        let body = serde_json::to_string(&WearableDay {
            day: day.to_string(),
            steps: Some(steps),
            ..Default::default()
        })
        .unwrap();
        crate::infrastructure::database::with(|connection| {
            connection.execute(
                "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,?3)",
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
        crate::infrastructure::database::open().unwrap();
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
        wearable::load().unwrap();
        draft("draft-recent", focus);
        draft("draft-old", today.plus_days(-80));
        draft("draft-outside", today.plus_days(-120));

        let manifest = reader(true);
        let kinds = [Kind::Transaction, Kind::Meal, Kind::Weight, Kind::Garmin];
        let query = navi_extensions::Query::Records {
            from: focus.to_string(),
            to: focus.to_string(),
            kinds: kinds.to_vec(),
            search: None,
            weights_only: false,
            money: None,
            page: PageRequest {
                offset: 0,
                limit: 2,
            },
        };
        let pending = navi_extensions::Query::PendingDrafts {
            page: PageRequest {
                offset: 0,
                limit: 2,
            },
        };
        let snap = snapshot_for(&manifest, &Scope::Page, &query).unwrap();
        assert!(snap.drafts.is_empty());
        let drafts_only = snapshot_for(&manifest, &Scope::Page, &pending).unwrap();
        assert!(drafts_only.sources.transactions.is_none());
        assert!(drafts_only.sources.meals.is_none());
        assert!(drafts_only.sources.weights.is_none());
        assert!(drafts_only.sources.garmin.is_none());
        assert_eq!(drafts_only.drafts.len(), 2);
        let repeated = snapshot_for(&manifest, &Scope::Page, &query).unwrap();
        assert!(Arc::ptr_eq(
            snap.sources.transactions.as_ref().unwrap(),
            repeated.sources.transactions.as_ref().unwrap()
        ));
        assert!(Arc::ptr_eq(
            snap.sources.meals.as_ref().unwrap(),
            repeated.sources.meals.as_ref().unwrap()
        ));
        assert!(Arc::ptr_eq(
            snap.sources.garmin.as_ref().unwrap(),
            repeated.sources.garmin.as_ref().unwrap()
        ));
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
        assert_eq!(status.state, ReviewWearableSync::Idle);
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
        let full = snap
            .days(&first.to_string(), &today.to_string(), &body, None, false)
            .unwrap();
        assert_eq!(full.index.days.len(), 100);
        assert!(
            snap.days(
                &first.plus_days(-1).to_string(),
                &today.to_string(),
                &body,
                None,
                false
            )
            .is_err()
        );
        let without_index = snapshot_for(&reader(false), &Scope::Page, &query).unwrap();
        assert!(
            without_index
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
        assert!(
            without_index
                .days(&start, &end, &body, None, false)
                .is_err()
        );
        assert!(
            without_index
                .pending_drafts(&PageRequest {
                    offset: 0,
                    limit: 2
                })
                .is_err()
        );

        let drafts = drafts_only
            .pending_drafts(&PageRequest {
                offset: 0,
                limit: 1,
            })
            .unwrap();
        drafts.check().unwrap();
        assert_eq!(drafts.page.total, 2);
        assert_eq!(drafts.page.items[0].record.id, "draft-recent");
        let old = drafts_only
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
        let mixed = drafts_only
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
            drafts_only.detail(&old.page.items[0].record).unwrap(),
            old.page.items[0]
        );

        let scope = Scope::Review {
            from: today.plus_days(-4).to_string(),
            to: today.plus_days(-2).to_string(),
        };
        let scoped = snapshot_for(&manifest, &scope, &query).unwrap();
        let scoped_drafts = snapshot_for(&manifest, &scope, &pending).unwrap();
        assert_eq!(
            scoped_drafts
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
        assert!(scoped_drafts.detail(&old.page.items[0].record).is_err());
        // Parked integration coverage remains available with historical data;
        // a provider that is not installed has no live connection status.
        Storage::set_item(
            "nw.1.integration.state.garmin-health",
            json!({"state":{},"coverage":[{"from":today.plus_days(-20).to_string(),"to":today.to_string()}],"last_success_ms":clock::now_ms()}).to_string(),
        ).unwrap();
        let refreshed = snapshot_for(&manifest, &Scope::Page, &query).unwrap();
        assert!(snap != refreshed);
        let loaded = refreshed
            .days(&focused, &focused, &body, None, false)
            .unwrap()
            .index
            .garmin
            .unwrap();
        assert!(!loaded.connected && loaded.covered && loaded.sync_supported);
        assert_eq!(
            loaded.earlier,
            Some(RecordDateSpan {
                from: first.to_string(),
                to: today.plus_days(-21).to_string()
            })
        );
        assert_eq!(loaded.state, ReviewWearableSync::Idle);
        text("Exact record index and native scope checked")
    }

    #[test]
    fn large_journal_reuses_range_search_and_identity_indexes_without_native_owner() {
        let today: Day = "2026-12-07".parse().unwrap();
        let cash = Account::new_in(AccountKind::Assets, "Scale cash", Currency::CNY).unwrap();
        let expense =
            Account::new_in(AccountKind::Expenses, "Scale expense", Currency::CNY).unwrap();
        let rows = Arc::new(
            (0..50_000)
                .map(|index| {
                    let day = today.plus_days(-999 + index / 50);
                    journal::spend(
                        Entry {
                            id: format!("txn-{index:05}"),
                            at: day.0.at(12, 0, 0, 0),
                            payee: "Fixture".into(),
                            note: if index >= 49_950 {
                                format!("咖啡 {index}")
                            } else {
                                String::new()
                            },
                            source: Source::Manual,
                        },
                        &cash,
                        &expense,
                        3,
                    )
                    .unwrap()
                })
                .collect::<Vec<_>>(),
        );
        let snapshot = RecordSnapshot {
            money: None,
            dining_revision: None,
            drafts: Vec::new(),
            sources: ConfirmedRecords {
                transactions: Some(rows.clone()),
                ..Default::default()
            },
            cache: ProjectionCache::default(),
            zone: TimeZone::UTC,
            lang: Lang::En,
            first: today.plus_days(-3659),
            last: today,
            today,
            kinds: vec![RecordType::Transaction],
            day_index: true,
            receipt_count: 0,
            statement_pending: false,
            garmin: None,
        };
        let copied = snapshot.clone();
        assert!(Arc::ptr_eq(
            &rows,
            copied.sources.transactions.as_ref().unwrap()
        ));
        let local = today.plus_days(-1).to_string();
        let kinds = [RecordType::Transaction];
        let request = PageRequest {
            offset: 2,
            limit: 3,
        };
        let queried_day = today.plus_days(-1);
        let prepared = std::thread::spawn(move || {
            let cancellation = Cancellation::default();
            let cancelled = Cancellation::default();
            cancelled.cancel();
            assert!(copied.matching(&kinds, None, false, &cancelled).is_err());
            let original = copied.matching(&kinds, None, false, &cancellation).unwrap();
            let kind = copied.kind_index(RecordType::Transaction, &cancellation).unwrap().unwrap();
            let range = original.range((queried_day, queried_day));
            assert_eq!(range.len(), 50); // 50,000 source rows, exactly one partition.
            assert_eq!(original.cached_days(), 0);
            let result = copied.prepare_query((&local, &local), &kinds, None, false, &request, &cancellation).unwrap();
            let ids: Vec<_> = original.page(range.start + 2..range.start + 5).map(|row| row.id().into_owned()).collect();
            assert_eq!(ids, ["txn-49902", "txn-49903", "txn-49904"]);
            assert_eq!(original.cached_days(), 1);
            // Deep offset does not walk or sort previous records. It reuses the
            // same immutable range and the complete day's exact summary.
            let tail = copied.prepare_query((&local, &local), &kinds, Some("   "), false, &PageRequest { offset: 47, limit: 3 }, &cancellation).unwrap();
            assert_eq!(tail.page.total, 50);
            assert_eq!(tail.page.items.len(), 3);
            assert_eq!(tail.index, result.index);
            assert_eq!(original.cached_days(), 1);
            assert!(Arc::ptr_eq(&original, &copied.matching(&kinds, None, false, &cancellation).unwrap()));
            let detail_ref = RecordRef { kind: RecordType::Transaction, id: "txn-49999".into(), day: today.to_string() };
            assert!(matches!(copied.prepare_detail(&detail_ref, &cancellation).unwrap(), SelectedRecord::Transaction(row) if row.id == detail_ref.id));
            assert!(Arc::ptr_eq(&kind,&copied.kind_index(RecordType::Transaction,&cancellation).unwrap().unwrap()));
            let wrong_day = RecordRef { day: local.clone(), ..detail_ref.clone() };
            assert!(copied.prepare_detail(&wrong_day, &cancellation).is_err());
            let calendar = copied.prepare_days(&today.plus_days(-365).to_string(), &today.to_string(), &kinds, None, false, &cancellation).unwrap();
            calendar.check().unwrap();
            assert_eq!(calendar.index.days.len(), 366);
            assert_eq!(original.cached_days(), 366);
            assert!(copied.prepare_days(&today.plus_days(-366).to_string(), &today.to_string(), &kinds, None, false, &cancellation).is_err());
            // Search is a distinct exact filter, normalized once. Repeated
            // pagination and calendar requests share its match projection.
            let search = copied.matching(&kinds, Some(" fixture "), false, &cancellation).unwrap();
            assert!(Arc::ptr_eq(&search, &copied.matching(&kinds, Some("FIXTURE"), false, &cancellation).unwrap()));
            assert!(!Arc::ptr_eq(&original, &search));
            assert_eq!(search.range((queried_day, queried_day)).len(), 50);
            assert_eq!(copied.matching(&kinds, Some("not present"), false, &cancellation).unwrap().range((copied.first,copied.last)).len(), 0);
            // Refining a rare match only visits those rows. Day summaries
            // and neighbors still describe the exact new search.
            let narrow = copied.matching(&kinds, Some("咖啡"), false, &cancellation).unwrap();
            assert_eq!(narrow.visited, 50_000);
            assert_eq!(narrow.summary(today, &cancellation).unwrap().records, 50);
            let exact = copied.matching(&kinds, Some("咖啡 49999"), false, &cancellation).unwrap();
            assert_eq!(exact.visited, 50);
            assert_eq!(exact.summary(today, &cancellation).unwrap().records, 1);
            assert_eq!(exact.neighbors((queried_day, queried_day)), (None, Some(today)));
            let empty = copied.matching(&kinds, Some("not present either"), false, &cancellation).unwrap();
            assert_eq!(empty.visited, 0);
            // Returning to the full timeline touches its LRU slot.
            assert!(Arc::ptr_eq(&original, &copied.matching(&kinds, None, false, &cancellation).unwrap()));
            let broader = copied.matching(&kinds, Some("咖"), false, &cancellation).unwrap();
            assert_eq!(broader.visited, 50_000);
            assert_eq!(broader.range((today, today)).len(), 50);
            // A narrower term must not reuse matches from a different amount range.
            let mut filtered = copied.clone();
            filtered.money = Some(Box::new(navi_extensions::RecordMoneyFilter {
                account_id:None,category_id:None,account: Some("CASH".into()), category: Some("expense".into()),
                currency: Some("CNY".into()), min_minor: Some("4".into()), max_minor: None,
            }));
            assert_eq!(filtered.matching(&kinds, Some("咖"), false, &cancellation).unwrap().range((filtered.first, today)).len(), 0);
            filtered.money.as_mut().unwrap().min_minor = Some("3".into());
            let matches = filtered.matching(&kinds, Some("咖啡"), false, &cancellation).unwrap();
            assert_eq!(matches.range((filtered.first, today)).len(), 50);
            assert_eq!(matches.summary(today, &cancellation).unwrap().spending[0].minor, "150");
            let choices=|field|copied.choices((&local,&local),field,Some("ScALe"),&PageRequest{offset:0,limit:1},&cancellation).unwrap().items;
            assert_eq!(choices(navi_extensions::RecordChoiceField::Account),[cash.as_str()]);
            assert_eq!(choices(navi_extensions::RecordChoiceField::Category),[expense.as_str()]);
            let filter=filtered.money.as_mut().unwrap();
            filter.account=None;
            filter.category=None;
            filter.account_id=Some(cash.to_string());
            filter.category_id=Some(expense.to_string());
            assert_eq!(filtered.matching(&kinds,Some("咖啡"),false,&cancellation).unwrap().range((today,today)).len(),50);
            filtered.money.as_mut().unwrap().account_id=Some("资产:cash".into());
            assert_eq!(filtered.matching(&kinds,Some("咖啡"),false,&cancellation).unwrap().range((today,today)).len(),0);
            // Replacement of the immutable source evicts old revision slots;
            // an already running reader can still use its own original Arc.
            let mut revised = copied.clone();
            let mut journal = revised.sources.transactions.take().unwrap().as_ref().clone();
            journal.pop();
            revised.sources.transactions = Some(Arc::new(journal));
            assert!(revised.matching(&kinds,None,false,&cancelled).is_err());
            assert!(Arc::ptr_eq(&original,&copied.matching(&kinds,None,false,&cancellation).unwrap()));
            let next = revised.matching(&kinds, None, false, &cancellation).unwrap();
            assert!(!Arc::ptr_eq(&next,&original));
            assert_eq!(next.range((today,today)).len(), 49);
            assert_eq!(original.range((today,today)).len(), 50);
            assert!(revised.prepare_detail(&detail_ref, &cancellation).is_err());
            result
        }).join().unwrap();
        assert_eq!(prepared.page.total, 50);
        assert_eq!(prepared.page.items.len(), 3);
        let index = prepared.index.unwrap();
        assert_eq!(index.previous, Some(today.plus_days(-2).to_string()));
        assert_eq!(index.next, Some(today.to_string()));
        assert_eq!(index.days[0].records, 50);
        assert_eq!(index.days[0].spending[0].minor, "150");
    }

    #[test]
    fn record_index_keeps_complete_filtered_days_and_independent_drafts() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Exact record index and native scope checked")
            .unwrap();
    }
}
