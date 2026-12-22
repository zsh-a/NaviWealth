//! Interactive extensions still communicate only through typed data.
//! Effects ask the host for a capability; no JavaScript host handle exists.

mod command;
mod query;
use std::collections::BTreeMap;

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    AccountAction, AssetArchiveKind, AssetHistoryAction, AssetHistoryPeriod, DraftKind,
    HoldingAction, HoldingPeriod, Inputs, Manifest, PageRequest, Permission, PortfolioDimension,
    PrivateOperation, RecordAction, RecordRef, RecordType, RecordUtility, ReviewBodyTarget,
    ReviewEventQuery, ReviewEventRef, ReviewFinanceDetailKind, ReviewFinanceTarget,
    ReviewReadingTarget, ReviewSection, ReviewSelection, Scope, ServiceCall, TodayAction,
    ValuationAction, ValuationCloseKey,
    asset_history::{asset_history_scope, changes_scope},
    io::{civil, recent_range},
    portfolio::valid_portfolio_id,
    record_query::{checked_day_interval, checked_interval, valid_kinds},
    review::review_scope,
    snapshot::{check_snapshot_id, snapshot_detail_id, snapshot_scope},
    today::today_scope,
    valuation::{
        check_security, historical_rate_scope, valid_rate_currency, valuation_feature_scope,
        valuation_security_scope,
    },
};
#[cfg(test)]
use crate::{
    AccountDetailResult, AssetArchiveResult, AssetHistoryBreakdownResult, AssetHistoryResult,
    HealthInput, HistoricalRatesResult, HoldingDetailResult, PendingDraftsResult,
    PortfolioAllocationResult, PortfolioHistoryResult, PortfolioResult, PrivateRowsResult,
    RecordDaysResult, RecordRow, RecordsResult, ReviewBodyDetail, ReviewEventDetail,
    ReviewFinanceDetail, ReviewReadingDetail, ReviewSummary, ServiceCallResult,
    SnapshotDetailResult, SnapshotHistoryResult, SourceInput, SourceResult, TextFile, TodaySummary,
    ValuationChangesResult, ValuationCloseVersionsResult, ValuationClosesResult,
    ValuationRatesResult, valid_extension_id,
};

/// The host supplies an event only for a current owner action or a response
/// to the extension's own checked query. Render calls have no event.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Interaction {
    Action {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payload: Option<Value>,
    },
    QueryResult {
        id: String,
        query: QueryKind,
        value: Value,
    },
    ModelResult {
        id: String,
        task: String,
        value: Map<String, Value>,
    },
    FileResult {
        id: String,
        task: String,
        file: TextFile,
    },
    SourceResult {
        id: String,
        task: String,
        value: SourceResult,
    },
}

