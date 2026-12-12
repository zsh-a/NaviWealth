//! Interactive extensions still communicate only through typed data.
//! Effects ask the host for a capability; no JavaScript host handle exists.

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
                        let scope = asset_history_scope(manifest, &inputs.scope, today)
                            .ok_or("asset history needs exact feature scope")?;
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

impl Query {
    pub const fn kind(&self) -> QueryKind {
        match self {
            Self::TodaySummary {} => QueryKind::TodaySummary,
            Self::SnapshotHistory { .. } => QueryKind::SnapshotHistory,
            Self::SnapshotDetail { .. } => QueryKind::SnapshotDetail,
            Self::ValuationRates { .. } => QueryKind::ValuationRates,
            Self::HistoricalRates { .. } => QueryKind::HistoricalRates,
            Self::ValuationCloses { .. } => QueryKind::ValuationCloses,
            Self::ValuationCloseVersions { .. } => QueryKind::ValuationCloseVersions,
            Self::ValuationChanges { .. } => QueryKind::ValuationChanges,
            Self::AccountDetail { .. } => QueryKind::AccountDetail,
            Self::HoldingDetail { .. } => QueryKind::HoldingDetail,
            Self::Spending { .. } => QueryKind::Spending,
            Self::ReviewSummary { .. } => QueryKind::ReviewSummary,
            Self::ReviewFinanceDetail { .. } => QueryKind::ReviewFinanceDetail,
            Self::ReviewBodyDetail { .. } => QueryKind::ReviewBodyDetail,
            Self::ReviewEventDetail { .. } => QueryKind::ReviewEventDetail,
            Self::ReviewReading { .. } => QueryKind::ReviewReading,
            Self::Portfolio { .. } => QueryKind::Portfolio,
            Self::PortfolioAllocation { .. } => QueryKind::PortfolioAllocation,
            Self::PortfolioHistory { .. } => QueryKind::PortfolioHistory,
            Self::AssetHistory { .. } => QueryKind::AssetHistory,
            Self::AssetHistoryBreakdown { .. } => QueryKind::AssetHistoryBreakdown,
            Self::AssetArchive { .. } => QueryKind::AssetArchive,
            Self::Health { .. } => QueryKind::Health,
            Self::IntegrationStatus {} => QueryKind::IntegrationStatus,
            Self::Records { .. } => QueryKind::Records,
            Self::RecordDays { .. } => QueryKind::RecordDays,
            Self::PendingDrafts { .. } => QueryKind::PendingDrafts,
            Self::Record { .. } => QueryKind::Record,
            Self::PrivateRows { .. } => QueryKind::PrivateRows,
            Self::ServiceCall { .. } => QueryKind::ServiceCall,
        }
    }

    fn service_call(&self) -> Option<ServiceCall> {
        match self {
            Self::ServiceCall {
                provider,
                service,
                version,
                input,
            } => Some(ServiceCall {
                provider: provider.clone(),
                service: service.clone(),
                version: version.clone(),
                input: input.clone(),
            }),
            _ => None,
        }
    }

