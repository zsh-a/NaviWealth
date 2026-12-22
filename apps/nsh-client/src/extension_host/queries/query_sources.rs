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
        review::{notes, review_reading},
        settings::preferences as settings,
    },
    infrastructure::clock,
};

const JOURNAL: u32 = 1 << 0;
const ACCOUNTS: u32 = 1 << 1;
const HOLDINGS: u32 = 1 << 2;
const RATES: u32 = 1 << 3;
const PRICES: u32 = 1 << 4;
const ARCHIVE: u32 = 1 << 5;
const SNAPSHOTS: u32 = 1 << 6;
const MEALS: u32 = 1 << 7;
const WEIGHTS: u32 = 1 << 8;
const WEARABLE_DATA: u32 = 1 << 9;
const BODY: u32 = 1 << 10;
const GOAL: u32 = 1 << 11;
const BUDGET: u32 = 1 << 12;
const DRAFTS: u32 = 1 << 13;
const EVENTS: u32 = 1 << 14;
const NOTES: u32 = 1 << 15;
const READING: u32 = 1 << 16;
const MODEL: u32 = 1 << 17;
const PRICE_JOBS: u32 = 1 << 18;
const PRIVATE: u32 = 1 << 19;
const WEARABLE_STATUS: u32 = 1 << 20;
const INTEGRATION_STATUS: u32 = 1 << 21;
const WEARABLE_OWN_DATA: u32 = 1 << 22;
const WEARABLE_COVERAGE: u32 = 1 << 23;
const WEIGHT_GOAL: u32 = 1 << 24;
const FAVORITES: u32 = 1 << 25;
const TODAY_STATE: u32 = 1 << 26;
const EVENT_KINDS: u32 = 1 << 27;
const EVENT_FACTS: u32 = 1 << 28;
const HEIGHT: u32 = 1 << 29;
const WEEK_START: u32 = 1 << 30;
const RESERVE: u32 = 1 << 31;
const WEARABLE: u32 = WEARABLE_DATA | WEARABLE_STATUS | WEARABLE_COVERAGE;

const FINANCIAL: u32 = JOURNAL | ACCOUNTS | HOLDINGS | RATES;
const HEALTH_OBSERVATIONS: u32 = MEALS | WEIGHTS | WEARABLE_DATA | GOAL;
const HEALTH: u32 = HEALTH_OBSERVATIONS | WEARABLE_STATUS | WEARABLE_COVERAGE | BODY | WEIGHT_GOAL;

fn record(kind: RecordType) -> u32 {
    match kind {
        RecordType::Transaction => JOURNAL | HOLDINGS,
        RecordType::Meal => MEALS,
        RecordType::Weight => WEIGHTS,
        RecordType::Garmin => WEARABLE,
        RecordType::Event => EVENTS,
        RecordType::Draft => DRAFTS,
    }
}