/// A one-shot host interaction cannot combine outputs or trigger follow-up
/// effects. Contract pairing uses the same request and result identity.
#[cfg(test)]
impl Interaction {
    pub(crate) fn check(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
        slot: crate::Slot,
    ) -> Result<(), String> {
        match self {
            Self::Action { id, payload }
                if valid_extension_id(id)
                    && slot.allows_actions()
                    && valid_action_payload(payload.as_ref()) =>
            {
                Ok(())
            }
            Self::SourceResult { id, task, value }
                if valid_extension_id(id)
                    && slot.allows_actions()
                    && general_scope(&inputs.scope)
                    && has(manifest, granted, Permission::SourceTasks) =>
            {
                manifest
                    .source_task(task)
                    .ok_or("undeclared source task")?
                    .check_result(value)
            }
            Self::FileResult { id, task, file }
                if valid_extension_id(id)
                    && slot.allows_actions()
                    && general_scope(&inputs.scope)
                    && has(manifest, granted, Permission::FileTasks) =>
            {
                manifest
                    .file_task(task)
                    .ok_or("undeclared file task")?
                    .check_file(file)
            }
            Self::ModelResult { id, task, value }
                if valid_extension_id(id)
                    && slot.allows_actions()
                    && general_scope(&inputs.scope)
                    && has(manifest, granted, Permission::ModelTasks) =>
            {
                manifest
                    .model_task(task)
                    .ok_or("undeclared model task")?
                    .check_output(value)
            }
            Self::QueryResult { id, query, value }
                if valid_extension_id(id)
                    && serde_json::to_vec(value).is_ok_and(|json| {
                        let limit = match query {
                            QueryKind::ReviewSummary => crate::MAX_REVIEW_RESULT_BYTES,
                            QueryKind::Records => crate::MAX_RECORDS_RESULT_BYTES,
                            QueryKind::Portfolio => crate::MAX_PORTFOLIO_RESULT_BYTES,
                            QueryKind::HoldingDetail => crate::MAX_HOLDING_DETAIL_RESULT_BYTES,
                            QueryKind::ValuationRates => crate::MAX_VALUATION_RATES_RESULT_BYTES,
                            _ => 64 * 1024,
                        };
                        json.len() <= limit
                    }) =>
            {
                // Never feed query data back into JS after either its grant
                // or its invocation scope has ceased to authorize that kind.
                query.check_scope(manifest, granted, inputs)?;
                match query {
                    QueryKind::SnapshotHistory => {
                        let result: SnapshotHistoryResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check(&inputs.today)
                    }
                    QueryKind::SnapshotDetail => {
                        let result: SnapshotDetailResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        if snapshot_detail_id(manifest, &inputs.scope)
                            .is_some_and(|id| id != result.summary.id)
                        {
                            return Err("snapshot differs from selected identity".into());
                        }
                        result.check(&inputs.today)
                    }
                    QueryKind::TodaySummary => {
                        let summary: TodaySummary = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        summary.check(&inputs.today)
                    }
                    QueryKind::ReviewReading => {
                        let reading: ReviewReadingDetail = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        reading.check(manifest, &inputs.today)
                    }
                    QueryKind::ReviewEventDetail => {
                        let detail: ReviewEventDetail = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        detail.check(manifest, &inputs.today)
                    }
                    QueryKind::ReviewBodyDetail => {
                        let detail: ReviewBodyDetail = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        detail.check(manifest, &inputs.today)
                    }
                    QueryKind::ReviewFinanceDetail => {
                        let detail: ReviewFinanceDetail = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        detail.check(manifest, &inputs.today)
                    }
                    QueryKind::ReviewSummary => {
                        let summary: ReviewSummary = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        summary.check(manifest, &inputs.today)
                    }
                    QueryKind::Health => {
                        HealthResult::parse(value)?.check(manifest, granted, inputs)
                    }
                    QueryKind::ValuationRates => {
                        let result: ValuationRatesResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check(&inputs.today)?;
                        if !valuation_security_scope(manifest, &inputs.scope, None) {
                            return Err("rates outside global valuation scope".into());
                        }
                        Ok(())
                    }
                    QueryKind::HistoricalRates => {
                        let result: HistoricalRatesResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check(&inputs.today)?;
                        let today =
                            civil(&inputs.today).ok_or("invalid historical rate host day")?;
                        let (currency, from, to) =
                            historical_rate_scope(manifest, &inputs.scope, today)
                                .ok_or("historical rates require exact semantic scope")?;
                        if result.currency != currency
                            || civil(&result.from) != Some(from)
                            || civil(&result.to) != Some(to)
                        {
                            return Err(
                                "historical rate result outside exact selected interval".into()
                            );
                        }
                        Ok(())
                    }
                    QueryKind::ValuationSecurities => {
                        let result: crate::ValuationSecuritiesResult =
                            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
                        result.check(&inputs.today)?;
                        check_valuation_scope(manifest, inputs, None)
                    }
                    QueryKind::ValuationSeries => {
                        let result: crate::ValuationSeriesResult =
                            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
                        result.check(&inputs.today)?;
                        check_valuation_scope(manifest, inputs, Some(&result.instrument.id))
                    }
                    QueryKind::ValuationCloses => {
                        let result: ValuationClosesResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check()?;
                        check_valuation_scope(manifest, inputs, result.security.as_deref())
                    }
                    QueryKind::ValuationCloseVersions => {
                        let result: ValuationCloseVersionsResult =
                            serde_json::from_value(value.clone())
                                .map_err(|error| error.to_string())?;
                        result.check()?;
                        check_valuation_scope(manifest, inputs, result.security.as_deref())
                    }
                    QueryKind::ValuationChanges => {
                        let result: ValuationChangesResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check()?;
                        check_valuation_scope(manifest, inputs, result.security.as_deref())
                    }
                    QueryKind::HoldingDetail => {
                        let detail: HoldingDetailResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        detail.check(&inputs.today)?;
                        if !crate::holding_detail::holding_read_scope(
                            manifest,
                            &inputs.scope,
                            &detail.holding.id,
                        ) {
                            return Err(
                                "holding detail result outside exact selected holding".into()
                            );
                        }
                        Ok(())
                    }
                    QueryKind::AccountDetail => {
                        let detail: AccountDetailResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        detail.check(&inputs.today)?;
                        if !crate::account_detail::account_read_scope(
                            manifest,
                            &inputs.scope,
                            &detail.account.id,
                        ) {
                            return Err(
                                "account detail result is outside the exact selected account"
                                    .into(),
                            );
                        }
                        Ok(())
                    }
                    QueryKind::PortfolioAllocation => {
                        let result: PortfolioAllocationResult =
                            serde_json::from_value(value.clone())
                                .map_err(|error| error.to_string())?;
                        result.check(&inputs.today)
                    }
                    QueryKind::Portfolio => {
                        let result: PortfolioResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check(&inputs.today)
                    }
                    QueryKind::AssetHistory => {
                        let result: AssetHistoryResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        let today = civil(&inputs.today).ok_or("invalid history day")?;
                        let scope = if matches!(
                            inputs.scope,
                            Scope::Tab {
                                tab: crate::PageTab::Assets
                            }
                        ) {
                            None
                        } else {
                            asset_history_scope(manifest, &inputs.scope, today)
                                .ok_or("asset history needs exact feature scope")?
                        };
                        result.check(&inputs.today, scope)
                    }
                    QueryKind::AssetHistoryBreakdown => {
                        let result: AssetHistoryBreakdownResult =
                            serde_json::from_value(value.clone())
                                .map_err(|error| error.to_string())?;
                        let today = civil(&inputs.today).ok_or("invalid history day")?;
                        if changes_scope(manifest, &inputs.scope, today).is_some_and(
                            |(from, to)| {
                                civil(&result.from) != Some(from) || civil(&result.to) != Some(to)
                            },
                        ) {
                            return Err("breakdown differs from selected interval".into());
                        }
                        result.check(today)
                    }
                    QueryKind::AssetArchive => {
                        let result: AssetArchiveResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        if !result.kind.scope(manifest, &inputs.scope) {
                            return Err("asset archive result outside exact selected kind".into());
                        }
                        result.check(&inputs.today)
                    }
                    QueryKind::PortfolioHistory => {
                        let result: PortfolioHistoryResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check()?;
                        Query::PortfolioHistory {
                            from: result.from,
                            to: result.to,
                        }
                        .check_context(manifest, granted, inputs)
                    }
                    QueryKind::Records => {
                        let result: RecordsResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check()?;
                        let expected = manifest.inputs.records.as_ref().is_some_and(|spec| {
                            spec.day_index && !result.kinds.contains(&RecordType::Draft)
                        });
                        if result.index.is_some() != expected {
                            return Err("record response index must match declared day-index grant and confirmed kinds".into());
                        }
                        if let Some(index) = &result.index {
                            let (first, last) = record_range(manifest, inputs)?;
                            index.check_range(first, last)?;
                        }
                        Query::Records {
                            from: result.from,
                            to: result.to,
                            kinds: result.kinds,
                            search: None,
                            weights_only: false,
                            page: result.page.request(),
                        }
                        .check_context(manifest, granted, inputs)
                    }
                    QueryKind::RecordDays => {
                        let result: RecordDaysResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check()?;
                        let (first, last) = record_range(manifest, inputs)?;
                        result.index.check_range(first, last)?;
                        Query::RecordDays {
                            from: result.from,
                            to: result.to,
                            kinds: result.kinds,
                            search: None,
                            weights_only: false,
                        }
                        .check_context(manifest, granted, inputs)
                    }
                    QueryKind::PendingDrafts => {
                        let result: PendingDraftsResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check()?;
                        if (result.receipt_count > 0 || result.statement_pending)
                            && !manifest.inputs.records.as_ref().is_some_and(|spec| {
                                spec.kinds.contains(&crate::RecordType::Transaction)
                            })
                        {
                            return Err(
                                "pending payment status requires transaction records".into()
                            );
                        }
                        for row in &result.page.items {
                            check_record_ref(manifest, inputs, &row.record)?;
                        }
                        Ok(())
                    }
                    QueryKind::Record => {
                        let row: RecordRow = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        row.check()?;
                        Query::Record { record: row.record }
                            .check_context(manifest, granted, inputs)
                    }
                    QueryKind::PrivateRows => {
                        let result: PrivateRowsResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check(
                            manifest
                                .private_data
                                .as_ref()
                                .ok_or("private data not declared")?,
                        )
                    }
                    QueryKind::ServiceCall => {
                        let result: ServiceCallResult = serde_json::from_value(value.clone())
                            .map_err(|error| error.to_string())?;
                        result.check(manifest, &inputs.scope)
                    }
                    QueryKind::IntegrationStatus => {
                        let status: crate::IntegrationStatus =
                            serde_json::from_value(value.clone())
                                .map_err(|error| error.to_string())?;
                        status.check()
                    }
                    QueryKind::Spending => Ok(()),
                }
            }
            _ => Err("invalid or oversized interaction".into()),
        }
    }
}

