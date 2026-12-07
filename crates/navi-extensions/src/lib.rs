//! NaviWealth app extensions.
//!
//! An extension is a pure function over a snapshot: the app builds [`Inputs`] containing only
//! what the extension's grants allow, the runtime's `Host` runs the extension's script on its own thread
//! in a sandbox with time, memory and stack limits, and the result comes back as typed
//! [`Outputs`] (views, facts, persistent storage and transient page state) that the app applies. Extensions never
//! receive a handle to app data and never write business data.

mod account_detail;
mod actions;
mod asset_history;
mod effects;
#[cfg(feature = "runtime")]
mod engine;
#[cfg(feature = "runtime")]
mod error;
pub mod examples;
mod file_task;
mod foreground;
mod health;
mod holding_detail;
#[cfg(feature = "runtime")]
mod host;
pub mod importer;
mod io;
mod manifest;
mod model_task;
mod package;
mod portfolio;
mod private_data;
mod record_query;
mod records;
#[cfg(feature = "runtime")]
mod reply;
mod review;
mod service;
mod snapshot;
mod source_task;
mod today;
mod valuation;
mod view;

pub use account_detail::{
    AccountAction, AccountActivity, AccountBalancePoint, AccountCheck, AccountCheckCorrection,
    AccountDetailResult, AccountOpening,
};
pub use actions::{
    EnrichmentCase, EnrichmentInput, EnrichmentOutput, EnrichmentSuggestion, HookCase, HookInput,
    HookOutput, HookSuggestion, MAX_HOOK_BATCH_BYTES, MAX_HOOK_BATCHES, StorageChange,
    StoredHookBatch, ToolCase, ToolOutput, ToolSpec, valid_hook_receipt,
};
pub use asset_history::{
    AssetArchiveKind, AssetArchiveResult, AssetArchiveRow, AssetHistoryAction,
    AssetHistoryBreakdownResult, AssetHistoryDetail, AssetHistoryGap, AssetHistoryPeriod,
    AssetHistoryResult, asset_history_params,
};
pub use effects::{AssetTool, Command, Effect, Interaction, Query, QueryKind};
#[cfg(feature = "runtime")]
pub use engine::Limits;
#[cfg(feature = "runtime")]
pub use error::ExtError;
pub use file_task::{FileTask, MAX_FILE_TASKS, MAX_TEXT_FILE_BYTES, TextFile};
pub use foreground::{
    ClosedPeriod, ConfirmedRecordKind, EventCase, ForegroundEvent, ForegroundEventKind,
    ForegroundEventPayload, ForegroundOutput, ForegroundPage, ForegroundSuggestion, HoldingChange,
    MAX_EVENT_CONTRACTS, MAX_FOREGROUND_SUGGESTIONS,
};
pub use health::{
    BodyDay, GarminDayInput, HealthInput, HealthRecordKind, HealthRecordSpec, HealthSeriesKind,
    HealthSpec, MealFoodInput, NutritionDay, RecordInput, WeightDay,
};
pub use holding_detail::{
    HoldingAction, HoldingBinding, HoldingDetailResult, HoldingPeriod, HoldingPricePoint,
    HoldingQuoteObservation, HoldingTrade, MAX_HOLDING_DETAIL_RESULT_BYTES,
};
#[cfg(feature = "runtime")]
pub use host::{Activation, CheckedPackage, Host};
pub use importer::{
    ImportCase, ImportFile, ImportIssue, ImportIssueCode, ImportKind, ImportReport, ImportRow,
    ImporterSpec,
};
pub use io::{
    EventInput, Fact, FactUnit, HoldingInput, Inputs, MAX_STATE, MAX_STORAGE, Outputs, Scope,
    SharedInput, SharedKind, SlotView, Suggestion, Txn,
};
pub use manifest::{
    API_VERSION, Dependency, DraftKind, EntryPointKind, InputSpec, Manifest, ManifestError,
    PageEntry, PageTab, Permission, RouteParam, RouteParamKind, RouteSpec, check_dependency_graph,
    valid_extension_id,
};
pub use model_task::{
    MAX_MODEL_FIELDS, MAX_MODEL_OBJECT_BYTES, MAX_MODEL_TASKS, ModelField, ModelTask,
};
pub use package::{
    Contract, MAX_PACKAGE_BYTES, NATIVE_PACKAGE_FORMAT, PACKAGE_FORMAT, Package, ViewCase,
};
pub use portfolio::{
    MAX_PORTFOLIO_RESULT_BYTES, Page, PageRequest, PortfolioAccount, PortfolioAllocationMember,
    PortfolioAllocationResult, PortfolioAllocationSlice, PortfolioAllocationSummary,
    PortfolioComparison, PortfolioDimension, PortfolioGain, PortfolioHistoryPoint,
    PortfolioHistoryResult, PortfolioHolding, PortfolioQuoteRefresh, PortfolioResult,
    PortfolioSubtotal,
};
pub use private_data::{
    MAX_PRIVATE_BYTES, MAX_PRIVATE_OPERATIONS, MAX_PRIVATE_ROW_BYTES, MAX_PRIVATE_ROWS,
    PrivateDatabase, PrivateField, PrivateFieldType, PrivateIndex, PrivateMigration,
    PrivateMigrationStep, PrivateOperation, PrivateRow, PrivateRowsResult, PrivateSchema,
    PrivateTable,
};
pub use record_query::{
    CONFIRMED_RECORD_KINDS, MAX_RECORDS_RESULT_BYTES, PendingDraftsResult, RecordAction,
    RecordDateSpan, RecordDay, RecordDaySpending, RecordDaysResult, RecordGarminStatus,
    RecordIndex, RecordOrigin, RecordPosting, RecordReadSpec, RecordRef, RecordRow, RecordSummary,
    RecordType, RecordUtility, RecordsResult,
};
pub use records::{
    EventReviewSpec, EventValue, OwnerKind, RecordKind, StoredEvent, ValueSpec, is_owner_kind_id,
};
#[cfg(feature = "runtime")]
pub use reply::Reply;
pub use review::{
    MAX_REVIEW_RESULT_BYTES, ReviewArea, ReviewBodyDetail, ReviewBodyTarget, ReviewCashBucket,
    ReviewCashFlow, ReviewCategory, ReviewContributions, ReviewCurrency, ReviewDay, ReviewEvent,
    ReviewEventDetail, ReviewEventDetailValue, ReviewEventKindRow, ReviewEventQuery,
    ReviewEventRecord, ReviewEventRef, ReviewEvents, ReviewFatReading, ReviewFinance,
    ReviewFinanceDetail, ReviewFinanceDetailKind, ReviewFinanceDetailStatus, ReviewFinanceRow,
    ReviewFinanceTarget, ReviewFlow, ReviewGarminDetail, ReviewGarminFailure, ReviewGarminSync,
    ReviewHealth, ReviewHealthStats, ReviewNetWorth, ReviewNote, ReviewNotes, ReviewNutrition,
    ReviewPeriod, ReviewReadingDetail, ReviewReadingFollowUp, ReviewReadingRow,
    ReviewReadingStatus, ReviewReadingTarget, ReviewReadingTextRole, ReviewRecovery,
    ReviewRecoveryCounts, ReviewSection, ReviewSelection, ReviewSleepAssociation, ReviewSpan,
    ReviewSpec, ReviewSummary, ReviewSyncProgress, ReviewWeightPoint, ReviewWeightReading,
    ReviewWeightTrend, review_note_text,
};
pub use service::{
    MAX_SERVICE_CONTRACTS, MAX_SERVICE_FIELDS, MAX_SERVICE_OBJECT_BYTES, MAX_SERVICES, ServiceCall,
    ServiceCallResult, ServiceCase, ServiceSource, ServiceSourceData, ServiceSpec,
};
pub use snapshot::{
    SnapshotBalance, SnapshotDetailResult, SnapshotGap, SnapshotHistoryResult, SnapshotHolding,
    SnapshotPoint, SnapshotRate, SnapshotSummary,
};
pub use source_task::{
    MAX_SOURCE_HITS, MAX_SOURCE_RESULT_BYTES, MAX_SOURCE_TASKS, SearchHit, SourceInput, SourceKind,
    SourceResult, SourceTask,
};
pub use today::{TodayAction, TodayBody, TodayGarmin, TodayNutrition, TodaySummary};
pub use valuation::{
    HistoricalRateGap, HistoricalRatesResult, MAX_VALUATION_RATES_RESULT_BYTES, ValuationAction,
    ValuationAffected, ValuationBar, ValuationChange, ValuationChangesResult, ValuationCloseGroup,
    ValuationCloseKey, ValuationCloseVersionsResult, ValuationClosesResult, ValuationRateCurrent,
    ValuationRatePoint, ValuationRateStatus, ValuationRatesResult, historical_rate_params,
    historical_rate_scope,
};
pub use view::{
    ActionIcon, ActionVariant, BarItem, CalendarDayAction, Control, ControlBinding, ControlOption,
    ControlSpec, ControlValue, FigureScale, FlowLink, FlowNode, Item, ProgressMarker,
    SegmentAction, Slot, SparkPoint, SparkReference, ToolbarAction, View,
};
