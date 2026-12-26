//! Typed queries, results and owner commands at the native page boundary.

mod command;
mod query;
use std::collections::BTreeMap;

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    AccountAction, AssetArchiveKind, AssetHistoryAction, AssetHistoryPeriod, DraftKind,
    HoldingAction, HoldingPeriod, Inputs, Manifest, PageRequest, Permission, PrivateOperation,
    RecordAction, RecordRef, RecordType, RecordUtility, ReviewBodyTarget, ReviewEventQuery,
    ReviewEventRef, ReviewFinanceDetailKind, ReviewFinanceTarget, ReviewReadingTarget,
    ReviewSection, ReviewSelection, Scope, ServiceCall, TodayAction, ValuationAction,
    ValuationCloseKey,
    asset_history::asset_history_scope,
    io::civil,
    portfolio::valid_portfolio_id,
    record_query::{checked_day_interval, checked_interval, valid_kinds},
    review::review_scope,
    snapshot::{check_snapshot_id, snapshot_detail_id, snapshot_scope},
    today::today_scope,
    valuation::{
        check_security, historical_rate_scope, price_scope, valid_rate_currency,
        valuation_feature_scope,
    },
};

/// CNY spending after refunds. The total and count include categories
/// beyond the 64 largest rows supplied for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpendingResult {
    pub currency: String,
    pub from: String,
    pub to: String,
    pub total_minor: String,
    pub category_count: usize,
    pub categories: Vec<SpendingCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpendingCategory {
    pub name: String,
    pub minor: String,
}

/// Observations bounded by the requested interval and granted series.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthResult {
    pub from: String,
    pub to: String,
    pub series: crate::HealthInput,
}

/// Read-only host computations. The data returned is typed by query kind,
/// and never a general-purpose database or reflection handle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Query {
    TodaySummary {},
    SnapshotDiff {
        before: String,
        after: String,
        page: PageRequest,
    },
    SnapshotHistory {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<crate::AssetRange>,
        period: HoldingPeriod,
        page: PageRequest,
        gaps: PageRequest,
    },
    SnapshotDetail {
        id: String,
        balances: PageRequest,
        holdings: PageRequest,
    },
    ValuationRates {
        currency: String,
        period: HoldingPeriod,
        rates: PageRequest,
        affected: PageRequest,
    },
    HistoricalRates {
        page: PageRequest,
    },
    ValuationSeries {
        security: String,
        period: HoldingPeriod,
        #[serde(deserialize_with = "crate::io::required_nullable")]
        cursor: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<crate::PriceMode>,
    },
    ValuationCloseVersions {
        security: String,
        group: ValuationCloseKey,
        page: PageRequest,
    },
    ValuationChanges {
        #[serde(deserialize_with = "crate::io::required_nullable")]
        security: Option<String>,
        page: PageRequest,
    },
    HoldingDetail {
        #[serde(default)]
        currency: crate::ReviewCurrency,
        id: String,
        period: HoldingPeriod,
        trades: PageRequest,
        prices: PageRequest,
    },
    AccountDetail {
        id: String,
        period: HoldingPeriod,
        transactions: PageRequest,
        checks: PageRequest,
    },
    Spending {
        from: String,
        to: String,
    },
    ReviewSummary {
        selection: ReviewSelection,
    },
    ReviewReading {
        selection: ReviewSelection,
        page: PageRequest,
    },
    ReviewEventDetail {
        selection: ReviewSelection,
        detail: ReviewEventQuery,
    },
    ReviewBodyDetail {
        selection: ReviewSelection,
        days: u8,
    },
    ReviewFinanceDetail {
        selection: ReviewSelection,
        kind: ReviewFinanceDetailKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        category: Option<String>,
        page: PageRequest,
    },
    /// Today's portfolio, not the balance at a historical Review date.
    Portfolio {
        #[serde(default)]
        currency: crate::ReviewCurrency,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<HoldingOrder>,
        accounts: PageRequest,
        holdings: PageRequest,
        debts: PageRequest,
    },
    AssetHistory {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<crate::AssetRange>,
        #[serde(default)]
        currency: crate::ReviewCurrency,
        period: AssetHistoryPeriod,
        page: PageRequest,
        gaps: PageRequest,
    },
    AssetHistoryBreakdown {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<crate::AssetRange>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<crate::HistorySource>,
        #[serde(default)]
        currency: crate::ReviewCurrency,
        period: AssetHistoryPeriod,
        end: String,
        page: PageRequest,
    },
    CashRisk {
        days: u8,
    },
    CashFlow {
        id: String,
        days: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        event_day: Option<String>,
        accounts: PageRequest,
        events: PageRequest,
        unassigned: PageRequest,
    },
    AssetDirectory {
        currency: crate::ReviewCurrency,
        filter: crate::AssetFilter,
        page: PageRequest,
    },
    AssetArchive {
        kind: AssetArchiveKind,
        page: PageRequest,
    },
    PortfolioHistory {
        #[serde(default)]
        currency: crate::ReviewCurrency,
        from: String,
        to: String,
    },
    Health {
        from: String,
        to: String,
    },
    IntegrationStatus {},
    Records {
        from: String,
        to: String,
        kinds: Vec<RecordType>,
        search: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        weights_only: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        money: Option<Box<crate::RecordMoneyFilter>>,
        page: PageRequest,
    },
    RecordChoices {
        from: String,
        to: String,
        field: crate::RecordChoiceField,
        search: Option<String>,
        page: PageRequest,
    },
    RecordDays {
        from: String,
        to: String,
        kinds: Vec<RecordType>,
        search: Option<String>,
        weights_only: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        money: Option<Box<crate::RecordMoneyFilter>>,
    },
    PendingDrafts {
        page: PageRequest,
    },
    Record {
        record: RecordRef,
    },
    PrivateRows {
        table: String,
        index: Option<String>,
        equals: Map<String, Value>,
        page: PageRequest,
        descending: bool,
    },
    ServiceCall {
        provider: String,
        service: String,
        version: String,
        input: Map<String, Value>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryKind {
    TodaySummary,
    SnapshotHistory,
    SnapshotDiff,
    SnapshotDetail,
    ValuationRates,
    HistoricalRates,
    ValuationSeries,
    ValuationCloseVersions,
    ValuationChanges,
    AccountDetail,
    HoldingDetail,
    Spending,
    ReviewSummary,
    ReviewFinanceDetail,
    ReviewBodyDetail,
    ReviewEventDetail,
    ReviewReading,
    Portfolio,
    PortfolioHistory,
    AssetHistory,
    AssetHistoryBreakdown,
    AssetArchive,
    AssetDirectory,
    CashRisk,
    CashFlow,
    Health,
    IntegrationStatus,
    Records,
    RecordChoices,
    RecordDays,
    PendingDrafts,
    Record,
    PrivateRows,
    ServiceCall,
}

/// Only identifiers and display choices cross the UI boundary. The host
/// composes the question; a read tool later calculates any requested figures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AssetQuestion {
    Change {},
    Holding {
        id: String,
    },
    Reconcile {
        id: String,
    },
    Repayment {
        id: String,
    },
    Liquidity {},
    Forecast {
        id: String,
        day: String,
        days: u8,
    },
    Allocation {
        dimension: crate::PortfolioDimension,
    },
}