/// At most one effect is returned per invocation. The client binds effects
/// to a current invocation and checks its grants again before execution.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Effect {
    Query {
        id: String,
        query: Query,
    },
    Command {
        command: Command,
    },
    Model {
        id: String,
        task: String,
        input: Map<String, Value>,
    },
    File {
        id: String,
        task: String,
    },
    Source {
        id: String,
        task: String,
        input: SourceInput,
    },
}

/// Read-only host computations. The data returned is typed by query kind,
/// and never a general-purpose database or reflection handle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Query {
    TodaySummary {},
    SnapshotHistory {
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
    ValuationSecurities {
        page: PageRequest,
    },
    ValuationSeries {
        security: String,
        period: crate::PricePeriod,
        #[serde(deserialize_with = "crate::io::required_nullable")]
        cursor: Option<String>,
        span: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<crate::PriceMode>,
    },
    ValuationCloses {
        #[serde(deserialize_with = "crate::io::required_nullable")]
        security: Option<String>,
        page: PageRequest,
    },
    ValuationCloseVersions {
        #[serde(deserialize_with = "crate::io::required_nullable")]
        security: Option<String>,
        group: ValuationCloseKey,
        page: PageRequest,
    },
    ValuationChanges {
        #[serde(deserialize_with = "crate::io::required_nullable")]
        security: Option<String>,
        page: PageRequest,
    },
    HoldingDetail {
        id: String,
        period: HoldingPeriod,
        trades: PageRequest,
        prices: PageRequest,
    },
    AccountDetail {
        id: String,
        #[serde(default, skip_serializing_if = "HoldingPeriod::is_month")]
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
        accounts: PageRequest,
        holdings: PageRequest,
        debts: PageRequest,
    },
    PortfolioAllocation {
        dimension: PortfolioDimension,
        #[serde(deserialize_with = "crate::io::required_nullable")]
        key: Option<String>,
        page: PageRequest,
    },
    AssetHistory {
        period: AssetHistoryPeriod,
        page: PageRequest,
        gaps: PageRequest,
    },
    AssetHistoryBreakdown {
        period: AssetHistoryPeriod,
        end: String,
        page: PageRequest,
    },
    AssetArchive {
        kind: AssetArchiveKind,
        page: PageRequest,
    },
    PortfolioHistory {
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
        page: PageRequest,
    },
    RecordDays {
        from: String,
        to: String,
        kinds: Vec<RecordType>,
        search: Option<String>,
        weights_only: bool,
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
    SnapshotDetail,
    ValuationRates,
    HistoricalRates,
    ValuationSecurities,
    ValuationSeries,
    ValuationCloses,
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
    PortfolioAllocation,
    PortfolioHistory,
    AssetHistory,
    AssetHistoryBreakdown,
    AssetArchive,
    Health,
    IntegrationStatus,
    Records,
    RecordDays,
    PendingDrafts,
    Record,
    PrivateRows,
    ServiceCall,
}

/// Owner-initiated operations. Budget changes still require native review;
/// navigation requests target a currently existing native object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Command {
    AssetHistoryAction {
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

/// Fixed native asset utilities, never a raw route or arbitrary command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetTool {
    NewEntry,
    CreateAccount,
    StatementImport,
    ArchivedAccounts,
    Watchlist,
    ClosedHoldings,
    PricesAndRates,
    AssetHistory,
    AssetHistoryAll,
    AssetSnapshots,
}

#[cfg(test)]
pub(crate) fn valid_action_payload(payload: Option<&Value>) -> bool {
    payload.is_none_or(|value| serde_json::to_vec(value).is_ok_and(|json| json.len() <= 1024))
}

fn has(manifest: &Manifest, granted: &[Permission], permission: Permission) -> bool {
    manifest.permissions.contains(&permission) && granted.contains(&permission)
}

fn general_scope(scope: &Scope) -> bool {
    matches!(
        scope,
        Scope::Today
            | Scope::Review { .. }
            | Scope::Page
            | Scope::Feature { .. }
            | Scope::Settings
            | Scope::Tab { .. }
    )
}

fn spending_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    if !general_scope(&inputs.scope) {
        return Err("spending needs a general scope".into());
    }
    let days = manifest
        .inputs
        .transactions_days
        .ok_or("spending needs transactions_days")?;
    let today = civil(&inputs.today).ok_or("invalid spending query origin date")?;
    let first = today
        .checked_sub(Span::new().days(i64::from(days)))
        .map_err(|_| "invalid spending query window")?;
    let range = match &inputs.scope {
        Scope::Review { from, to } => (
            civil(from).ok_or("invalid review start")?.max(first),
            civil(to).ok_or("invalid review end")?.min(today),
        ),
        _ => (first, today),
    };
    if range.0 > range.1 {
        return Err("empty spending query window".into());
    }
    Ok(range)
}

