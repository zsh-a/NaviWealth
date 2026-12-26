//! Revision keys describe the sources read by a query, not every capability
//! declared by its package. A finite source-mask memo is shared by all views.
use std::{cell::Cell, collections::HashMap};

use navi_extensions::{HealthSeriesKind, Manifest, Permission, Query, RecordType};
use nsh_core::prelude::*;

use crate::{
    extension_host::storage::events,
    features::{
        capture::workflow as capture,
        finance::{catalog, history, ledger as finance, market, valuation},
        health::{body_metrics, meals, wearable, weights},
        import::statement_import,
        review::{notes, reading},
        settings::preferences as settings,
    },
    infrastructure::clock,
};

/// Internal only: bit positions are never persisted or exposed to extensions.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(in crate::extension_host) struct SourceSet(u64);

impl SourceSet {
    fn contains(self, source: Self) -> bool {
        self.0 & source.0 == source.0
    }
}

impl std::ops::BitOr for SourceSet {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for SourceSet {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

type Observer = Box<dyn Fn()>;

/// Allocate bits and bind their observers together. A new source cannot be
/// selected by a query without also defining what invalidates it.
macro_rules! source_observers {
    ($($name:ident => $observer:expr),+ $(,)?) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms,
            reason = "each discriminant reuses its source constant's name")]
        enum Source { $($name),+ }
        $(const $name: SourceSet = SourceSet(1 << Source::$name as u8);)+

        fn observers(set: SourceSet) -> Vec<Observer> {
            let mut subscriptions: Vec<Observer> = Vec::new();
            $(if set.contains($name) {
                subscriptions.push(Box::new($observer));
            })+
            subscriptions
        }
    };
}

// Subscribe to the selected value rather than every change to its parent.
macro_rules! selected {
    ($read:expr) => {{
        let value = computed($read);
        move || {
            value.get();
        }
    }};
}

source_observers! {
    JOURNAL => || { finance::transactions_snapshot(); },
    ACCOUNTS => || {
        finance::accounts_snapshot();
        finance::archived_accounts();
        finance::checks_snapshot();
        finance::purposes_snapshot();
        finance::plans_snapshot();
    },
    HOLDINGS => || { finance::holdings_snapshot(); },
    RATES => || { finance::rates_snapshot(); },
    PRICES => {
        let watched = computed(catalog::watched);
        move || {
            watched.get();
            clock::market_days();
            market::price_provenance_revision();
            market::rate_requests_snapshot();
            crate::extension_host::effects::portfolio_quote_refresh();
        }
    },
    ARCHIVE => || { history::revision(); },
    SNAPSHOTS => || { valuation::revision(); },
    MEALS => || {
        meals::observe_changes();
        crate::features::dining::observe_changes();
    },
    WEIGHTS => weights::observe_changes,
    WEARABLE_DATA => selected!(wearable::snapshot),
    BODY => body_metrics::observe_changes,
    GOAL => selected!(settings::goal),
    BUDGET => selected!(finance::monthly_budget),
    DRAFTS => || {
        capture::observe_changes();
        statement_import::generation();
    },
    EVENTS => events::observe_records,
    NOTES => notes::observe_changes,
    READING => reading::observe_changes,
    MODEL => selected!(|| settings::ready_account().is_some()),
    PRICE_JOBS => history::observe_price_jobs,
    // Namespace clocks are read by stamp(), outside the shared domain memo.
    PRIVATE => || {},
    WEARABLE_STATUS => selected!(|| (
        wearable::sync_state(), wearable::connected(),
        wearable::last_sync_ms(), wearable::progress(),
    )),
    INTEGRATION_STATUS => crate::extension_host::capabilities::integrations::observe_status,
    WEARABLE_OWN_DATA => wearable::observe_sources,
    WEARABLE_COVERAGE => selected!(|| (wearable::connected(), wearable::review_coverage())),
    WEIGHT_GOAL => selected!(settings::goal_kg),
    FAVORITES => selected!(crate::features::health::favorites::any),
    TODAY_STATE => selected!(crate::features::review::today_projection::first_use),
    EVENT_KINDS => || { events::enabled_kinds().with(|_| ()); },
    EVENT_FACTS => {
        let facts = computed(crate::extension_host::reading_fact_state);
        move || {
            events::fact_kinds().with(|_| ());
            facts.get();
        }
    },
    HEIGHT => selected!(settings::height_cm),
    WEEK_START => selected!(|| crate::i18n::s().week_start()),
    CASH_PLANS => selected!(crate::extension_host::storage::publications::cash_source),
    RESERVE => selected!(crate::extension_host::storage::publications::budget_reserve),
}