/// Owner-initiated operations. Budget changes still require native review;
/// navigation requests target a currently existing native object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Command {
    AssetHistoryAction {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<crate::AssetRange>,
        #[serde(default)]
        currency: crate::ReviewCurrency,
        target: AssetHistoryAction,
    },
    ValuationAction {
        target: ValuationAction,
    },
    HoldingAction {
        id: String,
        target: HoldingAction,
    },
    AccountAction {
        id: String,
        target: AccountAction,
    },
    TodayAction {
        target: TodayAction,
    },
    /// The shell's Settings page, from a tab provider's corner action.
    OpenSettings {},
    OpenIntegrationCredentials {},
    RunIntegration {
        task: String,
        input: Value,
    },
    StopIntegration {},
    ProposeRecords {
        records: Vec<Value>,
    },
    OpenAccount {
        id: String,
    },
    OpenHolding {
        id: String,
    },
    /// Order or drop a followed listing. Its prices and notes stay.
    WatchAction {
        id: String,
        target: WatchTarget,
    },
    AskAsset {
        question: AssetQuestion,
        currency: crate::ReviewCurrency,
        from: String,
        to: String,
    },
    OpenCashPlan {
        key: String,
    },
    FundAccount {
        id: String,
        days: u8,
    },
    OpenAssetTool {
        tool: AssetTool,
    },
    RetryPortfolioQuotes {},
    OpenMissingPortfolioRate {
        currency: String,
    },
    OpenPage {
        route: String,
        params: BTreeMap<String, crate::RouteParam>,
    },
    RecordUtility {
        target: RecordUtility,
    },
    RecordAction {
        record: RecordRef,
        action: RecordAction,
    },
    PrivateTransaction {
        operations: Vec<PrivateOperation>,
    },
    OpenReviewDining {
        selection: ReviewSelection,
    },
    OpenReviewDay {
        selection: ReviewSelection,
        day: String,
    },
    OpenReviewNote {
        selection: ReviewSelection,
        day: String,
    },
    ReviewReading {
        selection: ReviewSelection,
        target: ReviewReadingTarget,
    },
    OpenReviewEvent {
        selection: ReviewSelection,
        event: ReviewEventRef,
        id: String,
        day: String,
    },
    OpenReviewBody {
        selection: ReviewSelection,
        target: ReviewBodyTarget,
    },
    OpenReviewFinance {
        selection: ReviewSelection,
        target: ReviewFinanceTarget,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WatchTarget {
    Top,
    Remove,
}

/// Fixed native asset utilities, never a raw route or arbitrary command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetTool {
    BuySecurity,
    CreateDebt,
    RefreshQuotes,
    NewEntry,
    Transfer,
    CreateAccount,
    StatementImport,
    /// Offline listing search with a star on every result.
    Watchlist,
    ExchangeRates,
    AssetHistory,
    AssetHistoryAll,
    CashFlow,
    FixedPlans,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingOrder {
    pub field: HoldingMetric,
    pub ascending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HoldingMetric {
    Value,
    Gain,
    Return,
    Daily,
    Price,
    Quantity,
    UnitCost,
    Cost,
    Weight,
    Dividends,
    Lifetime,
}

fn has(manifest: &Manifest, granted: &[Permission], permission: Permission) -> bool {
    manifest.permissions.contains(&permission) && granted.contains(&permission)
}

/// Snapshot readers and imperative queries share the same grant window.
fn query_range(inputs: &Inputs, days: Option<u16>, name: &str) -> Result<(Date, Date), String> {
    if !inputs.scope.is_general() {
        return Err(format!("{name} query needs a general scope"));
    }
    let days = days.ok_or_else(|| format!("{name} query needs a declared window"))?;
    civil(&inputs.today)
        .and_then(|today| inputs.scope.read_window(today, days))
        .map(|range| range.into_inner())
        .ok_or_else(|| format!("empty or invalid {name} query window"))
}

fn spending_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    query_range(inputs, manifest.inputs.transactions_days, "spending")
}

fn health_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    query_range(
        inputs,
        manifest.inputs.health.as_ref().map(|spec| spec.days),
        "health",
    )
}