    fn check_shape(&self, manifest: &Manifest) -> Result<(), String> {
        match self {
            Self::AssetHistory { page, gaps, .. } => {
                page.check()?;
                gaps.check()?;
            }
            Self::AssetHistoryBreakdown { end, page, .. } => {
                civil(end).ok_or("invalid history breakdown day")?;
                page.check()?;
            }
            Self::AssetArchive { page, .. } => page.check()?,
            Self::SnapshotHistory { page, gaps, .. } => {
                page.check()?;
                gaps.check()?;
            }
            Self::SnapshotDetail {
                id,
                balances,
                holdings,
            } => {
                check_snapshot_id(id)?;
                balances.check()?;
                holdings.check()?;
            }
            Self::ValuationRates {
                currency,
                rates,
                affected,
                ..
            } => {
                if !valid_rate_currency(currency) {
                    return Err("invalid selected foreign currency".into());
                }
                rates.check()?;
                affected.check()?;
            }
            Self::HistoricalRates { page } => page.check()?,
            Self::ValuationCloses { security, page }
            | Self::ValuationChanges { security, page } => {
                check_security(security.as_deref())?;
                page.check()?;
            }
            Self::ValuationCloseVersions {
                security,
                group,
                page,
            } => {
                check_security(security.as_deref())?;
                group.check()?;
                page.check()?;
            }
            Self::HoldingDetail {
                id, trades, prices, ..
            } => {
                if !crate::holding_detail::valid_holding_detail_id(id) {
                    return Err("invalid native holding detail identity".into());
                }
                trades.check()?;
                prices.check()?;
            }
            Self::AccountDetail {
                id,
                transactions,
                checks,
            } => {
                if !crate::account_detail::valid_account_detail_id(id) {
                    return Err("invalid native account detail identity".into());
                }
                transactions.check()?;
                checks.check()?;
            }
            Self::ReviewReading { selection, page } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("Review reading needs declared sections")?;
                spec.check_reading_details()?;
                spec.check_selection(selection)?;
                page.check()?;
            }
            Self::ReviewEventDetail { selection, detail } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("Review event detail needs declared sections")?;
                spec.check_selection(selection)?;
                detail.check(spec)?;
            }
            Self::ReviewBodyDetail { selection, days } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review body detail needs declared sections")?;
                spec.check_health_details()?;
                spec.check_selection(selection)?;
                crate::review::check_body_days(*days)?;
            }
            Self::ReviewFinanceDetail {
                selection,
                kind,
                category,
                page,
            } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review detail needs declared sections")?;
                spec.check_finance_details()?;
                spec.check_selection(selection)?;
                kind.check_category(category.as_deref())?;
                page.check()?;
            }
            Self::ReviewSummary { selection } => {
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review summary needs declared sections")?
                    .check_selection(selection)?;
            }
            Self::Portfolio {
                accounts,
                holdings,
                debts,
            } => {
                accounts.check()?;
                holdings.check()?;
                debts.check()?;
            }
            Self::PortfolioAllocation {
                dimension,
                key,
                page,
            } => {
                page.check()?;
                if key.as_ref().is_some_and(|key| !dimension.accepts_key(key)) {
                    return Err("invalid allocation dimension key".into());
                }
            }
            Self::Records {
                from,
                to,
                kinds,
                search,
                weights_only,
                page,
            } => {
                page.check()?;
                check_record_filter(manifest, kinds, search.as_deref(), *weights_only)?;
                checked_interval(from, to).ok_or("invalid record query interval")?;
            }
            Self::RecordDays {
                from,
                to,
                kinds,
                search,
                weights_only,
            } => {
                manifest
                    .inputs
                    .records
                    .as_ref()
                    .ok_or("missing record read spec")?
                    .check_day_index()?;
                check_record_filter(manifest, kinds, search.as_deref(), *weights_only)?;
                if kinds.contains(&RecordType::Draft) {
                    return Err("record calendar only exposes confirmed kinds".into());
                }
                checked_day_interval(from, to, 42)
                    .ok_or("record calendar requires at most 42 inclusive days")?;
            }
            Self::PendingDrafts { page } => page.check()?,
            Self::Record { record } => {
                record.check()?;
                if !declared_record_kinds(manifest, &[record.kind]) {
                    return Err("record kind was not declared by this extension".into());
                }
            }
            Self::PrivateRows {
                table,
                index,
                equals,
                page,
                ..
            } => {
                manifest
                    .private_data
                    .as_ref()
                    .ok_or("private data not declared")?
                    .check_query(table, index.as_deref(), equals, page)?;
            }
            Self::ServiceCall { .. } => {
                self.service_call()
                    .expect("service variant")
                    .check_contract(manifest)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Validate a typed request against the declared native data contract.
    pub fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.kind().check_scope(manifest, granted, inputs)?;
        self.check_shape(manifest)?;
        match self {
            Self::SnapshotDetail { id, .. }
                if snapshot_detail_id(manifest, &inputs.scope)
                    .is_some_and(|target| target != id) =>
            {
                return Err("snapshot differs from selected identity".into());
            }
            // The Assets overview reads only its own change since yesterday.
            Self::AssetHistoryBreakdown {
                period: AssetHistoryPeriod::Day,
                end,
                ..
            } if matches!(
                inputs.scope,
                Scope::Page
                    | Scope::Tab {
                        tab: crate::PageTab::Assets
                    }
            ) =>
            {
                if end != &inputs.today {
                    return Err("today's asset change ends today".into());
                }
            }
            Self::AssetHistory { period, .. } | Self::AssetHistoryBreakdown { period, .. } => {
                let today = civil(&inputs.today).ok_or("invalid history day")?;
                if let Some((_, to)) = changes_scope(manifest, &inputs.scope, today) {
                    return match self {
                        Self::AssetHistoryBreakdown {
                            period: AssetHistoryPeriod::Comparison,
                            end,
                            ..
                        } if civil(end) == Some(to) => Ok(()),
                        _ => Err("breakdown differs from selected interval".into()),
                    };
                }
                let comparison = asset_history_scope(manifest, &inputs.scope, today)
                    .ok_or("asset history needs exact feature scope")?;
                if period.bounds(today, None, comparison).is_none() {
                    return Err("comparison requires exact history span".into());
                }
                if let Self::AssetHistoryBreakdown { end, .. } = self {
                    period.check_day(
                        today,
                        comparison,
                        civil(end).ok_or("invalid breakdown day")?,
                    )?;
                }
            }
            Self::AssetArchive { kind, .. } if !kind.scope(manifest, &inputs.scope) => {
                return Err("asset archive query outside exact selected kind".into());
            }
            Self::ValuationRates { .. } => check_valuation_scope(manifest, inputs, None)?,
            Self::ValuationCloses { security, .. }
            | Self::ValuationCloseVersions { security, .. }
            | Self::ValuationChanges { security, .. } => {
                check_valuation_scope(manifest, inputs, security.as_deref())?
            }
            _ => {}
        }
        if let Self::HoldingDetail { id, .. } = self
            && !crate::holding_detail::holding_read_scope(manifest, &inputs.scope, id)
        {
            return Err("holding detail query outside exact selected holding".into());
        }
        if let Self::AccountDetail { id, .. } = self
            && !crate::account_detail::account_read_scope(manifest, &inputs.scope, id)
        {
            return Err("account detail query is outside the exact selected account".into());
        }
        if let Self::ReviewEventDetail {
            selection,
            detail: ReviewEventQuery::Records { day: Some(day), .. },
        } = self
        {
            crate::review::check_review_day(*selection, day, &inputs.today)?;
        }
        if let Self::Spending { from, to } = self {
            let (first, last) = spending_range(manifest, inputs)?;
            let from = civil(from).ok_or("invalid spending query start")?;
            let to = civil(to).ok_or("invalid spending query end")?;
            if from < first || to > last || from > to {
                return Err("spending query exceeds granted date or Review scope".into());
            }
        }
        if let Self::Health { from, to } = self {
            check_health_interval(manifest, inputs, from, to)?;
        }
        if let Self::PortfolioHistory { from, to } = self {
            let (first, last) = portfolio_history_range(manifest, inputs)?;
            let from = civil(from).ok_or("invalid portfolio history start")?;
            let to = civil(to).ok_or("invalid portfolio history end")?;
            if from < first
                || to > last
                || from > to
                || from
                    .checked_add(Span::new().days(365))
                    .is_ok_and(|cap| to > cap)
            {
                return Err(
                    "portfolio history exceeds authorized dates or 366 inclusive days".into(),
                );
            }
        }
        if let Self::Records { from, to, .. } | Self::RecordDays { from, to, .. } = self {
            let (first, last) = record_range(manifest, inputs)?;
            let (from, to) = checked_interval(from, to).ok_or("invalid record query interval")?;
            if from < first || to > last {
                return Err("record query exceeds authorized dates or Review scope".into());
            }
        }
        if let Self::Record { record } = self {
            check_record_ref(manifest, inputs, record)?;
        }
        if let Some(call) = self.service_call() {
            call.check(manifest, &inputs.scope)?;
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

impl QueryKind {
    pub(crate) fn check_permission(
        self,
        manifest: &Manifest,
        granted: &[Permission],
    ) -> Result<(), String> {
        match self {
            Self::AssetHistory | Self::AssetHistoryBreakdown
                if has(manifest, granted, Permission::ReadAssetHistory) =>
            {
                Ok(())
            }
            Self::AssetHistory | Self::AssetHistoryBreakdown => {
                Err("asset history requires read-asset-history".into())
            }
            Self::AssetArchive if has(manifest, granted, Permission::ReadPortfolio) => Ok(()),
            Self::AssetArchive => Err("asset archive requires read-portfolio".into()),
            Self::SnapshotHistory | Self::SnapshotDetail
                if has(manifest, granted, Permission::ReadValuationSnapshots) =>
            {
                Ok(())
            }
            Self::SnapshotHistory | Self::SnapshotDetail => {
                Err("recorded net-worth history requires read-valuation-snapshots".into())
            }
            Self::ValuationRates
            | Self::HistoricalRates
            | Self::ValuationCloses
            | Self::ValuationCloseVersions
            | Self::ValuationChanges
                if has(manifest, granted, Permission::ReadValuationRecords) =>
            {
                Ok(())
            }
            Self::ValuationRates
            | Self::HistoricalRates
            | Self::ValuationCloses
            | Self::ValuationCloseVersions
            | Self::ValuationChanges => {
                Err("valuation archive requires read-valuation-records".into())
            }
            Self::HoldingDetail
                if has(manifest, granted, Permission::ReadPortfolio)
                    && has(manifest, granted, Permission::ReadHoldingDetails) =>
            {
                Ok(())
            }
            Self::HoldingDetail => {
                Err("holding detail requires read-portfolio and read-holding-details".into())
            }
            Self::AccountDetail
                if has(manifest, granted, Permission::ReadPortfolio)
                    && has(manifest, granted, Permission::ReadAccountDetails) =>
            {
                Ok(())
            }
            Self::AccountDetail => {
                Err("account detail requires read-portfolio and read-account-details".into())
            }
            Self::TodaySummary if has(manifest, granted, Permission::ReadToday) => Ok(()),
            Self::TodaySummary => Err("Today summary requires read-today".into()),
            Self::Spending
                if has(manifest, granted, Permission::ReadFinance)
                    && manifest.inputs.transactions_days.is_some() =>
            {
                Ok(())
            }
            Self::Portfolio | Self::PortfolioAllocation
                if has(manifest, granted, Permission::ReadPortfolio) =>
            {
                Ok(())
            }
            Self::ReviewReading => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_reading_details()
            }
            Self::ReviewEventDetail => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_event_details()
            }
            Self::ReviewBodyDetail => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_health_details()
            }
            Self::ReviewFinanceDetail => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_finance_details()
            }
            Self::ReviewSummary
                if has(manifest, granted, Permission::ReadReview)
                    && manifest.inputs.review.is_some() =>
            {
                Ok(())
            }
            Self::ReviewSummary => {
                Err("review summary needs read-review and declared sections".into())
            }
            Self::PortfolioHistory
                if has(manifest, granted, Permission::ReadPortfolioHistory)
                    && manifest.inputs.portfolio_history_days.is_some() =>
            {
                Ok(())
            }
            Self::PrivateRows if manifest.private_data.is_some() => Ok(()),
            Self::ServiceCall
                if manifest
                    .dependencies
                    .iter()
                    .any(|dep| !dep.services.is_empty()) =>
            {
                Ok(())
            }
            Self::RecordDays | Self::PendingDrafts => {
                Self::Records.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .records
                    .as_ref()
                    .ok_or("missing record read spec")?;
                spec.check_day_index()?;
                if self == Self::PendingDrafts && !spec.kinds.contains(&RecordType::Draft) {
                    return Err("pending drafts require declared Draft records".into());
                }
                Ok(())
            }
            Self::Records | Self::Record
                if has(manifest, granted, Permission::ReadRecords)
                    && manifest.inputs.records.is_some() =>
            {
                Ok(())
            }
            Self::IntegrationStatus
                if has(manifest, granted, Permission::RunIntegration)
                    && manifest.integration.is_some() =>
            {
                Ok(())
            }
            Self::IntegrationStatus => {
                Err("integration status requires run-integration and a declared integration".into())
            }
            Self::Health
                if has(manifest, granted, Permission::ReadHealthSeries)
                    && manifest.inputs.health.is_some() =>
            {
                Ok(())
            }
            Self::Spending => {
                Err("spending query needs finance grant and transactions_days".into())
            }
            Self::Portfolio | Self::PortfolioAllocation => {
                Err("portfolio query needs the read-portfolio grant".into())
            }
            Self::PortfolioHistory => Err(
                "portfolio history needs read-portfolio-history and portfolio_history_days".into(),
            ),
            Self::Health => {
                Err("health query needs granted health series and a health spec".into())
            }
            Self::Records | Self::Record => {
                Err("record query needs read-records and a read spec".into())
            }
            Self::PrivateRows => Err("private data not declared".into()),
            Self::ServiceCall => Err("no service dependency declared".into()),
        }
    }

    fn check_scope(
        self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.check_permission(manifest, granted)?;
        match self {
            Self::AssetHistoryBreakdown if civil(&inputs.today)
                .is_some_and(|today| changes_scope(manifest, &inputs.scope, today).is_some()) => Ok(()),
            Self::AssetHistory | Self::AssetHistoryBreakdown if civil(&inputs.today)
                .is_some_and(|today|asset_history_scope(manifest,&inputs.scope,today).is_some()) => Ok(()),
            // The Assets overview's day change; the query narrows it to `day` ending today.
            Self::AssetHistoryBreakdown if matches!(inputs.scope, Scope::Page | Scope::Tab { tab: crate::PageTab::Assets }) => Ok(()),
            Self::AssetHistory | Self::AssetHistoryBreakdown => Err("asset history requires exact semantic scope".into()),
            Self::AssetArchive if civil(&inputs.today).is_some() &&
                [AssetArchiveKind::ArchivedAccounts,AssetArchiveKind::ClosedHoldings].into_iter().any(|kind|kind.scope(manifest,&inputs.scope)) => Ok(()),
            Self::AssetArchive => Err("asset archive requires exact semantic scope".into()),
            Self::SnapshotDetail if civil(&inputs.today).is_some() && snapshot_detail_id(manifest, &inputs.scope).is_some() => Ok(()),
            Self::SnapshotHistory | Self::SnapshotDetail
                if civil(&inputs.today).is_some_and(|today| snapshot_scope(manifest, &inputs.scope, today)) => Ok(()),
            Self::SnapshotHistory | Self::SnapshotDetail => {
                Err("recorded net-worth history requires exact net-worth-snapshots feature scope".into())
            }
            Self::ValuationRates | Self::ValuationCloses | Self::ValuationCloseVersions | Self::ValuationChanges
                if civil(&inputs.today).is_some() && valuation_feature_scope(manifest, &inputs.scope).is_some() => Ok(()),
            Self::ValuationRates | Self::ValuationCloses | Self::ValuationCloseVersions | Self::ValuationChanges
                => Err("valuation archive requires exact semantic feature scope".into()),
            Self::HistoricalRates if civil(&inputs.today).is_some_and(|today| historical_rate_scope(manifest, &inputs.scope, today).is_some()) => Ok(()),
            Self::HistoricalRates => Err("historical rates require exact semantic feature scope".into()),
            Self::HoldingDetail if civil(&inputs.today).is_some() && (
                crate::holding_detail::holding_feature_id(manifest,&inputs.scope).is_some()
                || matches!(&inputs.scope,Scope::Holding{id} if crate::holding_detail::valid_holding_detail_id(id))
            )=>Ok(()),
            Self::HoldingDetail=>Err("holding detail requires exact semantic feature or independent holding contribution".into()),
            Self::AccountDetail if civil(&inputs.today).is_some() && (
                crate::account_detail::account_feature_id(manifest,&inputs.scope).is_some()
                || matches!(&inputs.scope,Scope::Account{id} if crate::account_detail::valid_account_detail_id(id))
            )=>Ok(()),
            Self::AccountDetail=>Err("account detail requires its exact semantic feature or independent account contribution".into()),
            Self::TodaySummary if today_scope(&inputs.scope) && civil(&inputs.today).is_some() => {
                Ok(())
            }
            Self::TodaySummary => {
                Err("Today summary requires current Today or own extension page scope".into())
            }
            Self::ReviewSummary
            | Self::ReviewFinanceDetail
            | Self::ReviewBodyDetail
            | Self::ReviewEventDetail
            | Self::ReviewReading
                if review_scope(&inputs.scope) =>
            {
                Ok(())
            }
            Self::ReviewSummary
            | Self::ReviewFinanceDetail
            | Self::ReviewBodyDetail
            | Self::ReviewEventDetail
            | Self::ReviewReading => {
                Err("review summary requires Review tab or extension page scope".into())
            }
            Self::Spending => spending_range(manifest, inputs).map(|_| ()),
            Self::Health => health_range(manifest, inputs).map(|_| ()),
            Self::IntegrationStatus if general_scope(&inputs.scope) => Ok(()),
            Self::IntegrationStatus => Err("integration status needs general scope".into()),
            Self::Records | Self::Record | Self::RecordDays | Self::PendingDrafts => {
                record_range(manifest, inputs).map(|_| ())
            }
            // Own private data is safe to read from every matching view
            // mount; the host already validated Slot and Scope together.
            Self::PrivateRows | Self::ServiceCall => Ok(()),
            Self::PortfolioHistory => portfolio_history_range(manifest, inputs).map(|_| ()),
            Self::Portfolio | Self::PortfolioAllocation
                if general_scope(&inputs.scope)
                    && !matches!(inputs.scope, Scope::Review { .. }) =>
            {
                Ok(())
            }
            Self::Portfolio | Self::PortfolioAllocation => {
                Err("today's portfolio is unavailable in this scope".into())
            }
        }
    }
}