fn wearable() -> SourceSet {
    WEARABLE_DATA | WEARABLE_STATUS | WEARABLE_COVERAGE
}

fn financial() -> SourceSet {
    JOURNAL | ACCOUNTS | HOLDINGS | RATES
}

fn health_observations() -> SourceSet {
    MEALS | WEIGHTS | WEARABLE_DATA | GOAL
}

fn health() -> SourceSet {
    health_observations() | WEARABLE_STATUS | WEARABLE_COVERAGE | BODY | WEIGHT_GOAL
}

fn record(kind: RecordType) -> SourceSet {
    match kind {
        RecordType::Transaction => JOURNAL | HOLDINGS,
        RecordType::Meal => MEALS,
        RecordType::Weight => WEIGHTS,
        RecordType::Garmin => wearable(),
        RecordType::Event => EVENTS,
        RecordType::Draft => DRAFTS,
    }
}

pub(in crate::extension_host) fn sources(query: &Query) -> SourceSet {
    match query {
        Query::TodaySummary {} => {
            JOURNAL
                | HEIGHT
                | WEEK_START
                | health_observations()
                | BODY
                | WEARABLE_STATUS
                | DRAFTS
                | FAVORITES
                | TODAY_STATE
                | READING
                | MODEL
                | BUDGET
                | RESERVE
        }
        Query::SnapshotDiff { .. }
        | Query::SnapshotHistory { .. }
        | Query::SnapshotDetail { .. } => SNAPSHOTS,
        Query::ValuationRates { .. } => financial() | PRICES,
        Query::HistoricalRates { .. } => JOURNAL | HOLDINGS | RATES | PRICES | ARCHIVE,
        Query::ValuationSeries { .. } => HOLDINGS | ARCHIVE | PRICES | PRICE_JOBS,
        Query::ValuationCloseVersions { .. } | Query::ValuationChanges { .. } => HOLDINGS | ARCHIVE,
        Query::HoldingDetail { .. } => JOURNAL | HOLDINGS | RATES | PRICES | ARCHIVE,
        Query::AccountDetail { .. } => financial(),
        Query::CashRisk { .. } | Query::CashFlow { .. } => JOURNAL | ACCOUNTS | CASH_PLANS,
        Query::Spending { .. } => JOURNAL,
        // The period summary includes measured values, connection and range
        // coverage, not in-flight progress or the body trend's target.
        Query::ReviewSummary { .. } => {
            WEEK_START
                | financial()
                | BUDGET
                | health_observations()
                | WEARABLE_COVERAGE
                | EVENTS
                | EVENT_KINDS
                | NOTES
        }
        Query::ReviewFinanceDetail { .. } => WEEK_START | financial() | BUDGET,
        Query::ReviewBodyDetail { .. } => WEEK_START | health(),
        Query::ReviewEventDetail { .. } => WEEK_START | EVENTS | EVENT_KINDS | WEARABLE_DATA,
        Query::ReviewReading { .. } => {
            WEEK_START
                | READING
                | MODEL
                | financial()
                | MEALS
                | WEIGHTS
                | wearable()
                | EVENTS
                | EVENT_FACTS
                | NOTES
                | SNAPSHOTS
        }
        Query::Portfolio { .. } | Query::AssetDirectory { .. } => financial() | PRICES | ARCHIVE,
        Query::AssetArchive { .. } => financial(),
        Query::PortfolioHistory { .. } | Query::AssetHistory { .. } => JOURNAL | HOLDINGS | RATES,
        Query::AssetHistoryBreakdown { .. } => JOURNAL | HOLDINGS | RATES | ARCHIVE,
        Query::Health { .. } => health(),
        Query::IntegrationStatus {} => INTEGRATION_STATUS,
        Query::Records { kinds, .. } | Query::RecordDays { kinds, .. } => kinds
            .iter()
            .fold(SourceSet::default(), |set, kind| set | record(*kind)),
        Query::RecordChoices { .. } => JOURNAL,
        Query::Record { record: reference } => match reference.kind {
            RecordType::Garmin => WEARABLE_DATA,
            _ => record(reference.kind),
        },
        Query::PendingDrafts { .. } => DRAFTS | JOURNAL,
        Query::PrivateRows { .. } | Query::ServiceCall { .. } => PRIVATE,
    }
}