pub(in crate::extension_host) fn sources(query: &Query) -> u32 {
    match query {
        Query::TodaySummary {} => {
            JOURNAL
                | HEIGHT
                | WEEK_START
                | HEALTH_OBSERVATIONS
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
        Query::SnapshotHistory { .. } | Query::SnapshotDetail { .. } => SNAPSHOTS,
        Query::ValuationRates { .. } => FINANCIAL | PRICES,
        Query::HistoricalRates { .. } => JOURNAL | HOLDINGS | RATES | PRICES | ARCHIVE,
        Query::ValuationSecurities { .. } => HOLDINGS | ARCHIVE | PRICES,
        Query::ValuationSeries { .. } => HOLDINGS | ARCHIVE | PRICES | PRICE_JOBS,
        Query::ValuationCloses { .. }
        | Query::ValuationCloseVersions { .. }
        | Query::ValuationChanges { .. } => HOLDINGS | ARCHIVE,
        Query::HoldingDetail { .. } => JOURNAL | HOLDINGS | RATES | PRICES | ARCHIVE,
        Query::AccountDetail { .. } => FINANCIAL,
        Query::Spending { .. } => JOURNAL,
        // The period summary includes measured values, connection and range
        // coverage, not in-flight progress or the body trend's target.
        Query::ReviewSummary { .. } => {
            WEEK_START
                | FINANCIAL
                | BUDGET
                | HEALTH_OBSERVATIONS
                | WEARABLE_COVERAGE
                | EVENTS
                | EVENT_KINDS
                | NOTES
        }
        Query::ReviewFinanceDetail { .. } => WEEK_START | FINANCIAL | BUDGET,
        Query::ReviewBodyDetail { .. } => WEEK_START | HEALTH,
        Query::ReviewEventDetail { .. } => WEEK_START | EVENTS | EVENT_KINDS | WEARABLE_DATA,
        Query::ReviewReading { .. } => {
            WEEK_START
                | READING
                | MODEL
                | FINANCIAL
                | MEALS
                | WEIGHTS
                | WEARABLE
                | EVENTS
                | EVENT_FACTS
                | NOTES
                | SNAPSHOTS
        }
        Query::Portfolio { .. } => FINANCIAL | PRICES | ARCHIVE,
        Query::PortfolioAllocation { .. } | Query::AssetArchive { .. } => FINANCIAL,
        Query::PortfolioHistory { .. }
        | Query::AssetHistory { .. }
        | Query::AssetHistoryBreakdown { .. } => JOURNAL | HOLDINGS | RATES,
        Query::Health { .. } => HEALTH,
        Query::IntegrationStatus {} => INTEGRATION_STATUS,
        Query::Records { kinds, .. } | Query::RecordDays { kinds, .. } => {
            kinds.iter().fold(0, |set, kind| set | record(*kind))
        }
        Query::Record { record: reference } => match reference.kind {
            RecordType::Garmin => WEARABLE_DATA,
            _ => record(reference.kind),
        },
        Query::PendingDrafts { .. } => DRAFTS | JOURNAL,
        Query::PrivateRows { .. } | Query::ServiceCall { .. } => PRIVATE,
    }
}

fn health_sources(manifest: &Manifest) -> u32 {
    manifest.inputs.health.as_ref().map_or(0, |spec| {
        spec.series.iter().fold(0, |set, kind| {
            set | match kind {
                HealthSeriesKind::Nutrition => MEALS,
                HealthSeriesKind::Weight => WEIGHTS,
                HealthSeriesKind::Body => WEIGHTS | BODY,
                HealthSeriesKind::Garmin if wearable::integration_source(manifest).is_some() => {
                    WEARABLE_OWN_DATA
                }
                HealthSeriesKind::Garmin => WEARABLE_DATA,
            }
        })
    })
}

pub(in crate::extension_host) fn sources_for(query: &Query, manifest: &Manifest) -> u32 {
    if matches!(query, Query::Health { .. }) {
        health_sources(manifest)
    } else {
        sources(query)
    }
}

/// A package-wide observation is useful for custom compositions that read
/// several independently granted resources. It uses the same source clocks.
pub(in crate::extension_host) fn package_sources(owner: &crate::extension_host::Extension) -> u32 {
    let granted = &owner.granted;
    let can = |permission| granted.contains(&permission);
    let mut set = 0;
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
        set |= FINANCIAL | PRICES | ARCHIVE;
    }
    if can(Permission::ReadValuationSnapshots) {
        set |= SNAPSHOTS;
    }
    if can(Permission::ReadToday) {
        set |= sources(&Query::TodaySummary {});
    }
    if can(Permission::ReadRecords) {
        set |= JOURNAL | HOLDINGS | MEALS | WEIGHTS | WEARABLE | EVENTS | DRAFTS;
    }
    if can(Permission::ReadReview) {
        set |= WEEK_START
            | FINANCIAL
            | HEALTH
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
        if set & WEARABLE_DATA != 0 {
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
    sources: u32,
    domain: Memo<u64>,
) -> (u64, u64) {
    let data = domain.get();
    let private = sources & PRIVATE != 0;
    if !private && manifest.dependencies.is_empty() {
        return (data, 0);
    }
    let (own, dependency) = global::<Namespaces>()
        .with(|versions| versions.0.get(&manifest.id).copied().unwrap_or_default());
    (if private { data.max(own) } else { data }, dependency)
}

#[derive(Clone, Default)]
struct Revisions(HashMap<u32, Memo<u64>>);

pub(in crate::extension_host) fn revision(set: u32) -> Memo<u64> {
    let revisions = global::<Revisions>();
    if let Some(revision) = revisions.with_untracked(|cache| cache.0.get(&set).copied()) {
        return revision;
    }
    let revision = Owner::detached().run(|| {
        let day = computed(clock::today);
        let lang = computed(|| crate::i18n::s().lang);
        let height = (set & HEIGHT != 0).then(|| computed(settings::height_cm));
        let week_start =
            (set & WEEK_START != 0).then(|| computed(|| crate::i18n::s().week_start()));
        let goal = (set & GOAL != 0).then(|| computed(settings::goal));
        let weight_goal = (set & WEIGHT_GOAL != 0).then(|| computed(settings::goal_kg));
        let reserve = (set & RESERVE != 0)
            .then(|| computed(crate::extension_host::storage::publications::budget_reserve));
        let budget = (set & BUDGET != 0).then(|| computed(finance::monthly_budget));
        let favorites =
            (set & FAVORITES != 0).then(|| computed(crate::features::health::favorites::any));
        let model = (set & MODEL != 0).then(|| computed(|| settings::ready_account().is_some()));
        let facts =
            (set & EVENT_FACTS != 0).then(|| computed(crate::extension_host::reading_fact_state));
        let garmin_data = (set & WEARABLE_DATA != 0).then(|| computed(wearable::snapshot));
        let garmin_status = (set & WEARABLE_STATUS != 0).then(|| {
            computed(|| {
                (
                    wearable::sync_state(),
                    wearable::connected(),
                    wearable::last_sync_ms(),
                    wearable::progress(),
                )
            })
        });
        let wearable_coverage = (set & WEARABLE_COVERAGE != 0)
            .then(|| computed(|| (wearable::connected(), wearable::review_coverage())));
        let watched = (set & PRICES != 0).then(|| computed(catalog::watched));
        let first_use = (set & TODAY_STATE != 0).then(|| {
            computed(|| {
                (
                    crate::features::review::today_projection::first_use(),
                    crate::features::reminders::fired_today(),
                )
            })
        });
        computed(move || {
            day.get();
            lang.get();
            let has = |source| set & source != 0;
            if has(JOURNAL) {
                finance::transactions_snapshot();
            }
            if has(ACCOUNTS) {
                finance::accounts_snapshot();
                finance::archived_accounts();
                finance::checks_snapshot();
                finance::purposes_snapshot();
            }
            if has(HOLDINGS) {
                finance::holdings_snapshot();
            }
            if has(RATES) {
                finance::rates_snapshot();
            }
            if let Some(watched) = watched {
                watched.get();
            }
            if has(PRICES) {
                clock::market_days();
                market::price_provenance_revision();
                market::rate_requests_snapshot();
                crate::extension_host::effects::portfolio_quote_refresh();
            }
            if has(PRICE_JOBS) {
                history::observe_price_jobs();
            }
            if has(ARCHIVE) {
                history::revision();
            }
            if has(SNAPSHOTS) {
                valuation::revision();
            }
            if has(MEALS) {
                meals::observe_changes();
                crate::features::dining::observe_changes();
            }
            if has(WEIGHTS) {
                weights::observe_changes();
            }
            if let Some(source) = garmin_data {
                source.get();
            }
            if let Some(source) = garmin_status {
                source.get();
            }
            if let Some(source) = wearable_coverage {
                source.get();
            }
            if has(WEARABLE_OWN_DATA) {
                wearable::observe_sources();
            }
            if has(INTEGRATION_STATUS) {
                crate::extension_host::capabilities::integrations::observe_status();
            }
            if has(BODY) {
                body_metrics::observe_changes();
            }
            if let Some(height) = height {
                height.get();
            }
            if let Some(week_start) = week_start {
                week_start.get();
            }
            if let Some(goal) = goal {
                goal.get();
            }
            if let Some(goal) = weight_goal {
                goal.get();
            }
            if let Some(reserve) = reserve {
                reserve.get();
            }
            if let Some(budget) = budget {
                budget.get();
            }
            if let Some(model) = model {
                model.get();
            }
            if let Some(favorites) = favorites {
                favorites.get();
            }
            if has(DRAFTS) {
                capture::observe_changes();
                statement_import::generation();
            }
            if let Some(first_use) = first_use {
                first_use.get();
            }
            if has(EVENTS) {
                events::observe_records();
            }
            if has(EVENT_KINDS) {
                events::enabled_kinds().with(|_| ());
            }
            if has(EVENT_FACTS) {
                events::fact_kinds().with(|_| ());
            }
            if has(NOTES) {
                notes::observe_changes();
            }
            if has(READING) {
                review_reading::observe_changes();
            }
            if let Some(facts) = facts {
                facts.get();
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