fn check_health_interval(
    manifest: &Manifest,
    inputs: &Inputs,
    from: &str,
    to: &str,
) -> Result<(), String> {
    let (first, last) = health_range(manifest, inputs)?;
    let (from, to) = checked_day_interval(from, to, 31)
        .ok_or("health query requires at most 31 inclusive days")?;
    if from < first || to > last {
        return Err("health query exceeds authorized dates".into());
    }
    Ok(())
}

fn portfolio_history_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    query_range(
        inputs,
        manifest.inputs.portfolio_history_days,
        "portfolio history",
    )
}

fn record_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    query_range(
        inputs,
        manifest.inputs.records.as_ref().map(|spec| spec.days),
        "record",
    )
}

fn declared_record_kinds(manifest: &Manifest, kinds: &[RecordType]) -> bool {
    valid_kinds(kinds)
        && manifest
            .inputs
            .records
            .as_ref()
            .is_some_and(|spec| kinds.iter().all(|kind| spec.kinds.contains(kind)))
}

fn check_record_filter(
    manifest: &Manifest,
    kinds: &[RecordType],
    search: Option<&str>,
    weights_only: bool,
) -> Result<(), String> {
    if !declared_record_kinds(manifest, kinds)
        || search.is_some_and(|search| {
            search.chars().count() > 120 || search.chars().any(char::is_control)
        })
    {
        return Err("invalid record query kinds or search".into());
    }
    if weights_only {
        let spec = manifest
            .inputs
            .records
            .as_ref()
            .ok_or("missing record read spec")?;
        spec.check_day_index()?;
        if kinds.len() != 2
            || !kinds.contains(&RecordType::Weight)
            || !kinds.contains(&RecordType::Garmin)
        {
            return Err("weights-only filter requires Weight and Garmin kinds exactly".into());
        }
    }
    Ok(())
}

fn check_record_ref(
    manifest: &Manifest,
    inputs: &Inputs,
    record: &RecordRef,
) -> Result<(), String> {
    record.check()?;
    if !declared_record_kinds(manifest, &[record.kind]) {
        return Err("record kind was not declared by this extension".into());
    }
    let (first, last) = record_range(manifest, inputs)?;
    let day = civil(&record.day).ok_or("invalid record day")?;
    if !(first..=last).contains(&day) {
        return Err("record exceeds authorized dates or Review scope".into());
    }
    Ok(())
}

fn check_price_scope(
    manifest: &Manifest,
    inputs: &Inputs,
    security: Option<&str>,
) -> Result<(), String> {
    if price_scope(manifest, &inputs.scope, security) {
        Ok(())
    } else {
        Err("price query outside its exact page scope".into())
    }
}

#[cfg(test)]
mod tests;