fn health_sources(manifest: &Manifest) -> SourceSet {
    manifest
        .inputs
        .health
        .as_ref()
        .map_or(SourceSet::default(), |spec| {
            spec.series.iter().fold(SourceSet::default(), |set, kind| {
                set | match kind {
                    HealthSeriesKind::Nutrition => MEALS,
                    HealthSeriesKind::Weight => WEIGHTS,
                    HealthSeriesKind::Body => WEIGHTS | BODY,
                    HealthSeriesKind::Garmin
                        if wearable::integration_source(manifest).is_some() =>
                    {
                        WEARABLE_OWN_DATA
                    }
                    HealthSeriesKind::Garmin => WEARABLE_DATA,
                }
            })
        })
}

pub(in crate::extension_host) fn sources_for(query: &Query, manifest: &Manifest) -> SourceSet {
    if matches!(query, Query::Health { .. }) {
        health_sources(manifest)
    } else {
        sources(query)
    }
}

/// A package-wide observation is useful for custom compositions that read
/// several independently granted resources. It uses the same source clocks.
pub(in crate::extension_host) fn package_sources(
    owner: &crate::extension_host::Extension,
) -> SourceSet {
    let granted = &owner.granted;
    let can = |permission| granted.contains(&permission);
    let mut set = SourceSet::default();
    if can(Permission::ReadFinance) {
        set |= JOURNAL;
    }
    if can(Permission::ReadPortfolio)
        || can(Permission::ReadAccountDetails)
        || can(Permission::ReadHoldingDetails)
        || can(Permission::ReadPortfolioHistory)
        || can(Permission::ReadAssetHistory)
        || can(Permission::ReadValuationRecords)
    {
        set |= financial() | PRICES | ARCHIVE;
    }
    if can(Permission::ReadCashFlow) {
        set |= CASH_PLANS;
    }
    if can(Permission::ReadValuationSnapshots) {
        set |= SNAPSHOTS;
    }
    if can(Permission::ReadToday) {
        set |= sources(&Query::TodaySummary {});
    }
    if can(Permission::ReadRecords) {
        set |= JOURNAL | HOLDINGS | MEALS | WEIGHTS | wearable() | EVENTS | DRAFTS;
    }
    if can(Permission::ReadReview) {
        set |= WEEK_START
            | financial()
            | health()
            | BUDGET
            | EVENTS
            | EVENT_KINDS
            | EVENT_FACTS
            | NOTES
            | READING
            | MODEL;
    }
    if can(Permission::ReadHealthSeries) {
        set |= health_sources(owner.manifest());
        if set.contains(WEARABLE_DATA) {
            set |= WEARABLE_STATUS | WEARABLE_COVERAGE;
        }
    }
    if can(Permission::RunIntegration) {
        set |= INTEGRATION_STATUS;
    }
    if can(Permission::ReadHealth) {
        set |= WEARABLE_DATA;
    }
    if owner.manifest().private_data.is_some() || !owner.manifest().dependencies.is_empty() {
        set |= PRIVATE;
    }
    set
}

thread_local! {
    static GENERATION: Cell<u64> = const { Cell::new(0) };
}

fn tick() -> u64 {
    GENERATION.with(|generation| {
        let next = generation.get() + 1;
        generation.set(next);
        next
    })
}

// Domain and namespace changes share a clock. A private write changes the
// owner's data, but changes the authority field only for downstream readers.
#[derive(Clone, Default, PartialEq)]
struct Namespaces(HashMap<String, (u64, u64)>);

pub(in crate::extension_host) fn changed(id: &str) {
    let now = tick();
    crate::extension_host::registry().with_untracked(|registry| {
        global::<Namespaces>().update(|versions| {
            versions.0.entry(id.to_owned()).or_default().0 = now;
            let mut pending = vec![id];
            while let Some(provider) = pending.pop() {
                for owner in &registry.0 {
                    let manifest = owner.manifest();
                    if manifest
                        .dependencies
                        .iter()
                        .any(|dep| dep.provider == provider)
                    {
                        let version = versions.0.entry(manifest.id.clone()).or_default();
                        if version.1 != now {
                            version.1 = now;
                            pending.push(&manifest.id);
                        }
                    }
                }
            }
        });
    });
}