fn health_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    if !general_scope(&inputs.scope) {
        return Err("health query needs a general scope".into());
    }
    let days = manifest
        .inputs
        .health
        .as_ref()
        .ok_or("health query needs a declared health spec")?
        .days;
    recent_range(&inputs.today, &inputs.scope, days)
        .filter(|(first, last)| first <= last)
        .ok_or_else(|| "empty or invalid health query window".into())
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
    if !general_scope(&inputs.scope) {
        return Err("portfolio history needs a general scope".into());
    }
    let days = manifest
        .inputs
        .portfolio_history_days
        .ok_or("portfolio history needs portfolio_history_days")?;
    recent_range(&inputs.today, &inputs.scope, days)
        .filter(|(first, last)| first <= last)
        .ok_or_else(|| "empty or invalid portfolio history window".into())
}

fn record_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    if !general_scope(&inputs.scope) {
        return Err("record query needs a general scope".into());
    }
    let days = manifest
        .inputs
        .records
        .as_ref()
        .ok_or("record query needs a declared read spec")?
        .days;
    recent_range(&inputs.today, &inputs.scope, days)
        .filter(|(first, last)| first <= last)
        .ok_or_else(|| "empty or invalid record query window".into())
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

#[cfg(test)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HealthResult {
    from: String,
    to: String,
    series: HealthInput,
}

