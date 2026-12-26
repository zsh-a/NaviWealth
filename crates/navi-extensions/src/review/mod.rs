//! Bounded native Review projections, including separately declared finance
//! details. No arbitrary ledger, meal or event queries are exposed.

mod events;
mod finance;
mod health;
pub(crate) use events::valid_review_event_id;
use std::collections::BTreeSet;

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};

use crate::{
    EventValue, Manifest, Page, PageRequest, PageTab, RecordKind, Scope, ValueSpec,
    io::{civil, exact_integer, required_nullable},
    portfolio::valid_portfolio_id,
};

/// Finance, health, events and notes plus 31 bounded dining days and
/// two sets of group statistics. No unbounded lists of individual meals.
pub const MAX_REVIEW_RESULT_BYTES: usize = 176 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewPeriod {
    Week,
    Month,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ReviewCurrency {
    #[default]
    Cny,
    Hkd,
    Usd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewSection {
    Finance,
    Health,
    Events,
    Notes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSpec {
    pub max_back: u16,
    pub sections: Vec<ReviewSection>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finance_details: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub health_details: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub event_details: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub event_associations: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reading_details: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSelection {
    pub period: ReviewPeriod,
    pub back: u16,
    pub currency: ReviewCurrency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSpan {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewFinanceDetailKind {
    SpendingCategories,
    IncomeCategories,
    Investment,
    Openings,
    Adjustments,
    IncomeRecords,
    SpendingRecords,
    /// All expense postings in the selected currency, optionally one exact category.
    SelectedSpendingRecords,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewFinanceDetailStatus {
    Complete,
    NoRecords,
    MissingRates,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewFinanceDetail {
    pub selection: ReviewSelection,
    pub current: ReviewSpan,
    pub previous: ReviewSpan,
    pub previous_full: ReviewSpan,
    pub kind: ReviewFinanceDetailKind,
    pub status: ReviewFinanceDetailStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_spending: Option<ReviewSelectedSpending>,
    pub page: Page<ReviewFinanceRow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewSpendingType {
    Routine,
    Fixed,
    OneOff,
    Refund,
}

/// The full filtered list's total, not merely the returned page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSelectedSpending {
    pub category: Option<String>,
    pub name: Option<String>,
    pub total_minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewFinanceRow {
    Category {
        account: String,
        name: String,
        current_minor: String,
        previous_minor: String,
        current_present: bool,
        previous_present: bool,
    },
    Holding {
        #[serde(deserialize_with = "required_nullable")]
        id: Option<String>,
        name: String,
        minor: String,
    },
    Transaction {
        id: String,
        day: String,
        title: String,
        minor: String,
        currency: ReviewCurrency,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spending_type: Option<ReviewSpendingType>,
        #[serde(default)]
        new_merchant: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewFinanceTarget {
    SpendingDay {
        day: String,
    },
    Budget,
    Trend,
    ExchangeRate {
        currency: ReviewCurrency,
    },
    Holding {
        id: String,
    },
    Transaction {
        kind: ReviewFinanceDetailKind,
        id: String,
        day: String,
        currency: ReviewCurrency,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEventRef {
    pub owner: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewEventQuery {
    Kinds {
        page: PageRequest,
    },
    Records {
        event: ReviewEventRef,
        #[serde(deserialize_with = "required_nullable")]
        day: Option<String>,
        page: PageRequest,
    },
    SleepAssociation {
        event: ReviewEventRef,
    },
}

/// The ordinary 64 KiB query limit covers every page: even a conservative
/// maximum kind page (16 rows, 31 daily strings, maximal labels) is 34,702
/// compact JSON bytes; record pages and associations are smaller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEventDetail {
    pub selection: ReviewSelection,
    pub current: ReviewSpan,
    pub previous: ReviewSpan,
    pub previous_full: ReviewSpan,
    pub detail: ReviewEventDetailValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewEventDetailValue {
    Kinds {
        page: Page<ReviewEventKindRow>,
    },
    Records {
        event: ReviewEventRef,
        #[serde(deserialize_with = "required_nullable")]
        day: Option<String>,
        owner_name: String,
        name: String,
        value: ValueSpec,
        page: Page<ReviewEventRecord>,
    },
    SleepAssociation {
        event: ReviewEventRef,
        owner_name: String,
        name: String,
        observation: ReviewSleepAssociation,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEventKindRow {
    pub event: ReviewEvent,
    pub value: ValueSpec,
    pub pinned: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEventRecord {
    pub id: String,
    pub day: String,
    pub time: String,
    pub owner_name: String,
    pub name: String,
    pub value: EventValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewSleepAssociation {
    Complete {
        logged_days: u32,
        other_days: u32,
        logged_minutes: u32,
        other_minutes: u32,
    },
    Insufficient {
        logged_days: u32,
        other_days: u32,
    },
}

/// The largest legal Reading page is under the usual 64 KiB query bound:
/// a conservative 16 maximal fact rows plus model label/header encode in
/// 61,297 bytes (four-byte Unicode, bounded non-control display strings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewReadingDetail {
    pub selection: ReviewSelection,
    pub current: ReviewSpan,
    pub previous: ReviewSpan,
    pub previous_full: ReviewSpan,
    pub status: ReviewReadingStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewReadingStatus {
    Empty,
    InProgress,
    Preparing,
    Idle,
    Running,
    Failed {
        title: String,
        detail: String,
        code: String,
        setup: bool,
    },
    Done {
        by: String,
        generated_on: String,
        stale: bool,
        page: Page<ReviewReadingRow>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewReadingTextRole {
    Body,
    Highlight,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewReadingFollowUp {
    Highlight,
    Question,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewReadingRow {
    Text {
        role: ReviewReadingTextRole,
        text: String,
    },
    Fact {
        id: String,
        label: String,
        value: String,
    },
    FollowUp {
        kind: ReviewReadingFollowUp,
        index: u8,
        question: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewReadingTarget {
    Generate,
    Stop,
    Fact {
        id: String,
    },
    FollowUp {
        kind: ReviewReadingFollowUp,
        index: u8,
    },
    Ask {
        question: String,
    },
    ModelSettings,
}

/// Body detail fits the ordinary 64 KiB query-result bound. Even a
/// conservative maximal compact encoding is at most 50,509 bytes (90
/// weight and fat rows, 4-byte labels and overestimated float widths).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewBodyDetail {
    pub selection: ReviewSelection,
    pub current: ReviewSpan,
    pub previous: ReviewSpan,
    pub previous_full: ReviewSpan,
    pub days: u8,
    pub health: ReviewHealth,
    pub trend: ReviewWeightTrend,
    pub garmin: ReviewWearableDetail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewWeightTrend {
    pub from: String,
    pub to: String,
    #[serde(deserialize_with = "required_nullable")]
    pub latest: Option<ReviewWeightReading>,
    #[serde(deserialize_with = "required_nullable")]
    pub goal_kg: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub change_kg: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub goal_delta_kg: Option<f64>,
    pub points: Vec<ReviewWeightPoint>,
    pub fat: Vec<ReviewFatReading>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewWeightReading {
    pub day: String,
    pub kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewWeightPoint {
    pub day: String,
    #[serde(deserialize_with = "required_nullable")]
    pub kg: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub trend_kg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewFatReading {
    pub day: String,
    pub algorithm: u8,
    pub label: String,
    pub percent: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewWearableDetail {
    pub previous_covered: bool,
    pub sync_supported: bool,
    pub state: ReviewWearableSync,
    pub current_counts: ReviewRecoveryCounts,
    pub previous_counts: ReviewRecoveryCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewWearableSync {
    Idle,
    Syncing {
        #[serde(deserialize_with = "required_nullable")]
        progress: Option<ReviewSyncProgress>,
    },
    Failed {
        reason: ReviewWearableFailure,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSyncProgress {
    pub completed: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewWearableFailure {
    KeyRejected,
    RateLimited,
    Network,
    Unreadable,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewRecoveryCounts {
    pub sleep_seconds: u32,
    pub sleep_score: u32,
    pub resting_hr: u32,
    pub hrv_ms: u32,
    pub body_battery_high: u32,
    pub steps: u32,
    pub stress_avg: u32,
    pub burned_kcal: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewBodyTarget {
    CalorieGoal,
    BodyProfile,
    WeightDay { day: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSummary {
    /// Only when both detailed finance and health projections are authorized.
    #[serde(deserialize_with = "required_nullable")]
    pub dining: Option<ReviewDining>,
    pub selection: ReviewSelection,
    pub current: ReviewSpan,
    pub previous: ReviewSpan,
    pub previous_full: ReviewSpan,
    #[serde(deserialize_with = "required_nullable")]
    pub finance: Option<ReviewFinance>,
    #[serde(deserialize_with = "required_nullable")]
    pub health: Option<ReviewHealth>,
    #[serde(deserialize_with = "required_nullable")]
    pub events: Option<ReviewEvents>,
    #[serde(deserialize_with = "required_nullable")]
    pub notes: Option<ReviewNotes>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewFinance {
    pub spending: ReviewFlow,
    pub drivers: ReviewDrivers,
    /// Recorded spending of each day of the current span, oldest first.
    pub spending_daily: Vec<ReviewFlowDay>,
    pub income: ReviewFlow,
    #[serde(deserialize_with = "required_nullable")]
    pub budget_minor: Option<String>,
    pub net_worth: ReviewNetWorth,
    #[serde(deserialize_with = "required_nullable")]
    pub cash_flow: Option<ReviewCashFlow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewMix {
    pub purchases: u32,
    pub routine_minor: String,
    pub fixed_minor: String,
    pub one_off_minor: String,
    pub refunds_minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDriver {
    pub account: String,
    pub name: String,
    pub current: ReviewMix,
    pub previous: ReviewMix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDrivers {
    pub current: ReviewMix,
    pub previous: ReviewMix,
    pub new_merchants: u32,
    pub new_merchant_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub leading: Option<ReviewDriver>,
}

/// One day's exact recorded flow in the selected currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewFlowDay {
    pub day: String,
    /// Null means no spending record. "0" can be a purchase offset by a refund.
    #[serde(deserialize_with = "required_nullable")]
    pub minor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewFlow {
    pub current_minor: String,
    pub current_records: u32,
    pub previous_minor: String,
    pub previous_records: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub change_label: Option<String>,
    pub category_count: u32,
    pub categories: Vec<ReviewCategory>,
    /// Largest positive difference across all categories observed in both periods.
    pub largest_increase: Option<ReviewCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewCategory {
    pub current_present: bool,
    pub previous_present: bool,
    pub name: String,
    pub account: String,
    pub current_minor: String,
    pub previous_minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewCashFlow {
    Empty,
    Unavailable,
    Complete {
        total_minor: String,
        source_minor: String,
        buys_minor: String,
        kept_minor: String,
        drawn_minor: String,
        source_count: u32,
        use_count: u32,
        sources: Vec<ReviewCashBucket>,
        uses: Vec<ReviewCashBucket>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewCashBucket {
    pub label: String,
    pub minor: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ReviewNetWorth {
    NoRecords,
    Unavailable,
    MissingRates {
        currencies: Vec<ReviewCurrency>,
    },
    Complete {
        start_minor: String,
        end_minor: String,
        change_minor: String,
        #[serde(deserialize_with = "required_nullable")]
        change_label: Option<String>,
        contributions: Box<ReviewContributions>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewContributions {
    pub income_minor: String,
    pub spending_minor: String,
    pub investment_minor: String,
    pub openings_minor: String,
    pub adjustments_minor: String,
    pub exchange_minor: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewHealth {
    pub current: ReviewHealthStats,
    pub previous: ReviewHealthStats,
    pub daily: Vec<ReviewDay>,
    pub garmin_connected: bool,
    pub garmin_covered: bool,
    #[serde(deserialize_with = "required_nullable")]
    pub goal_kcal: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDining {
    /// Unlinked meals with an available same-currency purchase to review.
    pub pending_meals: u32,
    pub current: ReviewDiningPeriod,
    pub previous: ReviewDiningPeriod,
    pub days: Vec<ReviewDiningDay>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDiningPeriod {
    pub logged_meals: u32,
    pub all: ReviewDiningGroup,
    pub weekdays: ReviewDiningGroup,
    pub weekends: ReviewDiningGroup,
    pub delivery: ReviewDiningGroup,
    pub slots: [ReviewDiningGroup; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDiningGroup {
    pub meals: u32,
    pub minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub mean_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub mean_kcal: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub mean_protein_g: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDiningDay {
    pub day: String,
    pub linked: ReviewDiningGroup,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewHealthStats {
    pub three_meal_days: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub logged_average: Option<ReviewNutrition>,
    pub logged_days: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub three_meal_average: Option<ReviewNutrition>,
    pub weight_days: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub weight_change_kg: Option<f64>,
    pub recovery: ReviewRecovery,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewNutrition {
    pub kcal: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewRecovery {
    pub measured_days: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub sleep_seconds: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub sleep_score: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub resting_hr: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub hrv_ms: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub body_battery_high: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub steps: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub stress_avg: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub burned_kcal: Option<f64>,
    pub burned_days: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDay {
    pub three_meals: bool,
    pub day: String,
    #[serde(deserialize_with = "required_nullable")]
    pub kcal: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub weight_kg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEvents {
    pub total: u32,
    pub items: Vec<ReviewEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEvent {
    pub owner: String,
    pub owner_name: String,
    pub name: String,
    pub kind: String,
    pub unit: String,
    pub current: String,
    pub previous: String,
    pub daily: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewNotes {
    pub items: Vec<ReviewNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewNote {
    pub day: String,
    pub text: String,
}

impl ReviewSpec {
    pub fn check(&self) -> Result<(), String> {
        if self.max_back > 120
            || self.sections.is_empty()
            || self
                .sections
                .iter()
                .enumerate()
                .any(|(i, section)| self.sections[..i].contains(section))
        {
            return Err("review spec needs distinct sections and max_back 0–120".into());
        }
        if self.finance_details {
            self.check_finance_details()?;
        }
        if self.health_details {
            self.check_health_details()?;
        }
        if self.event_details {
            self.check_event_details()?;
        }
        if self.event_associations {
            self.check_event_associations()?;
        }
        if self.reading_details {
            self.check_reading_details()?;
        }
        Ok(())
    }

    pub fn check_finance_details(&self) -> Result<(), String> {
        if !self.finance_details || !self.sections.contains(&ReviewSection::Finance) {
            return Err(
                "Review finance details require explicit declaration and Finance section".into(),
            );
        }
        Ok(())
    }

    pub fn check_health_details(&self) -> Result<(), String> {
        if !self.health_details || !self.sections.contains(&ReviewSection::Health) {
            return Err(
                "Review body details require explicit declaration and Health section".into(),
            );
        }
        Ok(())
    }

    pub fn check_event_details(&self) -> Result<(), String> {
        if !self.event_details || !self.sections.contains(&ReviewSection::Events) {
            return Err(
                "Review event details require explicit declaration and Events section".into(),
            );
        }
        Ok(())
    }

    pub fn check_event_associations(&self) -> Result<(), String> {
        self.check_event_details()?;
        if !self.event_associations || !self.sections.contains(&ReviewSection::Health) {
            return Err(
                "Review event associations require explicit declaration and Health section".into(),
            );
        }
        Ok(())
    }

    pub fn check_reading_details(&self) -> Result<(), String> {
        if !self.reading_details
            || ![
                ReviewSection::Finance,
                ReviewSection::Health,
                ReviewSection::Events,
            ]
            .into_iter()
            .all(|section| self.sections.contains(&section))
        {
            return Err("Review reading details require explicit declaration and Finance, Health and Events sections".into());
        }
        Ok(())
    }

    pub fn check_selection(&self, selection: &ReviewSelection) -> Result<(), String> {
        if selection.back > self.max_back {
            return Err("review selection exceeds declared history".into());
        }
        Ok(())
    }

    pub fn check_section(&self, section: ReviewSection) -> Result<(), String> {
        if !self.sections.contains(&section) {
            return Err("review area is outside declared sections".into());
        }
        Ok(())
    }
}

pub(crate) fn review_scope(scope: &Scope) -> bool {
    matches!(
        scope,
        Scope::Tab {
            tab: PageTab::Review
        } | Scope::Page
            | Scope::Feature { .. }
    )
}

impl ReviewSpan {
    fn dates(&self) -> Result<(Date, Date), String> {
        let from = civil(&self.from).ok_or("invalid Review start")?;
        let to = civil(&self.to).ok_or("invalid Review end")?;
        if from > to {
            return Err("reversed Review range".into());
        }
        Ok((from, to))
    }
}

fn day_shift(day: Date, days: i64) -> Result<Date, String> {
    day.checked_add(Span::new().days(days))
        .map_err(|e| e.to_string())
}

fn span_days(from: Date, to: Date) -> u32 {
    (to - from).get_days() as u32 + 1
}

fn period_bounds(
    selection: ReviewSelection,
    today: Date,
    week_start: i8,
) -> Result<(Date, Date, Date), String> {
    let back = i64::from(selection.back);
    match selection.period {
        ReviewPeriod::Week => {
            if !matches!(week_start, 0 | 6) {
                return Err("Review week must start Monday or Sunday".into());
            }
            let offset = (i64::from(today.weekday().to_monday_zero_offset()) + 7
                - i64::from(week_start))
                % 7;
            let first = day_shift(today, -offset - back * 7)?;
            Ok((first, day_shift(first, 6)?, day_shift(first, -7)?))
        }
        ReviewPeriod::Month => {
            let first = today
                .first_of_month()
                .checked_sub(Span::new().months(back))
                .map_err(|e| e.to_string())?;
            let previous = first
                .checked_sub(Span::new().months(1))
                .map_err(|e| e.to_string())?;
            Ok((first, first.last_of_month(), previous))
        }
    }
}

pub(crate) fn check_review_day(
    selection: ReviewSelection,
    day: &str,
    today: &str,
) -> Result<(), String> {
    let day = civil(day).ok_or("invalid Review day")?;
    let today = civil(today).ok_or("invalid Review origin day")?;
    // The app owns the exact locale. The kernel accepts either supported
    // calendar convention, and never dates after today.
    for week_start in [0, 6] {
        let (first, last, _) = period_bounds(selection, today, week_start)?;
        if (first..=last.min(today)).contains(&day) {
            return Ok(());
        }
    }
    Err("Review day outside selected period".into())
}

pub(crate) fn check_body_weight_day(
    selection: ReviewSelection,
    day: &str,
    today: &str,
) -> Result<(), String> {
    let day = civil(day).ok_or("invalid body weight day")?;
    let today = civil(today).ok_or("invalid Review origin day")?;
    for week_start in [0, 6] {
        let (_, last, _) = period_bounds(selection, today, week_start)?;
        let end = last.min(today);
        if (day_shift(end, -89)?..=end).contains(&day) {
            return Ok(());
        }
    }
    Err("weight day is outside the trailing Review 90-day range".into())
}

pub(crate) fn check_body_days(days: u8) -> Result<(), String> {
    if !matches!(days, 30 | 90) {
        return Err("Review body detail requires 30 or 90 days".into());
    }
    Ok(())
}

pub(crate) fn valid_review_category(account: &str) -> bool {
    bounded_text(account, 256, false)
}

/// Check calendar windows without knowing the owner's week-start preference.
/// Either locale convention is accepted, but all three spans must agree.
fn check_spans(
    selection: ReviewSelection,
    current: &ReviewSpan,
    previous: &ReviewSpan,
    previous_full: &ReviewSpan,
    today: Date,
) -> Result<(Date, Date, u32), String> {
    let current = current.dates()?;
    let previous = previous.dates()?;
    let previous_full = previous_full.dates()?;
    let (first, last, previous_first) = period_bounds(
        selection,
        today,
        current.0.weekday().to_monday_zero_offset(),
    )?;
    let previous_last = day_shift(first, -1)?;
    let end = last.min(today);
    let comparable_end = if selection.back != 0 {
        previous_last
    } else {
        day_shift(previous_first, i64::from((end - first).get_days()))?.min(previous_last)
    };
    if current != (first, end)
        || previous_full != (previous_first, previous_last)
        || previous != (previous_first, comparable_end)
    {
        return Err(
            "Review spans disagree with selected calendar period or comparable dates".into(),
        );
    }
    Ok((first, end, span_days(previous_first, previous_last)))
}

fn amount(value: &str) -> Result<i128, String> {
    if !exact_integer(value) {
        return Err("Review amount must be canonical native minor units".into());
    }
    Ok(i128::from(value.parse::<i64>().expect("checked exact i64")))
}

/// Native period flow sums accumulate in i128 to preserve exact totals
/// across many independently valid i64 postings.
fn flow_amount(value: &str) -> Result<i128, String> {
    value
        .parse::<i128>()
        .ok()
        .filter(|amount| amount.to_string() == value)
        .ok_or_else(|| "Review flow amount must be canonical signed i128 minor units".into())
}

fn bounded_text(text: &str, max: usize, allow_empty: bool) -> bool {
    (allow_empty || !text.trim().is_empty())
        && text.chars().count() <= max
        && !text.chars().any(char::is_control)
}

/// A nonblank note prefix selects the native note workflow. A bare prefix
/// is still an ordinary question, exactly as in the native Reading page.
pub fn review_note_text(question: &str) -> Option<&str> {
    ["记一下：", "记一下:", "记下：", "Note:", "note:"]
        .iter()
        .find_map(|prefix| question.trim().strip_prefix(prefix))
        .map(str::trim)
        .filter(|note| !note.is_empty())
}

fn reading_text(text: &str, max: usize) -> bool {
    text.chars().count() <= max
        && !text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
}

fn reading_fact_id(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= 128 && !id.chars().any(char::is_control)
}

impl ReviewReadingDetail {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_reading_details()?;
        spec.check_selection(&self.selection)?;
        check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        if !matches!(self.status, ReviewReadingStatus::Empty)
            && (self.selection.back == 0) != matches!(self.status, ReviewReadingStatus::InProgress)
        {
            return Err("Review reading does not match period completion".into());
        }
        match &self.status {
            ReviewReadingStatus::Failed {
                title,
                detail,
                code,
                ..
            } => {
                if !reading_text(title, 160)
                    || !reading_text(detail, 800)
                    || !reading_text(code, 80)
                {
                    return Err(
                        "Review reading failure text exceeds bounded display contract".into(),
                    );
                }
            }
            ReviewReadingStatus::Done {
                by,
                generated_on,
                page,
                ..
            } => {
                if !reading_text(by, 200) || civil(generated_on).is_none() {
                    return Err("invalid Review reading model label or date".into());
                }
                page.check()?;
                let mut follow_ups = std::collections::HashSet::new();
                for row in &page.items {
                    let valid = match row {
                        ReviewReadingRow::Text { text, .. } => {
                            !text.is_empty() && reading_text(text, 160)
                        }
                        ReviewReadingRow::Fact { id, label, value } => {
                            reading_fact_id(id)
                                && reading_text(label, 400)
                                && reading_text(value, 400)
                        }
                        ReviewReadingRow::FollowUp {
                            kind,
                            index,
                            question,
                        } => {
                            *index < 3
                                && reading_text(question, 400)
                                && !question.trim().is_empty()
                                && follow_ups.insert((*kind, *index))
                        }
                    };
                    if !valid {
                        return Err("invalid Review reading row".into());
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl ReviewReadingTarget {
    pub(crate) fn check(
        &self,
        spec: &ReviewSpec,
        selection: ReviewSelection,
    ) -> Result<(), String> {
        spec.check_reading_details()?;
        if selection.back == 0 && !matches!(self, Self::Ask { .. } | Self::ModelSettings) {
            return Err("a Review reading requires a completed period".into());
        }
        match self {
            Self::Fact { id } if !reading_fact_id(id) => {
                Err("invalid Review reading fact identity".into())
            }
            Self::FollowUp { index, .. } if *index >= 3 => {
                Err("invalid Review reading follow-up index".into())
            }
            Self::Ask { question } => {
                if question.is_empty()
                    || question.trim() != question
                    || !reading_text(question, 400)
                {
                    return Err("Review question must be trimmed nonempty bounded text".into());
                }
                if review_note_text(question).is_some() {
                    spec.check_section(ReviewSection::Notes)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl ReviewNotes {
    fn check(&self, from: Date, to: Date) -> Result<(), String> {
        if self.items.len() > span_days(from, to) as usize {
            return Err("Review notes exceed selected dates".into());
        }
        for (index, note) in self.items.iter().enumerate() {
            let day = civil(&note.day).ok_or("invalid Review note day")?;
            if !(from..=to).contains(&day)
                || note.text.trim().is_empty()
                || note.text.chars().count() > 280
                || note.text.contains(['\n', '\r'])
                || self.items[..index].iter().any(|old| old.day == note.day)
            {
                return Err("invalid, duplicated or out-of-period Review note".into());
            }
        }
        Ok(())
    }
}

impl ReviewSummary {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        if !serde_json::to_vec(self).is_ok_and(|bytes| bytes.len() <= MAX_REVIEW_RESULT_BYTES) {
            return Err("Review summary exceeds 176 KiB".into());
        }
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_selection(&self.selection)?;
        let (from, to, _) = check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        for (section, present) in [
            (ReviewSection::Finance, self.finance.is_some()),
            (ReviewSection::Health, self.health.is_some()),
            (ReviewSection::Events, self.events.is_some()),
            (ReviewSection::Notes, self.notes.is_some()),
        ] {
            if spec.sections.contains(&section) != present {
                return Err(
                    "Review summary sections must exactly match the declared projection".into(),
                );
            }
        }
        if let Some(dining) = &self.dining {
            if self.finance.is_none()
                || self.health.is_none()
                || !spec.health_details
                || !spec.finance_details
            {
                return Err("Review dining requires both detail grants".into());
            }
            dining.check(from, to)?;
        }
        if let Some(finance) = &self.finance {
            finance.check(self.selection)?;
        }
        if let Some(health) = &self.health {
            let (start, end) = self.previous.dates()?;
            health.check(from, to, span_days(start, end))?;
        }
        if let Some(events) = &self.events {
            events.check(span_days(from, to))?;
        }
        if let Some(notes) = &self.notes {
            notes.check(from, to)?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests;