pub(in crate::extension_host) fn stamp(
    manifest: &Manifest,
    sources: SourceSet,
    domain: Memo<u64>,
) -> (u64, u64) {
    let data = domain.get();
    let private = sources.contains(PRIVATE);
    if !private && manifest.dependencies.is_empty() {
        return (data, 0);
    }
    let (own, dependency) = global::<Namespaces>()
        .with(|versions| versions.0.get(&manifest.id).copied().unwrap_or_default());
    (if private { data.max(own) } else { data }, dependency)
}

#[derive(Clone, Default)]
struct Revisions(HashMap<SourceSet, Memo<u64>>);

pub(in crate::extension_host) fn revision(set: SourceSet) -> Memo<u64> {
    let revisions = global::<Revisions>();
    if let Some(revision) = revisions.with_untracked(|cache| cache.0.get(&set).copied()) {
        return revision;
    }
    let revision = Owner::detached().run(|| {
        let day = computed(clock::today);
        let lang = computed(|| crate::i18n::s().lang);
        let subscriptions = observers(set);
        computed(move || {
            day.get();
            lang.get();
            for observe in &subscriptions {
                observe();
            }
            tick()
        })
    });
    revisions.update(|cache| {
        cache.0.insert(set, revision);
    });
    revision
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension_host::{self as host, Extension, Registry};
    use navi_extensions::{
        EventValue, Package, PageRequest, ReviewCurrency, ReviewEventQuery, ReviewPeriod,
        ReviewSelection, examples,
    };
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        host::registry().set(Registry(vec![Extension {
            package: Package::parse(examples::GENERAL_EVENTS).unwrap().into(),
            granted: vec![Permission::WriteEvents, Permission::PublishFacts],
            enabled: true,
        }]));
        let selection = ReviewSelection {
            period: ReviewPeriod::Week,
            back: 0,
            currency: ReviewCurrency::Cny,
        };
        let page = PageRequest {
            offset: 0,
            limit: 3,
        };
        let today = revision(sources(&Query::TodaySummary {}));
        let records = revision(record(RecordType::Event));
        let review = revision(sources(&Query::ReviewSummary { selection }));
        let details = revision(sources(&Query::ReviewEventDetail {
            selection,
            detail: ReviewEventQuery::Kinds { page },
        }));
        let reading = revision(sources(&Query::ReviewReading { selection, page }));
        let unrelated = || {
            [
                today.get(),
                records.get(),
                reading.get(),
                revision(PRIVATE).get(),
            ]
        };
        let before = unrelated();
        let period = review.get();
        settings::edit(|s| s.height_cm = Some(180)).unwrap();
        let after = unrelated();
        assert_ne!(before[0], after[0], "manual BMI depends on height");
        assert_eq!(&before[1..], &after[1..]);
        assert_eq!(period, review.get());
        let before = after;
        let coffee = || host::writable_kind("events", "coffee").unwrap();
        for pinned in [false, true] {
            let previous = [review.get(), details.get()];
            let kind = coffee();
            host::update_owner_kind(&kind, kind.kind.name.clone(), pinned, false).unwrap();
            assert_eq!(coffee().kind.pinned, pinned);
            assert_eq!(unrelated(), before);
            assert_ne!(review.get(), previous[0]);
            assert_ne!(details.get(), previous[1]);
        }
        host::save_event(&coffee(), EventValue::Quantity(1), clock::now_ms(), None).unwrap();
        assert_ne!(records.get(), before[1]);
        assert_ne!(today.get(), before[0], "first event ends the empty state");
        let populated = today.get();
        let logged = records.get();
        host::save_event(&coffee(), EventValue::Quantity(1), clock::now_ms(), None).unwrap();
        assert_ne!(records.get(), logged);
        assert_eq!(today.get(), populated);
        text("Event subscriptions checked")
    }

    #[test]
    fn only_bookmark_consumers_refresh_on_pin() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Event subscriptions checked").unwrap();
    }
}