#[cfg(test)]
impl HealthResult {
    fn parse(value: &Value) -> Result<Self, String> {
        serde_json::from_value(value.clone()).map_err(|e| e.to_string())
    }

    fn check(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        Query::Health {
            from: self.from.clone(),
            to: self.to.clone(),
        }
        .check_context(manifest, granted, inputs)?;
        let spec = manifest
            .inputs
            .health
            .as_ref()
            .ok_or("health response needs a declared health spec")?;
        self.series.check_sample(spec)?;
        let from = civil(&self.from).ok_or("invalid health response start")?;
        let to = civil(&self.to).ok_or("invalid health response end")?;
        if self
            .series
            .clone()
            .filter(spec, Some((from, to)))
            .unwrap_or_default()
            != self.series
        {
            return Err("health response series exceed their authorized interval".into());
        }
        Ok(())
    }
}

fn check_valuation_scope(
    manifest: &Manifest,
    inputs: &Inputs,
    security: Option<&str>,
) -> Result<(), String> {
    if valuation_security_scope(manifest, &inputs.scope, security) {
        Ok(())
    } else {
        Err("query outside exact valuation-maintenance security scope".into())
    }
}

#[cfg(test)]
impl Effect {
    /// Validate declarative output even before applying the invocation context.
    pub(crate) fn check_permission(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
    ) -> Result<(), String> {
        match self {
            Self::Query { id, query } => {
                if !valid_extension_id(id) {
                    return Err("invalid query identity".into());
                }
                query.kind().check_permission(manifest, granted)?;
                query.check_shape(manifest)
            }
            Self::Command { command } => command.check_permission(manifest, granted),
            Self::Source { id, task, input } => {
                if !valid_extension_id(id) || !has(manifest, granted, Permission::SourceTasks) {
                    return Err("source task requires valid identity and source-tasks grant".into());
                }
                manifest
                    .source_task(task)
                    .ok_or("undeclared source task")?
                    .check_input(input)
            }
            Self::File { id, task } => {
                if !valid_extension_id(id) || !has(manifest, granted, Permission::FileTasks) {
                    return Err("file task requires valid identity and file-tasks grant".into());
                }
                manifest.file_task(task).ok_or("undeclared file task")?;
                Ok(())
            }
            Self::Model { id, task, input } => {
                if !valid_extension_id(id) || !has(manifest, granted, Permission::ModelTasks) {
                    return Err("model task requires valid identity and model-tasks grant".into());
                }
                manifest
                    .model_task(task)
                    .ok_or("undeclared model task")?
                    .check_input(input)
            }
        }
    }

    pub(crate) fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
        event: Option<&Interaction>,
    ) -> Result<(), String> {
        match self {
            Self::Query { query, .. } => query.check_context(manifest, granted, inputs),
            Self::Model { .. } | Self::File { .. } | Self::Source { .. } => {
                self.check_permission(manifest, granted)?;
                if !matches!(event, Some(Interaction::Action { .. }))
                    || !general_scope(&inputs.scope)
                {
                    return Err("one-shot task requires a current owner button action".into());
                }
                Ok(())
            }
            Self::Command { command } => {
                if !matches!(event, Some(Interaction::Action { .. }))
                    || !general_scope(&inputs.scope)
                {
                    return Err("host command needs a current owner button action".into());
                }
                command.check_context(manifest, granted, inputs)
            }
        }
    }
}

#[cfg(test)]
mod tests;