impl Command {
    fn check_permission(&self, manifest: &Manifest, granted: &[Permission]) -> Result<(), String> {
        match self {
            Self::AssetHistoryAction { target } => {
                QueryKind::AssetHistory.check_permission(manifest, granted)?;
                target.check()?;
            }
            Self::ValuationAction { target } => {
                QueryKind::ValuationRates.check_permission(manifest, granted)?;
                target.check(None)?;
            }
            Self::HoldingAction { id, target } => {
                QueryKind::HoldingDetail.check_permission(manifest, granted)?;
                if !crate::holding_detail::valid_holding_detail_id(id) {
                    return Err("invalid native holding action identity".into());
                }
                target.check(None)?;
            }
            Self::AccountAction { id, target } => {
                QueryKind::AccountDetail.check_permission(manifest, granted)?;
                if !crate::account_detail::valid_account_detail_id(id) {
                    return Err("invalid native account action identity".into());
                }
                target.check(None)?;
            }
            Self::TodayAction { .. } => {
                QueryKind::TodaySummary.check_permission(manifest, granted)?
            }
            // Opening the shell's own Settings reads and writes nothing.
            Self::OpenSettings {} => {}
            Self::OpenIntegrationCredentials {}
            | Self::RunIntegration { .. }
            | Self::StopIntegration {} => {
                QueryKind::IntegrationStatus.check_permission(manifest, granted)?;
                if let Self::RunIntegration { task, input } = self {
                    let spec = manifest
                        .integration
                        .as_ref()
                        .ok_or("integration not declared")?;
                    if !spec.allows_task(task) {
                        return Err("unknown or reserved integration task".into());
                    }
                    crate::integration::check_input(input)?;
                }
            }

            Self::ProposeRecords { records } => {
                if !has(manifest, granted, Permission::ProposeRecords) {
                    return Err("record proposal needs the propose-records grant".into());
                }
                if !(1..=10).contains(&records.len())
                    || !serde_json::to_vec(records).is_ok_and(|json| json.len() <= 64 * 1024)
                {
                    return Err("record proposal must have 1–10 records within 64 KiB".into());
                }
                for record in records {
                    let kind: DraftKind = record
                        .get("kind")
                        .and_then(|kind| serde_json::from_value(kind.clone()).ok())
                        .ok_or("record proposal needs a recognized draft kind")?;
                    if !manifest.draft_kinds.contains(&kind) {
                        return Err(
                            "record proposal kind was not declared by this extension".into()
                        );
                    }
                }
            }
            Self::OpenReviewNote { selection, day } => {
                QueryKind::ReviewSummary.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_selection(selection)?;
                spec.check_section(ReviewSection::Notes)?;
                if civil(day).is_none() {
                    return Err("invalid Review note day".into());
                }
            }
            Self::ReviewReading { selection, target } => {
                QueryKind::ReviewReading.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_selection(selection)?;
                target.check(spec)?;
            }
            Self::OpenReviewEvent {
                selection,
                event,
                id,
                day,
            } => {
                QueryKind::ReviewEventDetail.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_selection(selection)?;
                event.check()?;
                if !crate::review::valid_review_event_id(id) || civil(day).is_none() {
                    return Err("invalid native Review event identity or day".into());
                }
            }
            Self::OpenReviewBody { selection, target } => {
                QueryKind::ReviewBodyDetail.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_selection(selection)?;
                if let ReviewBodyTarget::WeightDay { day } = target
                    && civil(day).is_none()
                {
                    return Err("invalid weight day".into());
                }
            }
            Self::OpenReviewFinance { selection, target } => {
                QueryKind::ReviewFinanceDetail.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_selection(selection)?;
                target.check(*selection)?;
            }
            Self::OpenReviewDay { selection, day } => {
                QueryKind::ReviewSummary.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review days need declared sections")?;
                spec.check_selection(selection)?;
                spec.check_section(ReviewSection::Health)?;
                if civil(day).is_none() {
                    return Err("invalid Review day".into());
                }
            }
            Self::OpenPage { route, params } => {
                manifest.route(route, params)?;
            }
            Self::OpenAccount { id } | Self::OpenHolding { id } => {
                if !has(manifest, granted, Permission::ReadPortfolio) {
                    return Err("opening portfolio objects needs the read-portfolio grant".into());
                }
                // Account IDs are canonical account/currency names and may
                // contain Unicode. The native domain validates actual identity.
                if !valid_portfolio_id(id) {
                    return Err("invalid portfolio object identity".into());
                }
            }
            Self::OpenAssetTool { .. } => {
                if !has(manifest, granted, Permission::ReadPortfolio) {
                    return Err("opening an asset utility needs the read-portfolio grant".into());
                }
            }
            Self::RetryPortfolioQuotes {} => {
                QueryKind::Portfolio.check_permission(manifest, granted)?;
            }
            Self::OpenMissingPortfolioRate { currency } => {
                QueryKind::Portfolio.check_permission(manifest, granted)?;
                if !valid_rate_currency(currency) {
                    return Err("invalid selected foreign currency".into());
                }
            }
            Self::RecordUtility { target } => {
                QueryKind::Records.check_permission(manifest, granted)?;
                target.check(
                    manifest
                        .inputs
                        .records
                        .as_ref()
                        .ok_or("missing record read spec")?,
                )?;
            }
            Self::RecordAction { record, action } => {
                QueryKind::Record.check_permission(manifest, granted)?;
                record.check()?;
                if !declared_record_kinds(manifest, &[record.kind])
                    || !record.kind.allows_action(*action)
                {
                    return Err(
                        "record action does not match its declared kind or native operation".into(),
                    );
                }
            }
            Self::PrivateTransaction { operations } => {
                manifest
                    .private_data
                    .as_ref()
                    .ok_or("private data not declared")?
                    .check_operations(operations)?;
            }
        }
        Ok(())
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

impl Command {
    /// Validate an owner-initiated native command without a scripted interaction envelope.
    pub fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.check_permission(manifest, granted)?;
        if !general_scope(&inputs.scope) {
            return Err("native command requires a page scope".into());
        }
        match self {
            Command::RetryPortfolioQuotes {} | Command::OpenMissingPortfolioRate { .. } => {
                if !matches!(
                    inputs.scope,
                    Scope::Page
                        | Scope::Tab {
                            tab: crate::PageTab::Assets
                        }
                ) {
                    return Err("portfolio action requires the current portfolio page".into());
                }
            }
            Command::AssetHistoryAction { target } => {
                let today = civil(&inputs.today).ok_or("invalid history day")?;
                let comparison = if let Some(range) = changes_scope(manifest, &inputs.scope, today)
                {
                    match target {
                        AssetHistoryAction::OpenHolding {
                            period: AssetHistoryPeriod::Comparison,
                            end,
                            ..
                        }
                        | AssetHistoryAction::OpenTransaction {
                            period: AssetHistoryPeriod::Comparison,
                            end,
                            ..
                        } if civil(end) == Some(range.1) => Some(range),
                        _ => return Err("action outside selected breakdown".into()),
                    }
                } else {
                    asset_history_scope(manifest, &inputs.scope, today)
                        .ok_or("asset history action requires exact feature scope")?
                };
                target.check_scope(today, comparison)?;
            }
            Command::OpenAccount { .. }
                if AssetArchiveKind::ClosedHoldings.scope(manifest, &inputs.scope) =>
            {
                return Err("cannot open account from closed holdings archive".into());
            }
            Command::OpenHolding { .. }
                if AssetArchiveKind::ArchivedAccounts.scope(manifest, &inputs.scope) =>
            {
                return Err("cannot open holding from archived account scope".into());
            }
            Command::ValuationAction { target } => {
                let today = civil(&inputs.today).ok_or("invalid valuation action date")?;
                target.check(Some(today))?;
                if let Some((_, from, to)) = historical_rate_scope(manifest, &inputs.scope, today) {
                    match target {
                        ValuationAction::RetryHistoricalRate {} => {}
                        ValuationAction::EditHistoricalRate { day }
                            if civil(day).is_some_and(|day| day >= from && day <= to) => {}
                        _ => {
                            return Err("rate action exceeds exact historical scope".into());
                        }
                    }
                } else {
                    let security = valuation_feature_scope(manifest, &inputs.scope)
                        .ok_or("valuation action requires exact semantic feature owner scope")?;
                    if matches!(
                        target,
                        ValuationAction::EditHistoricalRate { .. }
                            | ValuationAction::RetryHistoricalRate {}
                    ) {
                        return Err("historical rate action requires exact historical scope".into());
                    }
                    if !security.is_empty() {
                        return Err("rate action requires global valuation scope".into());
                    }
                }
            }
            Command::HoldingAction { id, target } => {
                if crate::holding_detail::holding_feature_id(manifest, &inputs.scope)
                    != Some(id.as_str())
                {
                    return Err("holding action requires exact semantic feature owner scope".into());
                }
                target.check(Some(
                    civil(&inputs.today).ok_or("invalid holding action date")?,
                ))?;
            }
            Command::AccountAction { id, target } => {
                if crate::account_detail::account_feature_id(manifest, &inputs.scope)
                    != Some(id.as_str())
                {
                    return Err("account action requires exact semantic feature owner scope".into());
                }
                target.check(Some(
                    civil(&inputs.today).ok_or("invalid account action date")?,
                ))?;
            }
            Command::TodayAction { .. } => {
                QueryKind::TodaySummary.check_scope(manifest, granted, inputs)?;
            }
            Command::OpenSettings {} => {
                if !matches!(inputs.scope, Scope::Tab { .. }) {
                    return Err("settings opens only from a tab provider".into());
                }
            }
            Command::OpenIntegrationCredentials {}
            | Command::RunIntegration { .. }
            | Command::StopIntegration {} => {
                QueryKind::IntegrationStatus.check_scope(manifest, granted, inputs)?;
            }

            Command::OpenReviewNote { selection, day } => {
                QueryKind::ReviewSummary.check_scope(manifest, granted, inputs)?;
                crate::review::check_review_day(*selection, day, &inputs.today)?;
            }
            Command::ReviewReading { .. } => {
                QueryKind::ReviewReading.check_scope(manifest, granted, inputs)?;
            }
            Command::OpenReviewEvent { selection, day, .. } => {
                QueryKind::ReviewEventDetail.check_scope(manifest, granted, inputs)?;
                crate::review::check_review_day(*selection, day, &inputs.today)?;
            }
            Command::OpenReviewBody { selection, target } => {
                QueryKind::ReviewBodyDetail.check_scope(manifest, granted, inputs)?;
                if let ReviewBodyTarget::WeightDay { day } = target {
                    crate::review::check_body_weight_day(*selection, day, &inputs.today)?;
                }
            }
            Command::OpenReviewFinance { selection, target } => {
                QueryKind::ReviewFinanceDetail.check_scope(manifest, granted, inputs)?;
                if let ReviewFinanceTarget::Transaction { day, .. }
                | ReviewFinanceTarget::SpendingDay { day } = target
                {
                    crate::review::check_review_day(*selection, day, &inputs.today)?;
                }
            }
            Command::OpenReviewDay { selection, day } => {
                QueryKind::ReviewSummary.check_scope(manifest, granted, inputs)?;
                crate::review::check_review_day(*selection, day, &inputs.today)?;
            }
            Command::RecordUtility { target } => {
                let (first, last) = record_range(manifest, inputs)?;
                if matches!(target, RecordUtility::ChooseTimelineDay { .. })
                    && !matches!(
                        inputs.scope,
                        Scope::Tab {
                            tab: crate::PageTab::Records
                        }
                    )
                    && !matches!(&inputs.scope, Scope::Feature { route, .. }
                        if manifest.entry_point(crate::EntryPointKind::RecordsDay) == Some(route.as_str()))
                {
                    return Err(
                        "timeline date selection requires the Records tab or day view".into(),
                    );
                }
                if let RecordUtility::NewEntryOn { day }
                | RecordUtility::ChooseDay { day, .. }
                | RecordUtility::ChooseTimelineDay { day, .. } = target
                {
                    let date = civil(day).ok_or("invalid record date")?;
                    if date < first || date > last {
                        return Err("date exceeds granted records dates".into());
                    }
                }
            }
            Command::RecordAction { record, .. } => {
                check_record_ref(manifest, inputs, record)?;
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Slot;
    #[test]
    fn integration_status_and_actions_require_declared_owner_grant_and_scope() {
        let manifest = Manifest::parse(
            r#"{
            "id":"health-provider","name":"Health provider","version":"1.0.0","api":"3",
            "slots":["extension-page","today-cards","review-sections","settings"],
            "permissions":["run-integration","write-health-observations"],
            "integration":{"origins":["https://service.example"],"credential":{"label":"Key","placeholder":"Your key","hint":"Owner API key"},"foreground":true,"tasks":["sync","backfill"],"health_observations":true}
        }"#,
        ).unwrap();
        let run = [Permission::RunIntegration];
        let write = [Permission::WriteHealthObservations];
        let inputs = Inputs {
            today: "2026-12-08".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let scoped = Inputs {
            scope: Scope::Review {
                from: "2026-12-05".into(),
                to: "2026-12-10".into(),
            },
            ..inputs.clone()
        };
        let status = Query::IntegrationStatus {};
        assert!(status.check_context(&manifest, &run, &scoped).is_ok());
        assert!(status.check_context(&manifest, &write, &scoped).is_err());
        for command in [
            Command::OpenIntegrationCredentials {},
            Command::StopIntegration {},
            Command::RunIntegration {
                task: "sync".into(),
                input: serde_json::json!({"from":"2026-12-05","to":"2026-12-08"}),
            },
        ] {
            assert!(command.check_context(&manifest, &run, &inputs).is_ok());
            assert!(command.check_context(&manifest, &run, &scoped).is_ok());
            assert!(command.check_context(&manifest, &write, &scoped).is_err());
        }
        for task in ["connect", "foreground", "unknown"] {
            let command = Command::RunIntegration {
                task: task.into(),
                input: serde_json::json!({}),
            };
            assert!(command.check_context(&manifest, &run, &inputs).is_err());
        }
        let oversized = Command::RunIntegration {
            task: "sync".into(),
            input: serde_json::json!({"text":"x".repeat(5000)}),
        };
        assert!(oversized.check_context(&manifest, &run, &inputs).is_err());
        let action = Effect::Command {
            command: Command::OpenIntegrationCredentials {},
        };
        assert!(
            action
                .check_context(&manifest, &run, &inputs, None)
                .is_err()
        );
    }

    fn parse_effect(
        json: &str,
        manifest: &Manifest,
        grants: &[Permission],
        _slot: Slot,
    ) -> Result<Effect, String> {
        let body: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let effect: Effect =
            serde_json::from_value(body["effect"].clone()).map_err(|e| e.to_string())?;
        effect.check_permission(manifest, grants)?;
        Ok(effect)
    }
    use serde_json::json;

    #[test]
    fn duplicate_native_page_commands_are_not_supported() {
        for retired in [
            json!({"type":"account-action","id":"资产:Cash","target":{"type":"native-detail"}}),
            json!({"type":"holding-action","id":"fund","target":{"type":"native-detail"}}),
            json!({"type":"asset-history-action","target":{"type":"native-detail","period":"all"}}),
            json!({"type":"valuation-action","target":{"type":"native-detail"}}),
            json!({"type":"open-native-asset-archive","kind":"archived-accounts"}),
            json!({"type":"open-native-snapshots"}),
        ] {
            assert!(serde_json::from_value::<Command>(retired).is_err());
        }
    }

    #[test]
    fn portfolio_quote_retry_and_missing_rate_require_accepted_current_action_and_grant() {
        let manifest = Manifest::parse(
            r#"{"id":"portfolio","name":"Portfolio","version":"1","api":"3","slots":["extension-page"],"page_tab":"assets","permissions":["read-portfolio"]}"#,
        )
        .unwrap();
        let action = Interaction::Action {
            id: "retry".into(),
            payload: None,
        };
        let effects = [
            Effect::Command {
                command: Command::RetryPortfolioQuotes {},
            },
            Effect::Command {
                command: Command::OpenMissingPortfolioRate {
                    currency: "HKD".into(),
                },
            },
        ];
        assert!(
            Command::OpenMissingPortfolioRate {
                currency: "CNY".into()
            }
            .check_permission(&manifest, &[Permission::ReadPortfolio])
            .is_err()
        );
        let grant = [Permission::ReadPortfolio];
        for (scope, allowed) in [
            (Scope::Page, true),
            (
                Scope::Tab {
                    tab: crate::PageTab::Assets,
                },
                true,
            ),
            (
                Scope::Tab {
                    tab: crate::PageTab::Today,
                },
                false,
            ),
            (Scope::Today, false),
        ] {
            let inputs = Inputs {
                scope,
                ..Default::default()
            };
            for effect in &effects {
                assert_eq!(
                    effect
                        .check_context(&manifest, &grant, &inputs, Some(&action))
                        .is_ok(),
                    allowed
                );
                assert!(
                    effect
                        .check_context(&manifest, &[], &inputs, Some(&action))
                        .is_err()
                );
                assert!(
                    effect
                        .check_context(&manifest, &grant, &inputs, None)
                        .is_err()
                );
            }
        }
    }

    fn manifest() -> Manifest {
        Manifest::parse(
            r#"{"id":"test","name":"Test","version":"1","api":"3","slots":["extension-page","review-sections","record-details"],"inputs":{"transactions_days":10},"permissions":["read-finance","propose-records"],"draft_kinds":["budget"]}"#,
        ).unwrap()
    }

    fn portfolio_query() -> Query {
        Query::Portfolio {
            accounts: PageRequest {
                offset: 0,
                limit: 16,
            },
            holdings: PageRequest {
                offset: 0,
                limit: 16,
            },
            debts: PageRequest {
                offset: 0,
                limit: 16,
            },
        }
    }

    fn portfolio_value(day: &str) -> Value {
        json!({
            "day":day,"currency":"CNY","net_minor":"0","assets_minor":"0","debt_minor":"0",
            "missing_currencies":[],"archived_account_count":0,"closed_holding_count":0,"quote_refresh":"idle","comparison":null,
            "accounts":{"offset":0,"limit":16,"total":0,"items":[]},
            "holdings":{"offset":0,"limit":16,"total":0,"items":[]},
            "debts":{"offset":0,"limit":16,"total":0,"items":[]},
            "cash_subtotal":{"minor":null,"missing_currencies":[]},
            "holdings_subtotal":{"minor":null,"missing_currencies":[]},
            "debt_subtotal":{"minor":null,"missing_currencies":[]},
            "has_values":false,
            "unrealized":{"minor":null,"unavailable_count":0},
            "allocation":{"total_minor":"0","debt_minor":"0","excluded_currencies":[],"negative_asset_accounts":0,"negative_balances":{},"by_type":[],"by_currency":[]}
        })
    }

    fn review() -> Inputs {
        Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Review {
                from: "2026-12-01".into(),
                to: "2026-12-05".into(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn private_query_and_transaction_use_only_declared_namespace_and_current_owner_action() {
        let mut manifest = manifest();
        let query = json!({"type":"query","id":"tasks","query":{
            "type":"private-rows","table":"tasks","index":"by-day","equals":{"day":"2026-12-06"},
            "page":{"offset":0,"limit":16},"descending":false
        }});
        assert!(
            parse_effect(
                &json!({"effect":query}).to_string(),
                &manifest,
                &[],
                Slot::ExtensionPage
            )
            .is_err()
        );
        manifest.slots.push(Slot::HoldingDetails);
        manifest.private_data = Some(
            serde_json::from_value(json!({
                "version":1,"tables":[{"name":"tasks","fields":[
                    {"name":"day","type":"day"},{"name":"done","type":"boolean"}
                ],"indexes":[{"name":"by-day","fields":["day"]}]}]
            }))
            .unwrap(),
        );
        assert!(manifest.check().is_ok());
        let parse = |effect: Value| {
            parse_effect(
                &json!({"effect":effect}).to_string(),
                &manifest,
                &[],
                Slot::ExtensionPage,
            )
        };
        let parsed = parse(query.clone()).unwrap();
        let mut inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        assert!(parsed.check_context(&manifest, &[], &inputs, None).is_ok());
        inputs.scope = Scope::Holding {
            id: "holding".into(),
        };
        assert!(inputs.scope.allowed_for(&manifest, Slot::HoldingDetails));
        assert!(parsed.check_context(&manifest, &[], &inputs, None).is_ok());
        inputs.scope = Scope::Page;
        let mut bad = query;
        bad["query"]["table"] = json!("foreign");
        assert!(parse(bad).is_err());
        let row = json!({"id":"task-id","values":{"day":"2026-12-06","done":false}});
        let result = Interaction::QueryResult {
            id: "tasks".into(),
            query: QueryKind::PrivateRows,
            value: json!({
                "table":"tasks","index":"by-day","equals":{"day":"2026-12-06"},"descending":false,
                "page":{"offset":0,"limit":16,"total":1,"items":[row]}
            }),
        };
        assert!(
            result
                .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                .is_ok()
        );
        let mut detail_inputs = inputs.clone();
        detail_inputs.scope = Scope::Holding {
            id: "holding".into(),
        };
        assert!(
            result
                .check(&manifest, &[], &detail_inputs, Slot::HoldingDetails)
                .is_ok()
        );
        let mut wrong = result.clone();
        let Interaction::QueryResult { value, .. } = &mut wrong else {
            panic!()
        };
        value["page"]["items"][0]["values"]["day"] = json!("2026-12-05");
        assert!(
            wrong
                .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                .is_err()
        );
        let command = json!({"type":"command","command":{"type":"private-transaction","operations":[
            {"type":"insert","table":"tasks","row":row}
        ]}});
        let command_effect = parse(command.clone()).unwrap();
        assert!(
            command_effect
                .check_context(&manifest, &[], &inputs, None)
                .is_err()
        );
        assert!(
            command_effect
                .check_context(&manifest, &[], &inputs, Some(&result))
                .is_err()
        );
        let owner = Interaction::Action {
            id: "insert".into(),
            payload: None,
        };
        assert!(
            command_effect
                .check_context(&manifest, &[], &inputs, Some(&owner))
                .is_ok()
        );
        assert!(
            command_effect
                .check_context(&manifest, &[], &detail_inputs, Some(&owner))
                .is_err()
        );
        let mut wrong = command;
        wrong["command"]["operations"][0]["row"]["values"]["unknown"] = json!(true);
        assert!(parse(wrong).is_err());
        assert!(manifest.private_data.take().is_some());
        assert!(
            result
                .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                .is_err()
        );
    }

    #[test]
    fn spending_queries_are_date_and_scope_bounded() {
        let manifest = manifest();
        let inputs = review();
        let query = |from: &str, to: &str| Effect::Query {
            id: "q".into(),
            query: Query::Spending {
                from: from.into(),
                to: to.into(),
            },
        };
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        for (from, to) in [
            ("2026-11-30", "2026-12-05"),
            ("2026-12-01", "2026-12-06"),
            ("2026-12-04", "2026-12-03"),
            ("2026-12-01", "2026-12-32"),
        ] {
            assert!(
                query(from, to)
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
        }
        let mut page = inputs.clone();
        page.scope = Scope::Page;
        assert!(
            query("2026-11-25", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &page, None)
                .is_err()
        );
        assert!(
            query("2026-11-26", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &page, None)
                .is_ok()
        );
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &[], &page, None)
                .is_err()
        );
        page.scope = Scope::Account { id: "cash".into() };
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &page, None)
                .is_err()
        );
    }

    #[test]
    fn record_proposals_are_bounded_declared_and_require_a_direct_current_action() {
        let manifest = manifest();
        let inputs = review();
        let action = Interaction::Action {
            id: "set".into(),
            payload: None,
        };
        let result = Interaction::QueryResult {
            id: "q".into(),
            query: QueryKind::Spending,
            value: json!({}),
        };
        let parse = |value: Value, granted: &[Permission]| {
            parse_effect(&value.to_string(), &manifest, granted, Slot::ReviewSections)
        };
        let output = |records: Value| json!({"effect":{"type":"command","command":{"type":"propose-records","records":records}}});
        let budget = json!({"kind":"budget","day":"2026-12-06","budget":{"monthly":"1.00"}});
        for records in [
            json!([]),
            json!([{}]),
            json!([{"kind":"unknown"}]),
            json!([{"kind":"weight"}]),
            json!([{"kind":null}]),
            json!([{"kind":"budget","data":"x".repeat(64 * 1024)}]),
            json!(vec![budget.clone(); 11]),
            json!({"kind":"budget"}),
        ] {
            assert!(parse(output(records), &manifest.permissions).is_err());
        }
        assert!(parse(output(json!([budget])), &[Permission::ReadFinance]).is_err());
        // The kernel validates declared kinds and size. Their owning domain
        // parser, not this wire layer, determines semantic validity of amounts.
        let effect = parse(output(json!([budget])), &manifest.permissions).unwrap();
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, Some(&result))
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, Some(&action))
                .is_ok()
        );

        let mut manifest = manifest.clone();
        manifest.draft_kinds.clear();
        assert!(manifest.check().is_err());
        manifest
            .draft_kinds
            .extend([DraftKind::Budget, DraftKind::Budget]);
        assert!(manifest.check().is_err());
        manifest.draft_kinds.pop();
        manifest
            .permissions
            .retain(|p| *p != Permission::ProposeRecords);
        assert!(manifest.check().is_err());
    }

    #[test]
    fn health_queries_and_results_respect_inclusive_window_and_declared_series() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadHealthSeries);
        manifest.inputs.health = Some(crate::HealthSpec {
            days: 40,
            series: vec![crate::HealthSeriesKind::Weight],
        });
        let query = |from: &str, to: &str| Effect::Query {
            id: "health".into(),
            query: Query::Health {
                from: from.into(),
                to: to.into(),
            },
        };
        let mut inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        assert_eq!(
            Query::Health {
                from: "2026-12-01".into(),
                to: "2026-12-06".into()
            }
            .kind(),
            QueryKind::Health
        );
        for (from, to) in [
            ("2026-10-27", "2026-10-28"),
            ("2026-11-05", "2026-12-06"), // 32 inclusive days
            ("2026-12-07", "2026-12-08"),
            ("2026-12-04", "2026-12-03"),
            ("2026-12-01", "2026-12-32"),
        ] {
            assert!(
                query(from, to)
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
        }
        assert!(
            query("2026-10-28", "2026-10-28")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        assert!(
            query("2026-11-06", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        assert!(
            query("2026-12-01", "2026-12-06")
                .check_context(&manifest, &[Permission::ReadFinance], &inputs, None)
                .is_err()
        );
        inputs.scope = review().scope;
        assert!(
            query("2026-12-01", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        let response = |series: Value| Interaction::QueryResult {
            id: "health".into(),
            query: QueryKind::Health,
            value: json!({"from":"2026-12-01","to":"2026-12-05","series":series}),
        };
        assert!(
            response(json!({"weight":[{"day":"2026-12-03","kg":72.0}]}))
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ReviewSections
                )
                .is_ok()
        );
        assert!(
            response(json!({}))
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ReviewSections
                )
                .is_ok()
        );
        for series in [
            json!({"weight":[{"day":"2026-12-06","kg":72.0}]}),
            json!({"weight":[{"day":"2026-12-03","kg":0}]}),
            json!({"nutrition":[]}),
        ] {
            assert!(
                response(series)
                    .check(
                        &manifest,
                        &manifest.permissions,
                        &inputs,
                        Slot::ReviewSections
                    )
                    .is_err()
            );
        }
        assert!(
            response(json!({"weight":[]}))
                .check(
                    &manifest,
                    &[Permission::ReadFinance],
                    &inputs,
                    Slot::ReviewSections
                )
                .is_err()
        );
        inputs.scope = Scope::Body {
            day: "2026-12-06".into(),
        };
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
    }

    #[test]
    fn feature_scope_keeps_page_read_grants_and_own_route_actions() {
        let mut manifest = manifest();
        manifest.routes = vec![
            serde_json::from_value(json!({
                "id":"detail","title":"Detail","params":{"day":"day"}
            }))
            .unwrap(),
        ];
        manifest
            .permissions
            .extend([Permission::ReadPortfolio, Permission::ReadHealthSeries]);
        manifest.inputs.health = Some(crate::HealthSpec {
            days: 7,
            series: vec![crate::HealthSeriesKind::Weight],
        });
        let params = [("day".into(), crate::RouteParam::Text("2026-12-06".into()))].into();
        let inputs = Inputs {
            scope: Scope::Feature {
                route: "detail".into(),
                params,
            },
            ..review()
        };
        assert!(inputs.scope.allowed_for(&manifest, Slot::ExtensionPage));
        assert!(inputs.scope.allows_health_series());
        assert!(!inputs.scope.allowed_for(&manifest, Slot::ReviewSections));
        for query in [
            Query::Health {
                from: "2026-12-01".into(),
                to: "2026-12-06".into(),
            },
            Query::Spending {
                from: "2026-12-01".into(),
                to: "2026-12-06".into(),
            },
            portfolio_query(),
        ] {
            let effect = Effect::Query {
                id: "query".into(),
                query,
            };
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_ok()
            );
            assert!(effect.check_context(&manifest, &[], &inputs, None).is_err());
        }

        let parse = |route: &str, params: Value| {
            parse_effect(
                &json!({"effect":{"type":"command","command":{
                    "type":"open-page","route":route,"params":params
                }}})
                .to_string(),
                &manifest,
                &[],
                Slot::ExtensionPage,
            )
        };
        assert!(parse("foreign", json!({"day":"2026-12-06"})).is_err());
        assert!(parse("detail", json!({})).is_err());
        assert!(parse("detail", json!({"day":"2026-12-32"})).is_err());
        let command = parse("detail", json!({"day":"2026-12-06"})).unwrap();
        let event = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let reply = Interaction::QueryResult {
            id: "query".into(),
            query: QueryKind::Portfolio,
            value: json!({}),
        };
        assert!(
            command
                .check_context(&manifest, &[], &inputs, Some(&event))
                .is_ok()
        );
        assert!(
            command
                .check_context(&manifest, &[], &inputs, Some(&reply))
                .is_err()
        );
        assert!(
            command
                .check_context(&manifest, &[], &inputs, None)
                .is_err()
        );
    }

    #[test]
    fn portfolio_query_and_response_need_current_scope_and_exact_grant() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadPortfolio);
        let effect = Effect::Query {
            id: "portfolio".into(),
            query: portfolio_query(),
        };
        assert_eq!(portfolio_query().kind(), QueryKind::Portfolio);
        let parse = |grant: &[Permission]| {
            parse_effect(
                &json!({"effect":effect}).to_string(),
                &manifest,
                grant,
                Slot::ExtensionPage,
            )
        };
        assert!(parse(&[Permission::ReadPortfolio]).is_ok());
        assert!(parse(&[Permission::ReadFinance]).is_err());
        let response = Interaction::QueryResult {
            id: "portfolio".into(),
            query: QueryKind::Portfolio,
            value: portfolio_value("2026-12-06"),
        };
        let mut inputs = review();
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        assert!(
            response
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ReviewSections
                )
                .is_err()
        );
        inputs.scope = Scope::Page;
        assert!(
            effect
                .check_context(&manifest, &[Permission::ReadPortfolio], &inputs, None)
                .is_ok()
        );
        assert!(
            response
                .check(
                    &manifest,
                    &[Permission::ReadPortfolio],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_ok()
        );
        // A generic finance grant must not authorize a current portfolio result.
        assert!(
            response
                .check(
                    &manifest,
                    &[Permission::ReadFinance],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
        inputs.scope = Scope::Holding { id: "one".into() };
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        inputs.scope = Scope::Tab {
            tab: crate::PageTab::Assets,
        };
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        assert!(
            response
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_ok()
        );
        // A grant absent from the manifest is never enough.
        manifest
            .permissions
            .retain(|grant| *grant != Permission::ReadPortfolio);
        assert!(
            response
                .check(
                    &manifest,
                    &[Permission::ReadPortfolio],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
    }

    #[test]
    fn portfolio_page_request_breaks_old_unit_shape_and_restricts_limit() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadPortfolio);
        let parse = |query: Value| {
            parse_effect(
                &json!({"effect":{"type":"query","id":"portfolio","query":query}}).to_string(),
                &manifest,
                &manifest.permissions,
                Slot::ExtensionPage,
            )
        };
        assert!(parse(json!({"type":"portfolio"})).is_err());
        for offset in [0, u32::MAX] {
            assert!(
                parse(
                    json!({"type":"portfolio","accounts":{"offset":offset,"limit":16},
                "holdings":{"offset":0,"limit":1},"debts":{"offset":0,"limit":1}})
                )
                .is_ok()
            );
        }
        for limit in [0, 17, 255] {
            assert!(
                parse(
                    json!({"type":"portfolio","accounts":{"offset":0,"limit":limit},
                "holdings":{"offset":0,"limit":1},"debts":{"offset":0,"limit":1}})
                )
                .is_err()
            );
            assert!(
                parse(json!({"type":"portfolio","accounts":{"offset":0,"limit":1},
                "holdings":{"offset":0,"limit":limit},"debts":{"offset":0,"limit":1}}))
                .is_err()
            );
            assert!(parse(json!({"type":"portfolio","accounts":{"offset":0,"limit":1},"holdings":{"offset":0,"limit":1},"debts":{"offset":0,"limit":limit}})).is_err());
        }
    }

    #[test]
    fn portfolio_history_authorization_is_independent_and_civil_date_bounded() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadPortfolioHistory);
        assert!(manifest.check().is_err());
        manifest.inputs.portfolio_history_days = Some(0);
        assert!(manifest.check().is_err());
        manifest.inputs.portfolio_history_days = Some(367);
        assert!(manifest.check().is_err());
        manifest.inputs.portfolio_history_days = Some(100);
        assert!(manifest.check().is_ok());
        let query = |from: &str, to: &str| Effect::Query {
            id: "history".into(),
            query: Query::PortfolioHistory {
                from: from.into(),
                to: to.into(),
            },
        };
        let mut inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        assert_eq!(
            Query::PortfolioHistory {
                from: "2026-12-06".into(),
                to: "2026-12-06".into()
            }
            .kind(),
            QueryKind::PortfolioHistory
        );
        // 100 inclusive authorized days end on 2026-12-06. A request may use the full
        // granted window, not just the old 90-day request cap.
        assert!(
            query("2026-08-29", "2026-08-29")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        for (from, to) in [
            ("2026-08-28", "2026-08-28"),
            ("2026-12-07", "2026-12-07"),
            ("2026-12-06", "2026-12-05"),
            ("2026-12-1", "2026-12-06"),
        ] {
            assert!(
                query(from, to)
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
        }
        assert!(
            query("2026-08-29", "2026-12-06")
                .check_context(
                    &manifest,
                    &[Permission::ReadPortfolioHistory],
                    &inputs,
                    None
                )
                .is_ok()
        );
        manifest.inputs.portfolio_history_days = Some(366);
        assert!(
            query("2025-12-06", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        assert!(
            query("2025-12-05", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        assert!(
            query("2026-12-06", "2026-12-06")
                .check_context(&manifest, &[Permission::ReadPortfolio], &inputs, None)
                .is_err()
        );
        inputs.scope = review().scope;
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        assert!(
            query("2026-11-30", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        assert!(
            query("2026-12-01", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        let result = |day: &str| Interaction::QueryResult {
            id: "history".into(),
            query: QueryKind::PortfolioHistory,
            value: json!({"from":day,"to":day,"currency":"CNY","basis":"estimated",
                "points":[{"day":day,"net_minor":null,"missing_currencies":[],"status":"unavailable"}]}),
        };
        assert!(
            result("2026-12-04")
                .check(
                    &manifest,
                    &[Permission::ReadPortfolioHistory],
                    &inputs,
                    Slot::ReviewSections
                )
                .is_ok()
        );
        assert!(
            result("2026-12-06")
                .check(
                    &manifest,
                    &[Permission::ReadPortfolioHistory],
                    &inputs,
                    Slot::ReviewSections
                )
                .is_err()
        );
        assert!(
            result("2026-12-04")
                .check(
                    &manifest,
                    &[Permission::ReadPortfolio],
                    &inputs,
                    Slot::ReviewSections
                )
                .is_err()
        );
        inputs.scope = Scope::Holding {
            id: "holding".into(),
        };
        assert!(
            query("2026-12-04", "2026-12-04")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        manifest
            .permissions
            .retain(|p| *p != Permission::ReadPortfolioHistory);
        assert!(manifest.check().is_err());
    }

    #[test]
    fn native_asset_tools_are_closed_enum_and_require_owner_action_and_portfolio_grant() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadPortfolio);
        let inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        let parse = |tool: &str, granted: &[Permission]| {
            parse_effect(
            &json!({"effect":{"type":"command","command":{"type":"open-asset-tool","tool":tool}}}).to_string(),
            &manifest,granted,Slot::ExtensionPage,
        )
        };
        for tool in [
            "statement-import",
            "archived-accounts",
            "closed-holdings",
            "prices-and-rates",
            "asset-history",
            "asset-history-all",
            "asset-snapshots",
        ] {
            let effect = parse(tool, &manifest.permissions).unwrap();
            assert!(parse(tool, &[Permission::ReadPortfolioHistory]).is_err());
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
            assert!(
                effect
                    .check_context(
                        &manifest,
                        &manifest.permissions,
                        &inputs,
                        Some(&Interaction::Action {
                            id: "open".into(),
                            payload: None
                        })
                    )
                    .is_ok()
            );
        }
        assert!(parse("settings", &manifest.permissions).is_err());
        assert!(parse("route:assistant", &manifest.permissions).is_err());
    }

    #[test]
    fn record_query_and_response_are_bounded_by_grant_kinds_window_and_review_scope() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadRecords);
        assert!(manifest.check().is_err());
        manifest.inputs.records = Some(crate::RecordReadSpec {
            day_index: false,
            days: 3660,
            kinds: vec![RecordType::Weight, RecordType::Garmin],
        });
        assert!(manifest.check().is_ok());
        let grant = [Permission::ReadRecords];
        let inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        let query =
            |from: &str, to: &str, kinds: Vec<RecordType>, search: Option<String>| Effect::Query {
                id: "records".into(),
                query: Query::Records {
                    from: from.into(),
                    to: to.into(),
                    kinds,
                    search,
                    weights_only: false,
                    page: PageRequest {
                        offset: 0,
                        limit: 16,
                    },
                },
            };
        let selected = vec![RecordType::Weight];
        let within_history = query("2016-11-29", "2026-12-06", selected.clone(), None);
        assert!(
            within_history
                .check_context(&manifest, &grant, &inputs, None)
                .is_ok()
        );
        assert!(
            query("2016-11-28", "2026-12-06", selected.clone(), None)
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
        let mut narrower = manifest.clone();
        narrower.inputs.records.as_mut().unwrap().days = 366;
        assert!(
            within_history
                .check_context(&narrower, &grant, &inputs, None)
                .is_err()
        );
        assert!(
            query("2025-12-06", "2026-12-06", selected.clone(), None)
                .check_context(&narrower, &grant, &inputs, None)
                .is_ok()
        );
        assert!(
            query("2026-12-06", "2026-12-07", selected.clone(), None)
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
        assert!(
            query(
                "2026-12-06",
                "2026-12-06",
                selected.clone(),
                Some("字".repeat(120))
            )
            .check_context(&manifest, &grant, &inputs, None)
            .is_ok()
        );
        for search in ["字".repeat(121), "line\nbreak".into()] {
            assert!(
                query("2026-12-06", "2026-12-06", selected.clone(), Some(search))
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_err()
            );
        }
        for kinds in [
            vec![],
            vec![RecordType::Meal],
            vec![RecordType::Weight, RecordType::Weight],
        ] {
            assert!(
                query("2026-12-06", "2026-12-06", kinds, None)
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_err()
            );
        }
        assert!(
            query("2026-12-06", "2026-12-06", selected.clone(), None)
                .check_context(&manifest, &[Permission::ReadHealthSeries], &inputs, None)
                .is_err()
        );

        let mut inputs = review();
        assert!(
            query("2026-12-01", "2026-12-05", selected.clone(), None)
                .check_context(&manifest, &grant, &inputs, None)
                .is_ok()
        );
        assert!(
            query("2026-11-30", "2026-12-05", selected.clone(), None)
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
        assert!(
            query("2026-12-01", "2026-12-06", selected.clone(), None)
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
        let row = |day: &str| {
            json!({"record":{"kind":"weight","id":day,"day":day},"time":null,
            "title":"Weight","summary":{"type":"weight","kg":72.0},"actions":["open"]})
        };
        let result =
            |from: &str, to: &str, kinds: &[RecordType], record: Value| Interaction::QueryResult {
                id: "records".into(),
                query: QueryKind::Records,
                value: json!({"from":from,"to":to,"kinds":kinds,
                "page":{"offset":0,"limit":16,"total":1,"items":[record]}}),
            };
        let history_inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        let history_result = result("2016-11-29", "2026-12-06", &selected, row("2016-11-29"));
        assert!(
            history_result
                .check(&manifest, &grant, &history_inputs, Slot::ExtensionPage)
                .is_ok()
        );
        assert!(
            history_result
                .check(&narrower, &grant, &history_inputs, Slot::ExtensionPage)
                .is_err()
        );
        assert!(
            result("2016-11-28", "2026-12-06", &selected, row("2016-11-29"))
                .check(&manifest, &grant, &history_inputs, Slot::ExtensionPage)
                .is_err()
        );
        let allowed = result("2026-12-01", "2026-12-05", &selected, row("2026-12-03"));
        assert!(
            allowed
                .check(&manifest, &grant, &inputs, Slot::ReviewSections)
                .is_ok()
        );
        assert!(
            allowed
                .check(&manifest, &[], &inputs, Slot::ReviewSections)
                .is_err()
        );
        assert!(
            result("2026-12-01", "2026-12-06", &selected, row("2026-12-06"))
                .check(&manifest, &grant, &inputs, Slot::ReviewSections)
                .is_err()
        );
        assert!(
            result("2026-12-01", "2026-12-05", &selected, row("2026-12-06"))
                .check(&manifest, &grant, &inputs, Slot::ReviewSections)
                .is_err()
        );
        assert!(
            result(
                "2026-12-01",
                "2026-12-05",
                &[RecordType::Meal],
                row("2026-12-03")
            )
            .check(&manifest, &grant, &inputs, Slot::ReviewSections)
            .is_err()
        );
        let single = |day: &str| Interaction::QueryResult {
            id: "record".into(),
            query: QueryKind::Record,
            value: row(day),
        };
        assert!(
            single("2026-12-03")
                .check(&manifest, &grant, &inputs, Slot::ReviewSections)
                .is_ok()
        );
        assert!(
            single("2026-12-06")
                .check(&manifest, &grant, &inputs, Slot::ReviewSections)
                .is_err()
        );
        inputs.scope = Scope::Holding {
            id: "holding".into(),
        };
        assert!(
            single("2026-12-03")
                .check(&manifest, &grant, &inputs, Slot::HoldingDetails)
                .is_err()
        );
        manifest
            .permissions
            .retain(|p| *p != Permission::ReadRecords);
        assert!(manifest.check().is_err());
    }

    #[test]
    fn record_action_requires_read_grant_direct_owner_action_and_exact_available_kind_scope() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadRecords);
        manifest.inputs.records = Some(crate::RecordReadSpec {
            day_index: false,
            days: 7,
            kinds: vec![
                RecordType::Weight,
                RecordType::Garmin,
                RecordType::Draft,
                RecordType::Event,
            ],
        });
        let grant = [Permission::ReadRecords];
        let inputs = review();
        let action = Interaction::Action {
            id: "row".into(),
            payload: None,
        };
        let parse = |record: Value, action: &str, granted: &[Permission]| {
            parse_effect(
            &json!({"effect":{"type":"command","command":{"type":"record-action","record":record,"action":action}}}).to_string(),
            &manifest,granted,Slot::ReviewSections,
        )
        };
        let weight = json!({"kind":"weight","id":"2026-12-04","day":"2026-12-04"});
        let allowed = parse(weight.clone(), "edit", &grant).unwrap();
        assert!(
            allowed
                .check_context(&manifest, &grant, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            allowed
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
        assert!(
            allowed
                .check_context(&manifest, &[], &inputs, Some(&action))
                .is_err()
        );
        assert!(parse(weight.clone(), "review", &grant).is_err());
        assert!(parse(weight.clone(), "discard", &grant).is_err());
        let draft = json!({"kind":"draft","id":"draft-1","day":"2026-12-04"});
        let discard = parse(draft.clone(), "discard", &grant).unwrap();
        assert!(
            discard
                .check_context(&manifest, &grant, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            discard
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
        assert!(parse(draft, "discard", &[]).is_err());
        assert!(parse(weight.clone(), "delete", &[]).is_err());
        let tomorrow = parse(
            json!({"kind":"weight","id":"2026-12-06","day":"2026-12-06"}),
            "open",
            &grant,
        )
        .unwrap();
        assert!(
            tomorrow
                .check_context(&manifest, &grant, &inputs, Some(&action))
                .is_err()
        );
        for (record, verb) in [
            (
                json!({"kind":"garmin","id":"2026-12-04","day":"2026-12-04"}),
                "delete",
            ),
            (
                json!({"kind":"event","id":"1234567890abcdef1234567890abcdef","day":"2026-12-04"}),
                "edit",
            ),
            (
                json!({"kind":"draft","id":"draft-1","day":"2026-12-04"}),
                "open",
            ),
            (
                json!({"kind":"transaction","id":"txn-1","day":"2026-12-04"}),
                "open",
            ),
            (
                json!({"kind":"weight","id":"wrong","day":"2026-12-04"}),
                "open",
            ),
        ] {
            assert!(parse(record, verb, &grant).is_err());
        }
    }

    #[test]
    fn portfolio_navigation_commands_need_read_portfolio_and_current_owner_action() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadPortfolio);
        let inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let response = Interaction::QueryResult {
            id: "portfolio".into(),
            query: QueryKind::Portfolio,
            value: json!({}),
        };
        for kind in ["open-account", "open-holding"] {
            let parse = |id: &str, grants: &[Permission], storage: Option<Value>| {
                let mut output =
                    json!({"effect":{"type":"command","command":{"type":kind,"id":id}}});
                if let Some(storage) = storage {
                    output["storage"] = storage;
                }
                parse_effect(&output.to_string(), &manifest, grants, Slot::ExtensionPage)
            };
            for invalid in [
                "",
                " cash",
                "cash ",
                "cash
",
                &"x".repeat(181),
            ] {
                assert!(parse(invalid, &manifest.permissions, None).is_err());
            }
            assert!(parse("资产:银行卡", &[Permission::ReadFinance], None).is_err());
            let effect = parse("资产:银行卡", &manifest.permissions, None).unwrap();
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, Some(&action))
                    .is_ok()
            );
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, Some(&response))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
        }
    }
}
