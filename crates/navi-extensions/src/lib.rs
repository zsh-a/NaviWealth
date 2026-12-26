//! Native NSH extension manifests and typed domain capability contracts.

mod account_detail;
mod actions;
mod agent_context;
mod asset_history;
mod ble;
mod cash_flow;
mod effects;
pub mod examples;
mod file_task;
mod foreground;
mod health;
mod holding_detail;
pub mod importer;
mod integration;
mod io;
mod manifest;
mod model_task;
mod package;
mod portfolio;
mod private_data;
mod record_query;
mod records;
mod review;
mod service;
mod slot;
mod snapshot;
mod source_task;
mod today;
mod valuation;

pub use account_detail::{
    AccountAction, AccountActivity, AccountBalancePoint, AccountCheck, AccountCheckCorrection,
    AccountDetailResult, AccountOpening, AccountPayment, AccountPlan,
};
pub use actions::{
    ControlValue, EnrichmentInput, EnrichmentOutput, EnrichmentSuggestion, HookInput, HookOutput,
    HookSuggestion, MAX_HOOK_BATCH_BYTES, MAX_HOOK_BATCHES, StorageChange, StoredHookBatch,
    ToolOutput, ToolSpec, valid_hook_receipt,
};
pub use agent_context::{AgentContext, AgentContextKind, MAX_AGENT_CONTEXTS, MAX_AGENT_MEMBER_ID};
pub use asset_history::{
    AssetArchiveKind, AssetArchiveResult, AssetArchiveRow, AssetHistoryAction,
    AssetHistoryBreakdownResult, AssetHistoryDetail, AssetHistoryGap, AssetHistoryPeriod,
    AssetHistoryResult, AssetRange, DailyProfit, HistorySource, InvestmentPerformance,
    asset_history_cursor, asset_history_params,
};
pub use ble::{BleProfile, BleSpec, MAX_BLE_PAYLOAD_BYTES, valid_ble_uuid};
pub use cash_flow::{
    CashAccount, CashEvent, CashEventKind, CashFlowResult, CashPlan, CashPoint, CashProvider,
    CashPublication, CashRiskResult, FixedKind,
};
pub use effects::{
    AssetQuestion, AssetTool, Command, HealthResult, HoldingMetric, HoldingOrder, Query, QueryKind,
    SpendingCategory, SpendingResult, WatchTarget,
};
pub use file_task::{FileTask, MAX_FILE_TASKS, MAX_TEXT_FILE_BYTES, TextFile};
pub use foreground::{
    ClosedPeriod, ConfirmedRecordKind, ForegroundEvent, ForegroundEventKind,
    ForegroundEventPayload, ForegroundOutput, ForegroundPage, ForegroundSuggestion, HoldingChange,
    MAX_FOREGROUND_SUGGESTIONS,
};
pub use health::{
    BodyDay, HealthInput, HealthRecordKind, HealthRecordSpec, HealthSeriesKind, HealthSpec,
    MealFoodInput, NutritionDay, RecordInput, WearableDayInput, WeightDay,
};
pub use holding_detail::{
    HoldingAction, HoldingBinding, HoldingDetailResult, HoldingMark, HoldingPeriod,
    HoldingPricePoint, HoldingQuoteObservation, HoldingTrade, MAX_HOLDING_DETAIL_RESULT_BYTES,
    MAX_HOLDING_MARKS, RecordTrade,
};
pub use importer::{
    ImportFile, ImportIssue, ImportIssueCode, ImportKind, ImportReport, ImportRow, ImportSource,
    ImporterSpec,
};
pub use integration::{
    IntegrationAccept, IntegrationAuth, IntegrationCoverage, IntegrationCredential,
    IntegrationMethod, IntegrationPatch, IntegrationProgress, IntegrationRequest,
    IntegrationResponse, IntegrationSpec, IntegrationStatus, IntegrationTaskInput,
    IntegrationTaskResult, MAX_INTEGRATION_HISTORY_DAYS, MAX_INTEGRATION_INPUT_BYTES,
    MAX_INTEGRATION_OBSERVATIONS, MAX_INTEGRATION_RESPONSE_BYTES, MAX_INTEGRATION_STATE_BYTES,
};
pub use io::{
    EventInput, Fact, FactUnit, HoldingInput, Inputs, MAX_SAFE_INTEGER, MAX_STORAGE, Scope,
    SharedInput, SharedKind, Suggestion, Txn,
};
pub use manifest::{
    API_VERSION, Dependency, DisplayMetadata, DraftKind, EntryPointKind, ExtensionIcon, InputSpec,
    Manifest, ManifestError, PageEntry, PageTab, Permission, RouteParam, RouteParamKind, RouteSpec,
    ToolbarAction, check_dependency_graph, valid_extension_id,
};
pub use model_task::{
    MAX_MODEL_FIELDS, MAX_MODEL_OBJECT_BYTES, MAX_MODEL_TASKS, ModelField, ModelTask,
};
pub use package::{
    MAX_PACKAGE_BYTES, ModuleSource, Package, build_package, newer, package_version,
};
pub use portfolio::{
    AllocationGroup, AssetDirectoryResult, AssetDirectoryRow, AssetFilter, AssetIssue, AssetKind,
    MAX_PORTFOLIO_RESULT_BYTES, MAX_PORTFOLIO_WATCHLIST, Page, PageRequest, PortfolioAccount,
    PortfolioAllocationSlice, PortfolioAllocationSummary, PortfolioClose, PortfolioComparison,
    PortfolioDimension, PortfolioGain, PortfolioHistoryPoint, PortfolioHistoryResult,
    PortfolioHolding, PortfolioLiquidity, PortfolioMetrics, PortfolioQuoteRefresh, PortfolioResult,
    PortfolioSubtotal, RepaymentSummary,
};
pub use private_data::{
    MAX_PRIVATE_BYTES, MAX_PRIVATE_OPERATIONS, MAX_PRIVATE_ROW_BYTES, MAX_PRIVATE_ROWS,
    PrivateDatabase, PrivateField, PrivateFieldType, PrivateIndex, PrivateMigration,
    PrivateMigrationStep, PrivateOperation, PrivateRow, PrivateRowsResult, PrivateSchema,
    PrivateTable,
};
pub use record_query::{
    CONFIRMED_RECORD_KINDS, MAX_CALENDAR_DAYS, MAX_RECORDS_RESULT_BYTES, PendingDraftsResult,
    ReceiptAction, RecordAction, RecordCalendar, RecordChoiceField, RecordChoicesResult,
    RecordDateSpan, RecordDay, RecordDaySpending, RecordDaysResult, RecordFocus, RecordIndex,
    RecordMoneyFilter, RecordOrigin, RecordPosting, RecordReadSpec, RecordRef, RecordRow,
    RecordSummary, RecordType, RecordUtility, RecordWearableStatus, RecordsResult,
};
pub use records::{
    EventReviewSpec, EventValue, OwnerKind, RecordKind, StoredEvent, ValueSpec, is_owner_kind_id,
};
pub use review::{
    MAX_REVIEW_RESULT_BYTES, ReviewBodyDetail, ReviewBodyTarget, ReviewCashBucket, ReviewCashFlow,
    ReviewCategory, ReviewContributions, ReviewCurrency, ReviewDay, ReviewDining, ReviewDiningDay,
    ReviewDiningGroup, ReviewDiningPeriod, ReviewDriver, ReviewDrivers, ReviewEvent,
    ReviewEventDetail, ReviewEventDetailValue, ReviewEventKindRow, ReviewEventQuery,
    ReviewEventRecord, ReviewEventRef, ReviewEvents, ReviewFatReading, ReviewFinance,
    ReviewFinanceDetail, ReviewFinanceDetailKind, ReviewFinanceDetailStatus, ReviewFinanceRow,
    ReviewFinanceTarget, ReviewFlow, ReviewFlowDay, ReviewHealth, ReviewHealthStats, ReviewMix,
    ReviewNetWorth, ReviewNote, ReviewNotes, ReviewNutrition, ReviewPeriod, ReviewReadingDetail,
    ReviewReadingFollowUp, ReviewReadingRow, ReviewReadingStatus, ReviewReadingTarget,
    ReviewReadingTextRole, ReviewRecovery, ReviewRecoveryCounts, ReviewSection,
    ReviewSelectedSpending, ReviewSelection, ReviewSleepAssociation, ReviewSpan, ReviewSpec,
    ReviewSpendingType, ReviewSummary, ReviewSyncProgress, ReviewWearableDetail,
    ReviewWearableFailure, ReviewWearableSync, ReviewWeightPoint, ReviewWeightReading,
    ReviewWeightTrend, review_note_text,
};
pub use service::{
    MAX_SERVICE_FIELDS, MAX_SERVICE_OBJECT_BYTES, MAX_SERVICES, ServiceCall, ServiceCallResult,
    ServiceSource, ServiceSourceData, ServiceSpec,
};
pub use slot::Slot;
pub use snapshot::{
    SnapshotBalance, SnapshotDelta, SnapshotDetailResult, SnapshotDiffResult, SnapshotField,
    SnapshotGap, SnapshotHistoryResult, SnapshotHolding, SnapshotPoint, SnapshotRate,
    SnapshotSummary,
};
pub use source_task::{
    MAX_SOURCE_HITS, MAX_SOURCE_RESULT_BYTES, MAX_SOURCE_TASKS, SearchHit, SourceInput, SourceKind,
    SourceResult, SourceTask,
};
pub use today::{
    TodayAction, TodayBody, TodayBudget, TodayMeal, TodayNutrition, TodaySummary, TodayWearable,
};
pub use valuation::{
    HistoricalRateGap, HistoricalRatesResult, MAX_PRICE_BARS, MAX_VALUATION_RATES_RESULT_BYTES,
    MAX_VALUATION_SERIES_RESULT_BYTES, PriceBucket, PriceMode, ValuationAction, ValuationAffected,
    ValuationBar, ValuationChange, ValuationChangesResult, ValuationCloseKey,
    ValuationCloseVersionsResult, ValuationInstrument, ValuationRateCurrent, ValuationRatePoint,
    ValuationRateStatus, ValuationRatesResult, ValuationSample, ValuationSeriesResult,
    historical_rate_params, historical_rate_scope,
};
