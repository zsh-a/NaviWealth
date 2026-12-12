//! Bounded native Review projections, including separately declared finance
//! details. No arbitrary ledger, meal or event queries are exposed.

use std::collections::BTreeSet;

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};

use crate::{
    EventValue, Manifest, Page, PageRequest, PageTab, RecordKind, Scope, ValueSpec,
    io::{civil, exact_integer, required_nullable},
    portfolio::valid_portfolio_id,
};

/// Maximum compact JSON for a complete native Review. The conservative
/// schema-wide bound is 156,909 bytes: finance 50,902, health 4,439,
/// events 48,222, notes 53,083, plus header and delimiters. This includes
/// four-byte Unicode labels, six-byte escaped note controls, maximal exact
/// amounts/counts and an overestimate for floats and invalid combinations.
pub const MAX_REVIEW_RESULT_BYTES: usize = 160 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewPeriod {
    Week,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ReviewCurrency {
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
/// 61,255 bytes (four-byte Unicode, bounded non-control display strings).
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
    /// Recorded spending of each day of the current span, oldest first.
    pub spending_daily: Vec<ReviewFlowDay>,
    pub income: ReviewFlow,
    #[serde(deserialize_with = "required_nullable")]
    pub budget_minor: Option<String>,
    pub net_worth: ReviewNetWorth,
    #[serde(deserialize_with = "required_nullable")]
    pub cash_flow: Option<ReviewCashFlow>,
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
    pub category_count: u32,
    pub categories: Vec<ReviewCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewCategory {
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
        contributions: ReviewContributions,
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
pub struct ReviewHealthStats {
    pub logged_days: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub average: Option<ReviewNutrition>,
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
    let comparable_end = if end == last {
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

impl ReviewFinanceDetailKind {
    fn is_category(self) -> bool {
        matches!(self, Self::SpendingCategories | Self::IncomeCategories)
    }

    fn is_native_flow_records(self) -> bool {
        matches!(
            self,
            Self::IncomeRecords | Self::SpendingRecords | Self::SelectedSpendingRecords
        )
    }

    pub(crate) fn check_category(self, category: Option<&str>) -> Result<(), String> {
        if category.is_some_and(|value| {
            self != Self::SelectedSpendingRecords || !valid_review_category(value)
        }) {
            return Err("invalid selected spending category".into());
        }
        Ok(())
    }

    fn is_transaction(self) -> bool {
        self.is_native_flow_records() || matches!(self, Self::Openings | Self::Adjustments)
    }

    fn check_transaction(
        self,
        id: &str,
        day: &str,
        currency: ReviewCurrency,
    ) -> Result<(), String> {
        if !self.is_transaction()
            || !valid_portfolio_id(id)
            || civil(day).is_none()
            || (!self.is_native_flow_records() && currency != ReviewCurrency::Cny)
        {
            return Err("invalid native Review transaction identity, kind or currency".into());
        }
        Ok(())
    }
}

impl ReviewFinanceDetail {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_finance_details()?;
        spec.check_selection(&self.selection)?;
        let (from, to, _) = check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        self.page.check()?;
        match &self.selected_spending {
            Some(spending) if self.kind == ReviewFinanceDetailKind::SelectedSpendingRecords => {
                self.kind.check_category(spending.category.as_deref())?;
                if spending.name.is_some() != spending.category.is_some()
                    || spending
                        .name
                        .as_ref()
                        .is_some_and(|name| !bounded_text(name, 160, false))
                {
                    return Err("invalid selected spending name".into());
                }
                flow_amount(&spending.total_minor)?;
            }
            None if self.kind != ReviewFinanceDetailKind::SelectedSpendingRecords => {}
            _ => return Err("selected spending metadata disagrees with detail kind".into()),
        }
        if self.status != ReviewFinanceDetailStatus::Complete {
            if self.kind.is_category() || self.kind.is_native_flow_records() || self.page.total != 0
            {
                return Err("Review finance detail status disagrees with its kind or page".into());
            }
            return Ok(());
        }
        let mut category_ids = BTreeSet::new();
        let mut holding_ids = BTreeSet::new();
        let mut transaction_ids = Vec::new();
        let mut selected_total: i128 = 0;
        for row in &self.page.items {
            match row {
                ReviewFinanceRow::Category {
                    account,
                    name,
                    current_minor,
                    previous_minor,
                    current_present,
                    previous_present,
                } if self.kind.is_category() => {
                    let current = flow_amount(current_minor)?;
                    let previous = flow_amount(previous_minor)?;
                    if !valid_review_category(account)
                        || !bounded_text(name, 160, false)
                        || !category_ids.insert(account)
                        || (!current_present && !previous_present)
                        || (!current_present && current != 0)
                        || (!previous_present && previous != 0)
                    {
                        return Err("invalid or duplicate Review finance category".into());
                    }
                }
                ReviewFinanceRow::Holding { id, name, minor }
                    if self.kind == ReviewFinanceDetailKind::Investment =>
                {
                    if !bounded_text(name, 160, false)
                        || id
                            .as_ref()
                            .is_some_and(|id| !valid_portfolio_id(id) || !holding_ids.insert(id))
                    {
                        return Err("invalid or duplicate Review finance holding".into());
                    }
                    if amount(minor)? == 0 {
                        return Err("Review finance holding contribution must be nonzero".into());
                    }
                }
                ReviewFinanceRow::Transaction {
                    id,
                    day,
                    title,
                    minor,
                    currency,
                } if self.kind.is_transaction() => {
                    self.kind.check_transaction(id, day, *currency)?;
                    if !bounded_text(title, 160, false)
                        || !civil(day).is_some_and(|day| (from..=to).contains(&day))
                        || transaction_ids.contains(&(id, *currency))
                    {
                        return Err("invalid or duplicate Review finance transaction".into());
                    }
                    transaction_ids.push((id, *currency));
                    let minor = if self.kind.is_native_flow_records() {
                        flow_amount(minor)?
                    } else {
                        amount(minor)?
                    };
                    if self.kind == ReviewFinanceDetailKind::SelectedSpendingRecords {
                        if *currency != self.selection.currency {
                            return Err("selected spending must use the selected currency".into());
                        }
                        selected_total = selected_total
                            .checked_add(minor)
                            .ok_or("selected spending total overflow")?;
                    } else if minor == 0 {
                        return Err("Review finance transaction amount must be nonzero".into());
                    }
                }
                _ => return Err("Review finance row does not match its declared kind".into()),
            }
        }
        // A complete page must agree exactly with the declared list total.
        if let Some(spending) = &self.selected_spending
            && self.page.offset == 0
            && self.page.items.len() == self.page.total as usize
            && flow_amount(&spending.total_minor)? != selected_total
        {
            return Err("selected spending total disagrees with its rows".into());
        }
        Ok(())
    }
}

impl ReviewFinanceTarget {
    pub(crate) fn check(&self, selection: ReviewSelection) -> Result<(), String> {
        match self {
            Self::SpendingDay { day } if civil(day).is_none() => Err("invalid spending day".into()),
            Self::Budget
                if selection.period != ReviewPeriod::Month
                    || selection.currency != ReviewCurrency::Cny =>
            {
                Err("Review budget needs monthly CNY selection".into())
            }
            Self::ExchangeRate {
                currency: ReviewCurrency::Cny,
            } => Err("CNY has no foreign exchange rate".into()),
            Self::Holding { id } if !valid_portfolio_id(id) => {
                Err("invalid native holding identity".into())
            }
            Self::Transaction {
                kind,
                id,
                day,
                currency,
            } => {
                kind.check_transaction(id, day, *currency)?;
                if *kind == ReviewFinanceDetailKind::SelectedSpendingRecords
                    && *currency != selection.currency
                {
                    return Err("selected spending transaction currency mismatch".into());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl ReviewFlow {
    fn check(&self) -> Result<(), String> {
        flow_amount(&self.current_minor)?;
        flow_amount(&self.previous_minor)?;
        if self.categories.len() != self.category_count.min(12) as usize {
            return Err(
                "Review categories must contain the bounded projection of their count".into(),
            );
        }
        for (index, category) in self.categories.iter().enumerate() {
            if !bounded_text(&category.name, 160, false)
                || !valid_review_category(&category.account)
                || self.categories[..index]
                    .iter()
                    .any(|old| old.account == category.account)
            {
                return Err("invalid Review category label".into());
            }
            flow_amount(&category.current_minor)?;
            flow_amount(&category.previous_minor)?;
        }
        Ok(())
    }
}

impl ReviewNetWorth {
    fn check(&self) -> Result<(), String> {
        match self {
            Self::NoRecords | Self::Unavailable => {}
            Self::MissingRates { currencies } => {
                if currencies.is_empty()
                    || currencies.contains(&ReviewCurrency::Cny)
                    || currencies
                        .iter()
                        .enumerate()
                        .any(|(i, currency)| currencies[..i].contains(currency))
                {
                    return Err("missing Review rates require distinct currencies".into());
                }
            }
            Self::Complete {
                start_minor,
                end_minor,
                change_minor,
                contributions,
            } => {
                let change = amount(change_minor)?;
                if amount(end_minor)? - amount(start_minor)? != change {
                    return Err("Review net worth change does not equal end minus start".into());
                }
                let parts = [
                    &contributions.income_minor,
                    &contributions.spending_minor,
                    &contributions.investment_minor,
                    &contributions.openings_minor,
                    &contributions.adjustments_minor,
                    &contributions.exchange_minor,
                ];
                let sum = parts
                    .into_iter()
                    .map(|part| amount(part))
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .sum::<i128>();
                if sum != change {
                    return Err("Review net worth contributions do not sum to change".into());
                }
            }
        }
        Ok(())
    }
}

impl ReviewCashFlow {
    fn check(&self) -> Result<(), String> {
        let Self::Complete {
            total_minor,
            source_minor,
            buys_minor,
            kept_minor,
            drawn_minor,
            source_count,
            use_count,
            sources,
            uses,
        } = self
        else {
            return Ok(());
        };
        let [total, source, buys, kept, drawn] = [
            amount(total_minor)?,
            amount(source_minor)?,
            amount(buys_minor)?,
            amount(kept_minor)?,
            amount(drawn_minor)?,
        ];
        fn buckets(items: &[ReviewCashBucket], max: usize, count: u32) -> Result<i128, String> {
            if items.len() > max {
                return Err("too many Review cash flow buckets".into());
            }
            let mut subtotal = 0i128;
            let mut counted = 0u64;
            for item in items {
                let minor = amount(&item.minor)?;
                if !bounded_text(&item.label, 160, false) || item.count == 0 || minor <= 0 {
                    return Err("invalid Review cash flow bucket".into());
                }
                subtotal += minor;
                counted += u64::from(item.count);
            }
            if counted != u64::from(count) {
                return Err("Review cash flow category counts disagree".into());
            }
            Ok(subtotal)
        }
        let sources_sum = buckets(sources, 5, *source_count)?;
        let uses_sum = buckets(uses, 4, *use_count)?;
        if total <= 0
            || [source, buys, kept, drawn].into_iter().any(|v| v < 0)
            || (kept > 0 && drawn > 0)
            || sources_sum != source
            || source + drawn != total
            || uses_sum + buys + kept != total
        {
            return Err("Review cash flow must conserve positive exact totals".into());
        }
        Ok(())
    }
}

impl ReviewFinance {
    fn check(&self, selection: ReviewSelection) -> Result<(), String> {
        self.spending.check()?;
        self.income.check()?;
        let mut previous: Option<&str> = None;
        let mut daily_total = 0i128;
        let mut recorded_days = 0;
        for day in &self.spending_daily {
            if day.day.len() != 10
                || day.day.parse::<jiff::civil::Date>().is_err()
                || previous.is_some_and(|before| before >= day.day.as_str())
            {
                return Err("Review daily spending days must be ordered ISO dates".into());
            }
            if let Some(minor) = &day.minor {
                daily_total = daily_total
                    .checked_add(flow_amount(minor)?)
                    .ok_or("Review daily spending overflow")?;
                recorded_days += 1;
            }
            previous = Some(&day.day);
        }
        if !self.spending_daily.is_empty()
            && (daily_total != flow_amount(&self.spending.current_minor)?
                || recorded_days > self.spending.current_records
                || (recorded_days == 0) != (self.spending.current_records == 0))
        {
            return Err("Review daily spending must match the period records and total".into());
        }
        if let Some(budget) = &self.budget_minor
            && (amount(budget)? <= 0
                || selection.period != ReviewPeriod::Month
                || selection.currency != ReviewCurrency::Cny)
        {
            return Err("Review budget requires positive monthly CNY amount".into());
        }
        if self.cash_flow.is_some() != (selection.period == ReviewPeriod::Month) {
            return Err("Review cash flow is present only for monthly selections".into());
        }
        if let Some(cash_flow) = &self.cash_flow {
            cash_flow.check()?;
        }
        self.net_worth.check()
    }
}

fn nonnegative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

impl ReviewHealthStats {
    fn check(&self, days: u32) -> Result<(), String> {
        if self.logged_days > days
            || self.weight_days > days
            || self.recovery.measured_days > days
            || self.recovery.burned_days > self.recovery.measured_days
            || self.average.is_some() != (self.logged_days > 0)
            || self.recovery.burned_kcal.is_some() != (self.recovery.burned_days > 0)
            || self.weight_change_kg.is_some_and(|v| !v.is_finite())
        {
            return Err("Review health aggregates disagree with observed day counts".into());
        }
        if let Some(avg) = &self.average
            && ![avg.kcal, avg.protein_g, avg.carbs_g, avg.fat_g]
                .into_iter()
                .all(nonnegative)
        {
            return Err("invalid Review nutrition average".into());
        }
        let metrics = [
            self.recovery.sleep_seconds,
            self.recovery.sleep_score,
            self.recovery.resting_hr,
            self.recovery.hrv_ms,
            self.recovery.body_battery_high,
            self.recovery.steps,
            self.recovery.stress_avg,
            self.recovery.burned_kcal,
        ];
        if metrics
            .into_iter()
            .flatten()
            .any(|value| !nonnegative(value))
            || (self.recovery.measured_days == 0 && metrics.iter().any(Option::is_some))
        {
            return Err("invalid Review recovery average or missing measurement count".into());
        }
        Ok(())
    }
}

impl ReviewHealth {
    fn check(&self, from: Date, to: Date, previous_days: u32) -> Result<(), String> {
        if self
            .goal_kcal
            .is_some_and(|goal| !goal.is_finite() || goal <= 0.0)
        {
            return Err("invalid Review daily energy goal".into());
        }
        let current_days = span_days(from, to);
        self.current.check(current_days)?;
        self.previous.check(previous_days)?;
        if self.daily.len() != current_days as usize
            || self.daily.iter().filter(|day| day.kcal.is_some()).count()
                != self.current.logged_days as usize
            || self
                .daily
                .iter()
                .filter(|day| day.weight_kg.is_some())
                .count()
                != self.current.weight_days as usize
        {
            return Err(
                "Review daily observations must cover the selected dates and agree with day counts"
                    .into(),
            );
        }
        for (index, day) in self.daily.iter().enumerate() {
            if civil(&day.day) != Some(day_shift(from, index as i64)?)
                || day.kcal.is_some_and(|v| !nonnegative(v))
                || day.weight_kg.is_some_and(|v| !crate::health::weight(v))
            {
                return Err("invalid Review daily observation or date".into());
            }
        }
        Ok(())
    }
}

impl ReviewWeightTrend {
    fn check(&self, days: u8, end: Date) -> Result<(), String> {
        let first = day_shift(end, 1 - i64::from(days))?;
        if civil(&self.from) != Some(first)
            || civil(&self.to) != Some(end)
            || self.points.len() != usize::from(days)
            || self.goal_kg.is_some_and(|kg| !crate::health::weight(kg))
        {
            return Err(
                "Review weight trend must cover trailing selected days and valid goal".into(),
            );
        }
        for (index, point) in self.points.iter().enumerate() {
            if civil(&point.day) != Some(day_shift(first, index as i64)?)
                || point.kg.is_some_and(|kg| !crate::health::weight(kg))
                || point.trend_kg.is_some_and(|kg| !crate::health::weight(kg))
            {
                return Err("invalid Review weight observation or trend date".into());
            }
        }

        let recent = day_shift(end, -89)?;
        let last_raw = self.points.iter().rev().find(|point| point.kg.is_some());
        match (&self.latest, last_raw) {
            (Some(latest), Some(point))
                if latest.day == point.day
                    && Some(latest.kg) == point.kg
                    && crate::health::weight(latest.kg) => {}
            (Some(latest), None)
                if civil(&latest.day).is_some_and(|day| (recent..first).contains(&day))
                    && crate::health::weight(latest.kg) => {}
            (None, None) => {}
            _ => return Err("latest Review weight does not match trailing observations".into()),
        }
        let last_trend = self.points.iter().rev().find_map(|point| point.trend_kg);
        let expected_delta = self
            .goal_kg
            .zip(last_trend)
            .map(|(goal, trend)| trend - goal);
        match (self.goal_delta_kg, expected_delta) {
            (Some(delta), Some(expected))
                if delta.is_finite() && (delta - expected).abs() <= 1e-6 => {}
            (None, None) => {}
            _ => {
                return Err(
                    "Review trend-to-goal delta disagrees with latest trend and goal".into(),
                );
            }
        }
        if let Some(change) = self.change_kg {
            let expected = self
                .points
                .first()
                .and_then(|point| point.trend_kg)
                .zip(self.points.last().and_then(|point| point.trend_kg))
                .map(|(start, end)| ((end - start) * 10.0).round() / 10.0);
            if !change.is_finite()
                || expected.is_none_or(|expected| (change - expected).abs() > 1e-6)
                || self
                    .points
                    .windows(7)
                    .any(|window| window.iter().all(|point| point.kg.is_none()))
            {
                return Err("Review weight change disagrees with trend endpoints".into());
            }
        }

        let mut algorithms = std::collections::BTreeMap::new();
        let mut previous_day = None;
        if self.fat.len() > usize::from(days) {
            return Err("too many Review body-fat readings".into());
        }
        for reading in &self.fat {
            let day = civil(&reading.day).ok_or("invalid body-fat day")?;
            if !(first..=end).contains(&day)
                || previous_day.is_some_and(|previous| day <= previous)
                || reading.algorithm > 89
                || !bounded_text(&reading.label, 80, false)
                || !reading.percent.is_finite()
                || !(3.0..=60.0).contains(&reading.percent)
                || algorithms
                    .insert(reading.algorithm, reading.label.as_str())
                    .is_some_and(|label| label != reading.label)
            {
                return Err(
                    "invalid or unordered Review body-fat observation or algorithm label".into(),
                );
            }
            previous_day = Some(day);
        }
        Ok(())
    }
}

impl ReviewRecoveryCounts {
    fn check(&self, recovery: &ReviewRecovery) -> Result<(), String> {
        if self.burned_kcal != recovery.burned_days
            || [
                (self.sleep_seconds, recovery.sleep_seconds),
                (self.sleep_score, recovery.sleep_score),
                (self.resting_hr, recovery.resting_hr),
                (self.hrv_ms, recovery.hrv_ms),
                (self.body_battery_high, recovery.body_battery_high),
                (self.steps, recovery.steps),
                (self.stress_avg, recovery.stress_avg),
                (self.burned_kcal, recovery.burned_kcal),
            ]
            .into_iter()
            .any(|(count, average)| {
                count > recovery.measured_days || (count > 0) != average.is_some()
            })
        {
            return Err(
                "Review recovery counts disagree with measured days or metric averages".into(),
            );
        }
        Ok(())
    }
}

impl ReviewWearableSync {
    pub(crate) fn check(&self) -> Result<(), String> {
        if let Self::Syncing {
            progress: Some(progress),
        } = self
            && (progress.total == 0 || progress.completed > progress.total)
        {
            return Err("invalid Garmin sync progress".into());
        }
        Ok(())
    }
}

impl ReviewWearableDetail {
    fn check(&self, health: &ReviewHealth) -> Result<(), String> {
        self.state.check()?;
        self.current_counts.check(&health.current.recovery)?;
        self.previous_counts.check(&health.previous.recovery)
    }
}

impl ReviewBodyDetail {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_health_details()?;
        spec.check_selection(&self.selection)?;
        check_body_days(self.days)?;
        let (from, end, previous_days) = check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        self.health.check(from, end, previous_days)?;
        self.trend.check(self.days, end)?;
        for day in &self.health.daily {
            if let Some(point) = self.trend.points.iter().find(|point| point.day == day.day)
                && point.kg != day.weight_kg
            {
                return Err("Review period and weight trend disagree on measured weight".into());
            }
        }
        self.garmin.check(&self.health)
    }
}

impl ReviewEvent {
    fn check(&self, days: u32) -> Result<(), String> {
        ReviewEventRef {
            owner: self.owner.clone(),
            kind: self.kind.clone(),
        }
        .check()?;
        if !bounded_text(&self.name, 40, false)
            || !bounded_text(&self.owner_name, 80, false)
            || self.daily.len() != days as usize
            || !bounded_text(&self.unit, 160, true)
            || amount(&self.current)? < 0
            || amount(&self.previous)? < 0
        {
            return Err("invalid Review event summary".into());
        }
        let mut sum = 0i128;
        for day in &self.daily {
            let value = amount(day)?;
            if value < 0 {
                return Err("negative Review event day value".into());
            }
            sum += value;
        }
        if sum != amount(&self.current)? {
            return Err("Review event daily values disagree with current total".into());
        }
        Ok(())
    }
}

impl ReviewEvents {
    fn check(&self, days: u32) -> Result<(), String> {
        if self.items.len() != self.total.min(24) as usize {
            return Err("Review event count and bounded projection disagree".into());
        }
        let mut ids = BTreeSet::new();
        for item in &self.items {
            item.check(days)?;
            if !ids.insert((&item.owner, &item.kind)) {
                return Err("duplicate Review event identity".into());
            }
        }
        Ok(())
    }
}

impl ReviewEventRef {
    pub fn check(&self) -> Result<(), String> {
        if !crate::valid_extension_id(&self.owner)
            || !crate::valid_extension_id(&self.kind)
            || self.kind.len() > 32
        {
            return Err("invalid Review event namespace or kind".into());
        }
        Ok(())
    }
}

pub(crate) fn valid_review_event_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl ReviewEventQuery {
    pub(crate) fn check(&self, spec: &ReviewSpec) -> Result<(), String> {
        spec.check_event_details()?;
        match self {
            Self::Kinds { page } => page.check(),
            Self::Records { event, day, page } => {
                event.check()?;
                if day.as_ref().is_some_and(|day| civil(day).is_none()) {
                    return Err("invalid Review event day filter".into());
                }
                page.check()
            }
            Self::SleepAssociation { event } => {
                spec.check_event_associations()?;
                event.check()
            }
        }
    }
}

fn check_event_value_spec(
    event: &ReviewEventRef,
    name: &str,
    value: &ValueSpec,
    pinned: bool,
) -> Result<(), String> {
    event.check()?;
    RecordKind {
        id: event.kind.clone(),
        name: name.into(),
        value: value.clone(),
        pinned,
    }
    .check()
}

impl ReviewEventKindRow {
    fn check(
        &self,
        selection: ReviewSelection,
        days: u32,
        previous_days: u32,
    ) -> Result<(), String> {
        self.event.check(days)?;
        check_event_value_spec(
            &ReviewEventRef {
                owner: self.event.owner.clone(),
                kind: self.event.kind.clone(),
            },
            &self.event.name,
            &self.value,
            self.pinned,
        )?;
        if self.pinned && self.archived {
            return Err("archived Review event kind cannot be pinned".into());
        }
        if selection.period == ReviewPeriod::Week
            && matches!(self.value, ValueSpec::Occurrence | ValueSpec::Scale)
            && (amount(&self.event.previous)? > i128::from(previous_days)
                || self
                    .event
                    .daily
                    .iter()
                    .any(|day| !matches!(day.as_str(), "0" | "1")))
        {
            return Err("weekly event occurrence/scale counts recorded days".into());
        }
        let step = match &self.value {
            ValueSpec::Quantity { unit, step } => {
                if &self.event.unit != unit {
                    return Err("Review event quantity unit differs from its definition".into());
                }
                Some(*step)
            }
            ValueSpec::Duration { step_minutes } => Some(*step_minutes),
            _ => None,
        };
        if let Some(step) = step {
            let divisor = i128::from(step);
            if amount(&self.event.previous)? % divisor != 0
                || self
                    .event
                    .daily
                    .iter()
                    .any(|day| amount(day).is_ok_and(|n| n % divisor != 0))
            {
                return Err("Review event counts disagree with declared amount steps".into());
            }
        }
        Ok(())
    }
}

impl ReviewSleepAssociation {
    fn check(&self, days: u32) -> Result<(), String> {
        // The native source measures seconds as u32; preserve its actual
        // nonzero measurements even when a provider reports unusually long
        // sleep. The rounded mean can be 0 for very short measurements.
        const MAX_NATIVE_MINUTES: u32 = ((u32::MAX as u64 + 30) / 60) as u32;
        let (logged, other) = match self {
            Self::Complete {
                logged_days,
                other_days,
                logged_minutes,
                other_minutes,
            } => {
                if *logged_days < 2
                    || *other_days < 2
                    || *logged_minutes > MAX_NATIVE_MINUTES
                    || *other_minutes > MAX_NATIVE_MINUTES
                {
                    return Err("Review sleep association needs at least two measured days per group and bounded means".into());
                }
                (*logged_days, *other_days)
            }
            Self::Insufficient {
                logged_days,
                other_days,
            } => {
                if *logged_days >= 2 && *other_days >= 2 {
                    return Err("insufficient Review sleep association has enough samples".into());
                }
                (*logged_days, *other_days)
            }
        };
        if u64::from(logged) + u64::from(other) > u64::from(days) {
            return Err("Review sleep association sample counts exceed selected days".into());
        }
        Ok(())
    }
}

impl ReviewEventDetail {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_event_details()?;
        spec.check_selection(&self.selection)?;
        let (from, to, previous_days) = check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        let days = span_days(from, to);
        match &self.detail {
            ReviewEventDetailValue::Kinds { page } => {
                page.check()?;
                let mut ids = BTreeSet::new();
                for row in &page.items {
                    row.check(self.selection, days, previous_days)?;
                    if !ids.insert((&row.event.owner, &row.event.kind)) {
                        return Err("duplicate Review event kind identity".into());
                    }
                }
            }
            ReviewEventDetailValue::Records {
                event,
                day,
                owner_name,
                name,
                value,
                page,
            } => {
                check_event_value_spec(event, name, value, false)?;
                if !bounded_text(owner_name, 80, false)
                    || day.as_ref().is_some_and(|day| {
                        !civil(day).is_some_and(|date| (from..=to).contains(&date))
                    })
                {
                    return Err("invalid Review event record owner or day filter".into());
                }
                page.check()?;
                let mut ids = BTreeSet::new();
                for row in &page.items {
                    if !valid_review_event_id(&row.id)
                        || !ids.insert(&row.id)
                        || !civil(&row.day).is_some_and(|date| (from..=to).contains(&date))
                        || day.as_ref().is_some_and(|day| day != &row.day)
                        || !crate::record_query::exact_time(&row.time)
                        || !bounded_text(&row.owner_name, 80, false)
                        || !bounded_text(&row.name, 40, false)
                        || !value.accepts(row.value)
                    {
                        return Err(
                            "invalid Review event record identity, provenance, date or value"
                                .into(),
                        );
                    }
                }
            }
            ReviewEventDetailValue::SleepAssociation {
                event,
                owner_name,
                name,
                observation,
            } => {
                spec.check_event_associations()?;
                event.check()?;
                if !bounded_text(owner_name, 80, false) || !bounded_text(name, 40, false) {
                    return Err("invalid Review event association identity".into());
                }
                observation.check(days)?;
            }
        }
        Ok(())
    }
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
            ReviewReadingStatus::Done { by, page } => {
                if !reading_text(by, 200) {
                    return Err("invalid Review reading model label".into());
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
    pub(crate) fn check(&self, spec: &ReviewSpec) -> Result<(), String> {
        spec.check_reading_details()?;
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
            return Err("Review summary exceeds 160 KiB".into());
        }
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_selection(&self.selection)?;
        let (from, to, previous_days) = check_spans(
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
        if let Some(finance) = &self.finance {
            finance.check(self.selection)?;
        }
        if let Some(health) = &self.health {
            health.check(from, to, previous_days)?;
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
pub(crate) mod tests {
    use super::*;
    use crate::{Command, Effect, Inputs, Interaction, Permission, Query, QueryKind, Slot};
    use serde_json::{Value, json};

    pub(crate) fn manifest() -> Manifest {
        Manifest::parse(r#"{"id":"review-test","name":"Review","version":"1","api":"3","slots":["extension-page"],"page_tab":"review","permissions":["read-review"],"inputs":{"review":{"max_back":120,"sections":["finance","health","events","notes"]}}}"#).unwrap()
    }

    fn summary() -> ReviewSummary {
        let recovery = json!({"measured_days":0,"sleep_seconds":null,"sleep_score":null,"resting_hr":null,"hrv_ms":null,"body_battery_high":null,"steps":null,"stress_avg":null,"burned_kcal":null,"burned_days":0});
        let previous = json!({"logged_days":0,"average":null,"weight_days":0,"weight_change_kg":null,"recovery":recovery});
        let current = json!({"logged_days":1,"average":{"kcal":340.0,"protein_g":15.0,"carbs_g":30.0,"fat_g":17.0},"weight_days":1,"weight_change_kg":-0.2,"recovery":recovery});
        let daily: Vec<_> = (1..=5).map(|day| json!({"day":format!("2026-12-{day:02}"),"kcal":if day==5 {json!(340)} else {Value::Null},"weight_kg": if day==5 {json!(65.0)} else {Value::Null}})).collect();
        let spending = json!({"current_minor":"100","current_records":1,"previous_minor":"0","previous_records":0,"category_count":1,"categories":[{"name":"Meals","account":"支出:餐饮","current_minor":"100","previous_minor":"0"}]});
        let income = json!({"current_minor":"1000","current_records":1,"previous_minor":"0","previous_records":0,"category_count":0,"categories":[]});
        serde_json::from_value(json!({
            "selection":{"period":"month","back":0,"currency":"CNY"},
            "current":{"from":"2026-12-01","to":"2026-12-05"},
            "previous":{"from":"2026-11-01","to":"2026-11-05"},
            "previous_full":{"from":"2026-11-01","to":"2026-11-30"},
            "finance":{"spending":spending,"spending_daily":[],"income":income,"budget_minor":"300000","cash_flow":{"status":"empty"},"net_worth":{"status":"complete","start_minor":"9007199254740993","end_minor":"9007199254741893","change_minor":"900","contributions":{"income_minor":"1000","spending_minor":"-100","investment_minor":"0","openings_minor":"0","adjustments_minor":"0","exchange_minor":"0"}}},
            "health":{"current":current,"previous":previous,"daily":daily,"garmin_connected":false,"garmin_covered":false,"goal_kcal":null},
            "events":{"total":1,"items":[{"owner":"tracker","owner_name":"Tracker","name":"Walk","kind":"walk","unit":"times","current":"1","previous":"0","daily":["0","0","0","0","1"]}]},
            "notes":{"items":[{"day":"2026-12-05","text":"Good day"}]}
        })).unwrap()
    }

    /// Maximal cardinalities and text sizes, including notes whose permitted
    /// native controls expand to six bytes in JSON. Large event values remain
    /// individually and collectively representable.
    pub(crate) fn large_summary() -> ReviewSummary {
        let mut summary = summary();
        summary.current.to = "2026-12-31".into();
        summary.previous.to = "2026-11-30".into();
        let finance = summary.finance.as_mut().unwrap();
        for flow in [&mut finance.spending, &mut finance.income] {
            flow.current_minor = i128::MIN.to_string();
            flow.previous_minor = i128::MIN.to_string();
            flow.category_count = 12;
            flow.categories = (0..12)
                .map(|index| ReviewCategory {
                    name: "🌿".repeat(160),
                    account: format!("{}{:02}", "🌿".repeat(254), index),
                    current_minor: i128::MIN.to_string(),
                    previous_minor: i128::MIN.to_string(),
                })
                .collect();
        }
        let bucket = ReviewCashBucket {
            label: "🌿".repeat(160),
            minor: "1".into(),
            count: 1,
        };
        finance.cash_flow = Some(ReviewCashFlow::Complete {
            total_minor: "5".into(),
            source_minor: "5".into(),
            buys_minor: "1".into(),
            kept_minor: "0".into(),
            drawn_minor: "0".into(),
            source_count: 5,
            use_count: 4,
            sources: vec![bucket.clone(); 5],
            uses: vec![bucket; 4],
        });
        let health = summary.health.as_mut().unwrap();
        health.daily.extend((6..=31).map(|day| ReviewDay {
            day: format!("2026-12-{day:02}"),
            kcal: None,
            weight_kg: None,
        }));
        summary.events = Some(ReviewEvents {
            total: 24,
            items: (0..24)
                .map(|index| ReviewEvent {
                    owner: "a".repeat(40),
                    owner_name: "🌿".repeat(80),
                    name: "🌿".repeat(40),
                    kind: format!("{}{:02}", "a".repeat(30), index),
                    unit: "🌿".repeat(160),
                    current: "3100000000000000000".into(),
                    previous: i64::MAX.to_string(),
                    daily: vec!["100000000000000000".into(); 31],
                })
                .collect(),
        });
        // The final visible character ensures trim() does not erase the note.
        // The control itself is permitted by the existing native note contract.
        summary.notes = Some(ReviewNotes {
            items: (1..=31)
                .map(|day| ReviewNote {
                    day: format!("2026-12-{day:02}"),
                    text: format!("{}a", "\u{1}".repeat(279)),
                })
                .collect(),
        });
        summary
    }

    #[test]
    fn full_review_projection_fits_only_its_dedicated_result_bound() {
        let manifest = manifest();
        let summary = large_summary();
        let value = serde_json::to_value(&summary).unwrap();
        let bytes = serde_json::to_vec(&value).unwrap().len();
        assert!(
            bytes > 128 * 1024 && bytes <= MAX_REVIEW_RESULT_BYTES,
            "{bytes}"
        );
        summary.check(&manifest, "2026-12-31").unwrap();
        let event = Interaction::QueryResult {
            id: "review".into(),
            query: QueryKind::ReviewSummary,
            value: value.clone(),
        };
        let inputs = Inputs {
            today: "2026-12-31".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        event
            .check(
                &manifest,
                &[Permission::ReadReview],
                &inputs,
                Slot::ExtensionPage,
            )
            .unwrap();
        let mut finance_manifest = manifest;
        finance_manifest.permissions.push(Permission::ReadFinance);
        finance_manifest.inputs.transactions_days = Some(10);
        let other = Interaction::QueryResult {
            id: "spend".into(),
            query: QueryKind::Spending,
            value,
        };
        assert!(
            other
                .check(
                    &finance_manifest,
                    &[Permission::ReadFinance],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
    }

    fn reading_manifest() -> Manifest {
        let mut manifest = manifest();
        manifest.inputs.review.as_mut().unwrap().reading_details = true;
        manifest
    }

    fn reading_detail(status: ReviewReadingStatus) -> ReviewReadingDetail {
        let summary = summary();
        ReviewReadingDetail {
            selection: summary.selection,
            current: summary.current,
            previous: summary.previous,
            previous_full: summary.previous_full,
            status,
        }
    }

    #[test]
    fn reading_status_and_rows_are_bounded_and_exact() {
        let manifest = reading_manifest();
        let detail = reading_detail(ReviewReadingStatus::Done {
            by: "Model".into(),
            page: Page {
                offset: 0,
                limit: 16,
                total: 4,
                items: vec![
                    ReviewReadingRow::Text {
                        role: ReviewReadingTextRole::Body,
                        text: "A review\n".into(),
                    },
                    ReviewReadingRow::Fact {
                        id: "ext:tracker.event-count".into(),
                        label: "A count".into(),
                        value: "2 days".into(),
                    },
                    ReviewReadingRow::Text {
                        role: ReviewReadingTextRole::Note,
                        text: " ".into(),
                    },
                    ReviewReadingRow::FollowUp {
                        kind: ReviewReadingFollowUp::Question,
                        index: 2,
                        question: "What changed?".into(),
                    },
                ],
            },
        });
        assert!(detail.check(&manifest, "2026-12-05").is_ok());
        let wire = serde_json::to_value(&detail).unwrap();
        for (pointer, bad) in [
            ("/status/by", json!("界".repeat(201))),
            ("/status/page/total", json!(5)),
            ("/status/page/items/0/text", json!("")),
            ("/status/page/items/0/text", json!("界".repeat(161))),
            ("/status/page/items/1/id", json!("")),
            ("/status/page/items/1/id", json!("a".repeat(129))),
            ("/status/page/items/1/id", json!("a\n")),
            ("/status/page/items/1/label", json!("界".repeat(401))),
            ("/status/page/items/1/value", json!("bad\0control")),
            ("/status/page/items/3/index", json!(3)),
            ("/status/page/items/3/question", json!(" ")),
            ("/previous/to", json!("2026-11-06")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<ReviewReadingDetail>(changed)
                    .unwrap()
                    .check(&manifest, "2026-12-05")
                    .is_err(),
                "{pointer}"
            );
        }
        for status in [
            ReviewReadingStatus::Idle,
            ReviewReadingStatus::Running,
            ReviewReadingStatus::Preparing,
            ReviewReadingStatus::Empty,
            ReviewReadingStatus::InProgress,
        ] {
            assert!(
                reading_detail(status)
                    .check(&manifest, "2026-12-05")
                    .is_ok()
            );
        }
        assert!(
            reading_detail(ReviewReadingStatus::Failed {
                title: "Unavailable".into(),
                detail: "Reason\nTry again".into(),
                code: "MODEL-NONE".into(),
                setup: true
            })
            .check(&manifest, "2026-12-05")
            .is_ok()
        );
        assert!(
            reading_detail(ReviewReadingStatus::Failed {
                title: "Unavailable".into(),
                detail: "x".repeat(801),
                code: "MODEL-NONE".into(),
                setup: true
            })
            .check(&manifest, "2026-12-05")
            .is_err()
        );
        let mut duplicate = detail;
        if let ReviewReadingStatus::Done { page, .. } = &mut duplicate.status {
            page.items.push(page.items[3].clone());
            page.total += 1;
        }
        assert!(duplicate.check(&manifest, "2026-12-05").is_err());
    }

    #[test]
    fn reading_largest_fact_page_stays_under_ordinary_query_cap() {
        let manifest = reading_manifest();
        let row = ReviewReadingRow::Fact {
            id: "🌿".repeat(128),
            label: "🌿".repeat(400),
            value: "🌿".repeat(400),
        };
        let detail = reading_detail(ReviewReadingStatus::Done {
            by: "🌿".repeat(200),
            page: Page {
                offset: 0,
                limit: 16,
                total: 16,
                items: vec![row; 16],
            },
        });
        assert!(detail.check(&manifest, "2026-12-05").is_ok());
        let value = serde_json::to_value(detail).unwrap();
        assert!(serde_json::to_vec(&value).unwrap().len() <= 64 * 1024);
        let event = Interaction::QueryResult {
            id: "read".into(),
            query: QueryKind::ReviewReading,
            value,
        };
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        event
            .check(
                &manifest,
                &[Permission::ReadReview],
                &inputs,
                Slot::ExtensionPage,
            )
            .unwrap();
    }

    #[test]
    fn reading_and_notes_require_owner_actions_exact_grants_and_period() {
        let ordinary = manifest();
        let manifest = reading_manifest();
        let grants = [Permission::ReadReview];
        let selection = summary().selection;
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Tab {
                tab: PageTab::Review,
            },
            ..Default::default()
        };
        let query = Effect::Query {
            id: "read".into(),
            query: Query::ReviewReading {
                selection,
                page: PageRequest {
                    offset: 0,
                    limit: 16,
                },
            },
        };
        assert!(
            query
                .check_context(&manifest, &grants, &inputs, None)
                .is_ok()
        );
        assert!(
            query
                .check_context(&ordinary, &grants, &inputs, None)
                .is_err()
        );
        assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
        let mut missing_health = manifest.clone();
        missing_health
            .inputs
            .review
            .as_mut()
            .unwrap()
            .sections
            .retain(|section| *section != ReviewSection::Health);
        assert!(missing_health.check().is_err());
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let command = |target| Effect::Command {
            command: Command::ReviewReading { selection, target },
        };
        for target in [
            ReviewReadingTarget::Generate,
            ReviewReadingTarget::Stop,
            ReviewReadingTarget::Fact {
                id: "native.fact".into(),
            },
            ReviewReadingTarget::FollowUp {
                kind: ReviewReadingFollowUp::Highlight,
                index: 0,
            },
            ReviewReadingTarget::Ask {
                question: "What changed?".into(),
            },
            ReviewReadingTarget::ModelSettings,
        ] {
            let effect = command(target);
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok()
            );
            assert!(
                effect
                    .check_context(&ordinary, &grants, &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &[], &inputs, Some(&action))
                    .is_err()
            );
            let wrong = Inputs {
                scope: Scope::Tab {
                    tab: PageTab::Assets,
                },
                ..inputs.clone()
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &wrong, Some(&action))
                    .is_err()
            );
        }
        for question in ["", " ask", "ask ", "x\0y", &"界".repeat(401)] {
            assert!(
                command(ReviewReadingTarget::Ask {
                    question: question.into()
                })
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_err()
            );
        }
        let mut no_notes = manifest.clone();
        no_notes
            .inputs
            .review
            .as_mut()
            .unwrap()
            .sections
            .retain(|section| *section != ReviewSection::Notes);
        assert!(no_notes.check().is_ok());
        for prefix in ["记一下：", "记一下:", "记下：", "Note:", "note:"] {
            let question = format!("{prefix} hello");
            assert_eq!(review_note_text(&question), Some("hello"));
            let note = command(ReviewReadingTarget::Ask { question });
            assert!(
                note.check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok()
            );
            assert!(
                note.check_context(&no_notes, &grants, &inputs, Some(&action))
                    .is_err()
            );
            assert!(review_note_text(prefix).is_none());
            let ordinary_question = command(ReviewReadingTarget::Ask {
                question: prefix.into(),
            });
            assert!(
                ordinary_question
                    .check_context(&no_notes, &grants, &inputs, Some(&action))
                    .is_ok()
            );
        }
        assert!(review_note_text("NOTE: example").is_none());
        assert!(
            command(ReviewReadingTarget::Ask {
                question: "界".repeat(400)
            })
            .check_context(&manifest, &grants, &inputs, Some(&action))
            .is_ok()
        );
        let note = |day: &str| Effect::Command {
            command: Command::OpenReviewNote {
                selection,
                day: day.into(),
            },
        };
        assert!(
            note("2026-12-05")
                .check_context(&ordinary, &grants, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            note("2026-12-05")
                .check_context(&no_notes, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            note("2026-12-06")
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            note("2026-12-05")
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
    }

    pub(crate) fn event_manifest() -> Manifest {
        let mut manifest = manifest();
        let spec = manifest.inputs.review.as_mut().unwrap();
        spec.event_details = true;
        spec.event_associations = true;
        manifest
    }

    fn event_reference() -> ReviewEventRef {
        ReviewEventRef {
            owner: "tracker".into(),
            kind: "walk".into(),
        }
    }

    fn event_detail(detail: ReviewEventDetailValue) -> ReviewEventDetail {
        let summary = summary();
        ReviewEventDetail {
            selection: summary.selection,
            current: summary.current,
            previous: summary.previous,
            previous_full: summary.previous_full,
            detail,
        }
    }

    fn kind_row() -> ReviewEventKindRow {
        ReviewEventKindRow {
            event: summary().events.unwrap().items.remove(0),
            value: ValueSpec::Occurrence,
            pinned: true,
            archived: false,
        }
    }

    fn event_record() -> ReviewEventRecord {
        ReviewEventRecord {
            id: "a".repeat(32),
            day: "2026-12-05".into(),
            time: "13:00:00".into(),
            owner_name: "Original provider".into(),
            name: "Original label".into(),
            value: EventValue::Occurrence,
        }
    }

    #[test]
    fn review_event_kind_rows_preserve_exact_counts_and_defs() {
        let manifest = event_manifest();
        let mut detail = event_detail(ReviewEventDetailValue::Kinds {
            page: Page {
                offset: 0,
                limit: 16,
                total: 1,
                items: vec![kind_row()],
            },
        });
        assert!(detail.check(&manifest, "2026-12-05").is_ok());
        let wire = serde_json::to_value(&detail).unwrap();
        for (pointer, bad) in [
            ("/detail/page/items/0/archived", json!(true)),
            ("/detail/page/items/0/event/current", json!("2")),
            (
                "/detail/page/items/0/event/daily",
                json!(["0", "0", "0", "1"]),
            ),
            ("/detail/page/items/0/event/owner", json!("../other")),
            (
                "/detail/page/items/0/value",
                json!({"type":"quantity","unit":"wrong","step":5}),
            ),
            (
                "/detail/page/items/0/value",
                json!({"type":"duration","step_minutes":0}),
            ),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<ReviewEventDetail>(changed)
                    .unwrap()
                    .check(&manifest, "2026-12-05")
                    .is_err(),
                "{pointer}"
            );
        }
        if let ReviewEventDetailValue::Kinds { page } = &mut detail.detail {
            page.total = 2;
            page.items.push(kind_row());
        }
        assert!(detail.check(&manifest, "2026-12-05").is_err());

        let mut weekly = kind_row();
        weekly.event.daily = vec!["0".into(); 7];
        weekly.event.daily[6] = "1".into();
        weekly.event.previous = "7".into();
        let selection = ReviewSelection {
            period: ReviewPeriod::Week,
            ..detail.selection
        };
        assert!(weekly.check(selection, 7, 7).is_ok());
        weekly.event.daily[6] = "2".into();
        weekly.event.current = "2".into();
        assert!(weekly.check(selection, 7, 7).is_err());
        weekly.value = ValueSpec::Quantity {
            unit: "ml".into(),
            step: 2,
        };
        weekly.event.unit = "ml".into();
        weekly.event.previous = "4".into();
        assert!(weekly.check(selection, 7, 7).is_ok());
        weekly.event.previous = "3".into();
        assert!(weekly.check(selection, 7, 7).is_err());
    }

    #[test]
    fn review_event_record_page_requires_original_provenance_exact_day_and_value() {
        let manifest = event_manifest();
        let detail = event_detail(ReviewEventDetailValue::Records {
            event: event_reference(),
            day: Some("2026-12-05".into()),
            owner_name: "Tracker".into(),
            name: "Walk".into(),
            value: ValueSpec::Occurrence,
            page: Page {
                offset: 0,
                limit: 16,
                total: 1,
                items: vec![event_record()],
            },
        });
        assert!(detail.check(&manifest, "2026-12-05").is_ok());
        let wire = serde_json::to_value(&detail).unwrap();
        for (pointer, bad) in [
            ("/detail/day", json!("2026-12-04")),
            ("/detail/page/items/0/day", json!("2026-12-06")),
            ("/detail/page/items/0/day", json!("2026-12-04")),
            ("/detail/page/items/0/id", json!("A".repeat(32))),
            ("/detail/page/items/0/time", json!("13:00")),
            ("/detail/page/items/0/time", json!("25:00:00")),
            ("/detail/page/items/0/name", json!("")),
            (
                "/detail/page/items/0/value",
                json!({"type":"quantity","value":1}),
            ),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<ReviewEventDetail>(changed)
                    .unwrap()
                    .check(&manifest, "2026-12-05")
                    .is_err(),
                "{pointer}"
            );
        }
        let mut duplicate = detail.clone();
        if let ReviewEventDetailValue::Records { page, .. } = &mut duplicate.detail {
            page.total = 2;
            page.items.push(event_record());
        }
        assert!(duplicate.check(&manifest, "2026-12-05").is_err());
        let mut missing = wire;
        missing["detail"].as_object_mut().unwrap().remove("day");
        assert!(serde_json::from_value::<ReviewEventDetail>(missing).is_err());
        assert!(
            serde_json::from_value::<ReviewEventQuery>(
                json!({"type":"records","event":event_reference(),"page":{"offset":0,"limit":16}})
            )
            .is_err()
        );
    }

    #[test]
    fn review_sleep_association_checks_measured_groups_and_explicit_health_grant() {
        let manifest = event_manifest();
        let detail = event_detail(ReviewEventDetailValue::SleepAssociation {
            event: event_reference(),
            owner_name: "Tracker".into(),
            name: "Walk".into(),
            observation: ReviewSleepAssociation::Complete {
                logged_days: 2,
                other_days: 2,
                logged_minutes: 0,
                other_minutes: 480,
            },
        });
        assert!(detail.check(&manifest, "2026-12-05").is_ok());
        let mut no_association = manifest.clone();
        no_association
            .inputs
            .review
            .as_mut()
            .unwrap()
            .event_associations = false;
        assert!(detail.check(&no_association, "2026-12-05").is_err());
        for obs in [
            ReviewSleepAssociation::Complete {
                logged_days: 1,
                other_days: 2,
                logged_minutes: 400,
                other_minutes: 420,
            },
            ReviewSleepAssociation::Complete {
                logged_days: 3,
                other_days: 3,
                logged_minutes: 400,
                other_minutes: 420,
            },
            ReviewSleepAssociation::Insufficient {
                logged_days: 2,
                other_days: 2,
            },
            ReviewSleepAssociation::Insufficient {
                logged_days: u32::MAX,
                other_days: u32::MAX,
            },
        ] {
            assert!(obs.check(5).is_err());
        }
        assert!(
            ReviewSleepAssociation::Complete {
                logged_days: 2,
                other_days: 2,
                logged_minutes: 71_582_788,
                other_minutes: 0
            }
            .check(5)
            .is_ok()
        );
        assert!(
            ReviewSleepAssociation::Complete {
                logged_days: 2,
                other_days: 2,
                logged_minutes: 71_582_789,
                other_minutes: 0
            }
            .check(5)
            .is_err()
        );
        assert!(
            ReviewSleepAssociation::Insufficient {
                logged_days: 1,
                other_days: 4
            }
            .check(5)
            .is_ok()
        );
        let mut missing_health = manifest.clone();
        missing_health.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Events];
        assert!(missing_health.check().is_err());
        missing_health
            .inputs
            .review
            .as_mut()
            .unwrap()
            .event_associations = false;
        assert!(missing_health.check().is_ok());
    }

    #[test]
    fn event_queries_and_open_commands_need_exact_period_scope_and_grants() {
        let ordinary = manifest();
        let manifest = event_manifest();
        let grants = [Permission::ReadReview];
        let selection = summary().selection;
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Tab {
                tab: PageTab::Review,
            },
            ..Default::default()
        };
        let check = |detail: ReviewEventQuery| {
            let effect = Effect::Query {
                id: "detail".into(),
                query: Query::ReviewEventDetail { selection, detail },
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_ok()
            );
            assert!(
                effect
                    .check_context(&ordinary, &grants, &inputs, None)
                    .is_err()
            );
            assert!(effect.check_context(&manifest, &[], &inputs, None).is_err());
            let wrong = Inputs {
                scope: Scope::Tab {
                    tab: PageTab::Assets,
                },
                ..inputs.clone()
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &wrong, None)
                    .is_err()
            );
        };
        let page = PageRequest {
            offset: 0,
            limit: 16,
        };
        check(ReviewEventQuery::Kinds { page });
        check(ReviewEventQuery::Records {
            event: event_reference(),
            day: Some("2026-12-05".into()),
            page,
        });
        check(ReviewEventQuery::SleepAssociation {
            event: event_reference(),
        });
        let invalid = Effect::Query {
            id: "detail".into(),
            query: Query::ReviewEventDetail {
                selection,
                detail: ReviewEventQuery::Records {
                    event: event_reference(),
                    day: Some("2026-12-06".into()),
                    page,
                },
            },
        };
        assert!(
            invalid
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        let command = Effect::Command {
            command: Command::OpenReviewEvent {
                selection,
                event: event_reference(),
                id: "a".repeat(32),
                day: "2026-12-05".into(),
            },
        };
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        assert!(
            command
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            command
                .check_context(&ordinary, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            command
                .check_context(&manifest, &[], &inputs, Some(&action))
                .is_err()
        );
        assert!(
            command
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        let wrong = Inputs {
            scope: Scope::Tab {
                tab: PageTab::Assets,
            },
            ..inputs
        };
        assert!(
            command
                .check_context(&manifest, &grants, &wrong, Some(&action))
                .is_err()
        );
    }

    fn body_manifest() -> Manifest {
        let mut manifest = manifest();
        manifest.inputs.review.as_mut().unwrap().health_details = true;
        manifest
    }

    fn body_detail(days: u8) -> ReviewBodyDetail {
        let summary = summary();
        let mut health = summary.health.unwrap();
        health.current.recovery.measured_days = 2;
        health.current.recovery.sleep_seconds = Some(24_000.0);
        health.current.recovery.burned_kcal = Some(1800.0);
        health.current.recovery.burned_days = 1;
        let end = civil(&summary.current.to).unwrap();
        let from = day_shift(end, 1 - i64::from(days)).unwrap();
        let points = (0..days)
            .map(|index| {
                let day = day_shift(from, i64::from(index)).unwrap();
                let kg = if day == end {
                    Some(65.0)
                } else if day < civil(&summary.current.from).unwrap() && index % 6 == 0 {
                    Some(65.5)
                } else {
                    None
                };
                ReviewWeightPoint {
                    day: day.to_string(),
                    kg,
                    trend_kg: (index == 0)
                        .then_some(65.5)
                        .or_else(|| (day == end).then_some(65.0)),
                }
            })
            .collect();
        ReviewBodyDetail {
            selection: summary.selection,
            current: summary.current,
            previous: summary.previous,
            previous_full: summary.previous_full,
            days,
            health,
            trend: ReviewWeightTrend {
                from: from.to_string(),
                to: end.to_string(),
                latest: Some(ReviewWeightReading {
                    day: end.to_string(),
                    kg: 65.0,
                }),
                goal_kg: Some(64.0),
                change_kg: Some(-0.5),
                goal_delta_kg: Some(1.0),
                points,
                fat: vec![
                    ReviewFatReading {
                        day: from.to_string(),
                        algorithm: 0,
                        label: "Estimate".into(),
                        percent: 20.0,
                    },
                    ReviewFatReading {
                        day: end.to_string(),
                        algorithm: 0,
                        label: "Estimate".into(),
                        percent: 21.0,
                    },
                ],
            },
            garmin: ReviewWearableDetail {
                previous_covered: false,
                sync_supported: true,
                state: ReviewWearableSync::Syncing {
                    progress: Some(ReviewSyncProgress {
                        completed: 2,
                        total: 3,
                    }),
                },
                current_counts: ReviewRecoveryCounts {
                    sleep_seconds: 2,
                    burned_kcal: 1,
                    ..Default::default()
                },
                previous_counts: Default::default(),
            },
        }
    }

    #[test]
    fn body_details_validate_trends_latest_goal_fat_and_recovery_counts() {
        let manifest = body_manifest();
        let good = body_detail(30);
        assert!(good.check(&manifest, "2026-12-05").is_ok());
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, invalid) in [
            ("/days", json!(31)),
            ("/trend/from", json!("2026-11-05")),
            ("/trend/latest", Value::Null),
            ("/trend/latest/kg", json!(64.9)),
            ("/trend/latest/day", json!("2026-12-04")),
            ("/trend/goal_kg", json!(401)),
            ("/trend/goal_delta_kg", json!(-1)),
            ("/trend/change_kg", json!(-0.3)),
            ("/trend/points/0/day", json!("2026-11-07")),
            ("/trend/points/29/kg", json!(64.9)),
            ("/trend/points/1/trend_kg", json!(0)),
            ("/trend/fat/0/algorithm", json!(90)),
            ("/trend/fat/0/label", json!("Other")),
            ("/trend/fat/0/day", json!("2026-11-05")),
            ("/trend/fat/0/percent", json!(60.1)),
            ("/garmin/current_counts/sleep_seconds", json!(3)),
            ("/garmin/current_counts/sleep_seconds", json!(0)),
            ("/garmin/current_counts/steps", json!(1)),
            ("/garmin/current_counts/burned_kcal", json!(2)),
            ("/garmin/state/progress/completed", json!(4)),
        ] {
            let mut value = wire.clone();
            *value.pointer_mut(pointer).unwrap() = invalid;
            let detail: ReviewBodyDetail = serde_json::from_value(value).unwrap();
            assert!(detail.check(&manifest, "2026-12-05").is_err(), "{pointer}");
        }
        let mut missing = wire;
        missing["trend"]["points"][0]
            .as_object_mut()
            .unwrap()
            .remove("kg");
        assert!(serde_json::from_value::<ReviewBodyDetail>(missing).is_err());
        let mut gap = good.clone();
        gap.trend.points[6].kg = None;
        assert!(gap.check(&manifest, "2026-12-05").is_err());
        gap.trend.change_kg = None;
        assert!(gap.check(&manifest, "2026-12-05").is_ok());
        let mut earlier = good;
        for point in &mut earlier.trend.points {
            point.kg = None;
            point.trend_kg = None;
        }
        earlier.trend.change_kg = None;
        earlier.trend.goal_delta_kg = None;
        earlier.trend.latest = Some(ReviewWeightReading {
            day: "2026-10-01".into(),
            kg: 66.0,
        });
        earlier.health.current.weight_days = 0;
        for day in &mut earlier.health.daily {
            day.weight_kg = None;
        }
        assert!(earlier.check(&manifest, "2026-12-05").is_ok());
        earlier.trend.latest.as_mut().unwrap().day = "2026-09-06".into();
        assert!(earlier.check(&manifest, "2026-12-05").is_err());
    }

    #[test]
    fn body_detail_maximum_fat_labels_stay_under_normal_query_bound() {
        let manifest = body_manifest();
        let mut detail = body_detail(90);
        // A large legal response exercises the 90-day projection and all
        // 90 possible algorithm labels without a special byte allowance.
        detail.trend.change_kg = None;
        detail.trend.fat = detail
            .trend
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| ReviewFatReading {
                day: point.day.clone(),
                algorithm: index as u8,
                label: "🌿".repeat(80),
                percent: 60.0,
            })
            .collect();
        assert!(detail.check(&manifest, "2026-12-05").is_ok());
        let value = serde_json::to_value(&detail).unwrap();
        assert!(serde_json::to_vec(&value).unwrap().len() < 64 * 1024);
        let event = Interaction::QueryResult {
            id: "body".into(),
            query: QueryKind::ReviewBodyDetail,
            value,
        };
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        event
            .check(
                &manifest,
                &[Permission::ReadReview],
                &inputs,
                Slot::ExtensionPage,
            )
            .unwrap();
    }

    #[test]
    fn body_queries_and_actions_require_health_opt_in_and_bounded_range() {
        let ordinary = manifest();
        let manifest = body_manifest();
        let grants = [Permission::ReadReview];
        let selection = summary().selection;
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Tab {
                tab: PageTab::Review,
            },
            ..Default::default()
        };
        let query = |days| Effect::Query {
            id: "body".into(),
            query: Query::ReviewBodyDetail { selection, days },
        };
        for days in [30, 90] {
            assert!(
                query(days)
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_ok()
            );
        }
        assert!(
            query(31)
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            query(30)
                .check_context(&ordinary, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            query(30)
                .check_context(&manifest, &[], &inputs, None)
                .is_err()
        );
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        for target in [
            ReviewBodyTarget::CalorieGoal,
            ReviewBodyTarget::BodyProfile,
            ReviewBodyTarget::WeightDay {
                day: "2026-09-07".into(),
            },
        ] {
            let effect = Effect::Command {
                command: Command::OpenReviewBody { selection, target },
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok()
            );
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&ordinary, &grants, &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &[], &inputs, Some(&action))
                    .is_err()
            );
            let wrong = Inputs {
                scope: Scope::Tab {
                    tab: PageTab::Assets,
                },
                ..inputs.clone()
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &wrong, Some(&action))
                    .is_err()
            );
        }
        for day in ["2026-09-06", "2026-12-06", "2026-12-5"] {
            let effect = Effect::Command {
                command: Command::OpenReviewBody {
                    selection,
                    target: ReviewBodyTarget::WeightDay { day: day.into() },
                },
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_err()
            );
        }
        let mut invalid = manifest.clone();
        invalid.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Finance];
        assert!(invalid.check().is_err());
    }

    fn detail_manifest() -> Manifest {
        let mut manifest = manifest();
        manifest.inputs.review.as_mut().unwrap().finance_details = true;
        manifest
    }

    fn finance_detail(kind: ReviewFinanceDetailKind, row: ReviewFinanceRow) -> ReviewFinanceDetail {
        let summary = summary();
        ReviewFinanceDetail {
            selection: summary.selection,
            current: summary.current,
            previous: summary.previous,
            previous_full: summary.previous_full,
            kind,
            status: ReviewFinanceDetailStatus::Complete,
            selected_spending: None,
            page: Page {
                offset: 0,
                limit: 16,
                total: 1,
                items: vec![row],
            },
        }
    }

    fn category_row() -> ReviewFinanceRow {
        ReviewFinanceRow::Category {
            account: "支出:餐饮".into(),
            name: "餐饮".into(),
            current_minor: "0".into(),
            previous_minor: "100".into(),
            current_present: true,
            previous_present: true,
        }
    }

    fn transaction_row(id: &str, currency: ReviewCurrency) -> ReviewFinanceRow {
        ReviewFinanceRow::Transaction {
            id: id.into(),
            day: "2026-12-05".into(),
            title: "Salary".into(),
            minor: "9007199254740993".into(),
            currency,
        }
    }

    #[test]
    fn selected_spending_preserves_currency_and_full_total_contract() {
        let manifest = detail_manifest();
        let mut value = finance_detail(
            ReviewFinanceDetailKind::SelectedSpendingRecords,
            transaction_row("food", ReviewCurrency::Cny),
        );
        assert!(value.check(&manifest, "2026-12-05").is_err());
        value.selected_spending = Some(ReviewSelectedSpending {
            category: Some("支出:餐饮".into()),
            name: Some("Dining".into()),
            total_minor: "9007199254740993".into(),
        });
        assert!(value.check(&manifest, "2026-12-05").is_ok());
        if let ReviewFinanceRow::Transaction { currency, .. } = &mut value.page.items[0] {
            *currency = ReviewCurrency::Usd;
        }
        assert!(value.check(&manifest, "2026-12-05").is_err());
        let mut value = serde_json::to_value(value).unwrap();
        value["page"]["items"][0]["currency"] = json!("CNY");
        value["selected_spending"]["total_minor"] = json!("0");
        assert!(
            serde_json::from_value::<ReviewFinanceDetail>(value.clone())
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err()
        );
        value["selected_spending"]["total_minor"] = json!("01");
        assert!(
            serde_json::from_value::<ReviewFinanceDetail>(value)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err()
        );
        assert!(
            ReviewFinanceDetailKind::SelectedSpendingRecords
                .check_category(Some("支出:餐饮"))
                .is_ok()
        );
        assert!(
            ReviewFinanceDetailKind::SelectedSpendingRecords
                .check_category(Some(""))
                .is_err()
        );
        assert!(
            ReviewFinanceDetailKind::SpendingRecords
                .check_category(Some("支出:餐饮"))
                .is_err()
        );
    }

    #[test]
    fn advanced_finance_pages_validate_exact_kind_dates_status_and_identities() {
        let manifest = detail_manifest();
        let good = finance_detail(ReviewFinanceDetailKind::SpendingCategories, category_row());
        assert!(good.check(&manifest, "2026-12-05").is_ok());
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, invalid) in [
            ("/kind", json!("investment")),
            ("/status", json!("no-records")),
            ("/page/total", json!(2)),
            ("/page/items/0/current_minor", json!("01")),
            ("/page/items/0/previous_present", json!(false)),
            ("/page/items/0/account", json!("")),
            ("/previous/to", json!("2026-11-06")),
        ] {
            let mut value = wire.clone();
            *value.pointer_mut(pointer).unwrap() = invalid;
            assert!(
                serde_json::from_value::<ReviewFinanceDetail>(value)
                    .unwrap()
                    .check(&manifest, "2026-12-05")
                    .is_err(),
                "{pointer}"
            );
        }
        let mut duplicate = good.clone();
        duplicate.page.total = 2;
        duplicate.page.items.push(category_row());
        assert!(duplicate.check(&manifest, "2026-12-05").is_err());
        let mut zero_present = good;
        if let ReviewFinanceRow::Category {
            current_present,
            previous_present,
            previous_minor,
            ..
        } = &mut zero_present.page.items[0]
        {
            *current_present = false;
            *previous_present = false;
            *previous_minor = "0".into();
        }
        assert!(zero_present.check(&manifest, "2026-12-05").is_err());
        for row in [
            finance_detail(
                ReviewFinanceDetailKind::Investment,
                ReviewFinanceRow::Holding {
                    id: None,
                    name: "Other".into(),
                    minor: "0".into(),
                },
            ),
            finance_detail(
                ReviewFinanceDetailKind::IncomeRecords,
                ReviewFinanceRow::Transaction {
                    id: "tx".into(),
                    day: "2026-12-05".into(),
                    title: "Salary".into(),
                    minor: "0".into(),
                    currency: ReviewCurrency::Cny,
                },
            ),
            finance_detail(
                ReviewFinanceDetailKind::Adjustments,
                ReviewFinanceRow::Transaction {
                    id: "tx".into(),
                    day: "2026-12-05".into(),
                    title: "Correction".into(),
                    minor: "0".into(),
                    currency: ReviewCurrency::Cny,
                },
            ),
        ] {
            assert!(row.check(&manifest, "2026-12-05").is_err());
        }
        let mut empty = finance_detail(
            ReviewFinanceDetailKind::Investment,
            ReviewFinanceRow::Holding {
                id: None,
                name: "Other".into(),
                minor: "-10".into(),
            },
        );
        assert!(empty.check(&manifest, "2026-12-05").is_ok());
        empty.page.total = 0;
        empty.page.items.clear();
        empty.status = ReviewFinanceDetailStatus::MissingRates;
        assert!(empty.check(&manifest, "2026-12-05").is_ok());
        empty.kind = ReviewFinanceDetailKind::IncomeRecords;
        assert!(empty.check(&manifest, "2026-12-05").is_err());
        let mut txn = finance_detail(
            ReviewFinanceDetailKind::IncomeRecords,
            transaction_row("tx", ReviewCurrency::Cny),
        );
        txn.page.total = 2;
        txn.page
            .items
            .push(transaction_row("tx", ReviewCurrency::Usd));
        assert!(txn.check(&manifest, "2026-12-05").is_ok());
        txn.page.items[1] = transaction_row("tx", ReviewCurrency::Cny);
        assert!(txn.check(&manifest, "2026-12-05").is_err());
        txn.page.items.truncate(1);
        txn.page.total = 1;
        txn.kind = ReviewFinanceDetailKind::Openings;
        assert!(txn.check(&manifest, "2026-12-05").is_ok());
        txn.page.items[0] = transaction_row("tx", ReviewCurrency::Usd);
        assert!(txn.check(&manifest, "2026-12-05").is_err());
        txn.page.items[0] = transaction_row("tx", ReviewCurrency::Cny);
        if let ReviewFinanceRow::Transaction { day, .. } = &mut txn.page.items[0] {
            *day = "2026-12-06".into();
        }
        assert!(txn.check(&manifest, "2026-12-05").is_err());
        let mut holding = finance_detail(
            ReviewFinanceDetailKind::Investment,
            ReviewFinanceRow::Holding {
                id: Some("asset-id".into()),
                name: "Investment".into(),
                minor: "1".into(),
            },
        );
        holding.page.total = 2;
        holding.page.items.push(holding.page.items[0].clone());
        assert!(holding.check(&manifest, "2026-12-05").is_err());
        let mut wire = serde_json::to_value(&holding).unwrap();
        wire["page"]["items"][0]
            .as_object_mut()
            .unwrap()
            .remove("id");
        assert!(serde_json::from_value::<ReviewFinanceDetail>(wire).is_err());
    }

    #[test]
    fn period_flows_and_income_rows_preserve_i128_while_cny_attribution_is_i64() {
        let manifest = detail_manifest();
        let mut summary = summary();
        let huge = i128::MAX.to_string();
        let flow = &mut summary.finance.as_mut().unwrap().income;
        flow.current_minor = huge.clone();
        flow.previous_minor = i128::MIN.to_string();
        assert!(summary.check(&manifest, "2026-12-05").is_ok());
        let mut category =
            finance_detail(ReviewFinanceDetailKind::IncomeCategories, category_row());
        if let ReviewFinanceRow::Category { current_minor, .. } = &mut category.page.items[0] {
            *current_minor = huge.clone();
        }
        assert!(category.check(&manifest, "2026-12-05").is_ok());
        let mut income = finance_detail(
            ReviewFinanceDetailKind::IncomeRecords,
            transaction_row("tx", ReviewCurrency::Cny),
        );
        if let ReviewFinanceRow::Transaction { minor, .. } = &mut income.page.items[0] {
            *minor = huge.clone();
        }
        assert!(income.check(&manifest, "2026-12-05").is_ok());
        income.kind = ReviewFinanceDetailKind::Adjustments;
        assert!(income.check(&manifest, "2026-12-05").is_err());
        for bad in [
            "170141183460469231731687303715884105728",
            "-170141183460469231731687303715884105729",
            "-0",
            "+1",
            "01",
            "1.0",
        ] {
            assert!(flow_amount(bad).is_err());
        }
    }

    #[test]
    fn spending_records_are_complete_cross_currency_exact_and_prefer_native_money() {
        let manifest = detail_manifest();
        let mut detail = finance_detail(
            ReviewFinanceDetailKind::SpendingRecords,
            transaction_row("tx", ReviewCurrency::Usd),
        );
        if let ReviewFinanceRow::Transaction { minor, .. } = &mut detail.page.items[0] {
            *minor = i128::MIN.to_string();
        }
        detail
            .page
            .items
            .push(transaction_row("tx", ReviewCurrency::Hkd));
        detail.page.total = 2;
        assert!(detail.check(&manifest, "2026-12-05").is_ok());
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let command = Effect::Command {
            command: Command::OpenReviewFinance {
                selection: detail.selection,
                target: ReviewFinanceTarget::Transaction {
                    kind: detail.kind,
                    id: "tx".into(),
                    day: "2026-12-05".into(),
                    currency: ReviewCurrency::Usd,
                },
            },
        };
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        assert!(
            command
                .check_context(&manifest, &[Permission::ReadReview], &inputs, Some(&action))
                .is_ok()
        );
        detail.page.total = 0;
        detail.page.items.clear();
        detail.status = ReviewFinanceDetailStatus::Unavailable;
        assert!(detail.check(&manifest, "2026-12-05").is_err());
    }

    #[test]
    fn advanced_finance_queries_and_targets_need_specific_opt_in_scope_and_grant() {
        let ordinary = manifest();
        let manifest = detail_manifest();
        let grants = [Permission::ReadReview];
        let summary = summary();
        let selection = summary.selection;
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Tab {
                tab: PageTab::Review,
            },
            ..Default::default()
        };
        let query = Effect::Query {
            id: "detail".into(),
            query: Query::ReviewFinanceDetail {
                selection,
                kind: ReviewFinanceDetailKind::IncomeCategories,
                category: None,
                page: crate::PageRequest {
                    offset: 0,
                    limit: 16,
                },
            },
        };
        let event = Interaction::QueryResult {
            id: "detail".into(),
            query: QueryKind::ReviewFinanceDetail,
            value: serde_json::to_value(finance_detail(
                ReviewFinanceDetailKind::SpendingCategories,
                category_row(),
            ))
            .unwrap(),
        };
        assert!(
            query
                .check_context(&manifest, &grants, &inputs, None)
                .is_ok()
        );
        assert!(
            query
                .check_context(&ordinary, &grants, &inputs, None)
                .is_err()
        );
        assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
        assert!(
            event
                .check(&manifest, &grants, &inputs, Slot::ExtensionPage)
                .is_ok()
        );
        assert!(
            event
                .check(&ordinary, &grants, &inputs, Slot::ExtensionPage)
                .is_err()
        );
        assert!(
            event
                .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                .is_err()
        );
        let mut nonfinance = manifest.clone();
        nonfinance.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
        assert!(nonfinance.check().is_err());
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let check = |target: ReviewFinanceTarget, selection: ReviewSelection, allowed: bool| {
            let effect = Effect::Command {
                command: Command::OpenReviewFinance { selection, target },
            };
            assert_eq!(
                effect
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok(),
                allowed
            );
            assert!(
                effect
                    .check_context(&ordinary, &grants, &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &[], &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_err()
            );
            let wrongscope = Inputs {
                scope: Scope::Tab {
                    tab: PageTab::Assets,
                },
                ..inputs.clone()
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &wrongscope, Some(&action))
                    .is_err()
            );
        };
        for target in [
            ReviewFinanceTarget::Budget,
            ReviewFinanceTarget::Trend,
            ReviewFinanceTarget::ExchangeRate {
                currency: ReviewCurrency::Usd,
            },
            ReviewFinanceTarget::Holding {
                id: "holding".into(),
            },
        ] {
            check(target, selection, true);
        }
        check(
            ReviewFinanceTarget::Budget,
            ReviewSelection {
                period: ReviewPeriod::Week,
                ..selection
            },
            false,
        );
        check(
            ReviewFinanceTarget::Budget,
            ReviewSelection {
                currency: ReviewCurrency::Usd,
                ..selection
            },
            false,
        );
        check(
            ReviewFinanceTarget::ExchangeRate {
                currency: ReviewCurrency::Cny,
            },
            selection,
            false,
        );
        check(
            ReviewFinanceTarget::Holding { id: "".into() },
            selection,
            false,
        );
        for (day, allowed) in [
            ("2026-12-05", true),
            ("2026-11-30", false),
            ("2027-01-01", false),
            ("2026-12-32", false),
        ] {
            check(
                ReviewFinanceTarget::SpendingDay { day: day.into() },
                selection,
                allowed,
            );
        }
        let txn = |kind, day: &str, currency| ReviewFinanceTarget::Transaction {
            kind,
            id: "tx".into(),
            day: day.into(),
            currency,
        };
        check(
            txn(
                ReviewFinanceDetailKind::IncomeRecords,
                "2026-12-05",
                ReviewCurrency::Usd,
            ),
            selection,
            true,
        );
        check(
            txn(
                ReviewFinanceDetailKind::Adjustments,
                "2026-12-05",
                ReviewCurrency::Cny,
            ),
            selection,
            true,
        );
        check(
            txn(
                ReviewFinanceDetailKind::Adjustments,
                "2026-12-05",
                ReviewCurrency::Usd,
            ),
            selection,
            false,
        );
        check(
            txn(
                ReviewFinanceDetailKind::Investment,
                "2026-12-05",
                ReviewCurrency::Cny,
            ),
            selection,
            false,
        );
        check(
            txn(
                ReviewFinanceDetailKind::IncomeRecords,
                "2026-11-30",
                ReviewCurrency::Cny,
            ),
            selection,
            false,
        );
    }

    #[test]
    fn monthly_cash_flow_is_exact_and_representable_only_in_month_review() {
        let mut value = summary();
        let cash:ReviewCashFlow=serde_json::from_value(json!({
            "status":"complete","total_minor":"1200","source_minor":"1000","buys_minor":"150",
            "kept_minor":"0","drawn_minor":"200","source_count":3,"use_count":1,
            "sources":[{"label":"Salary","minor":"800","count":1},{"label":"Other","minor":"200","count":2}],
            "uses":[{"label":"Food","minor":"1050","count":1}]
        })).unwrap();
        let finance = value.finance.as_mut().unwrap();
        finance.cash_flow = Some(cash.clone());
        assert!(finance.check(value.selection).is_ok());
        for (field, invalid) in [
            ("total_minor", json!("1201")),
            ("source_minor", json!("999")),
            ("kept_minor", json!("1")),
            ("buys_minor", json!("-1")),
            ("source_count", json!(2)),
            ("use_count", json!(0)),
            (
                "sources",
                json!([{"label":"Salary","minor":"1000","count":0}]),
            ),
            ("uses", json!([{"label":"Food","minor":"1051","count":1}])),
        ] {
            let mut wire = serde_json::to_value(&cash).unwrap();
            wire[field] = invalid;
            let invalid: ReviewCashFlow = serde_json::from_value(wire).unwrap();
            assert!(invalid.check().is_err(), "{field}");
        }
        let manifest = manifest();
        assert!(value.check(&manifest, "2026-12-05").is_ok());
        let finance = value.finance.as_mut().unwrap();
        finance.budget_minor = None;
        let week = ReviewSelection {
            period: ReviewPeriod::Week,
            ..value.selection
        };
        assert!(finance.check(week).is_err());
        finance.cash_flow = None;
        assert!(finance.check(week).is_ok());
        assert!(finance.check(value.selection).is_err());
        finance.cash_flow = Some(ReviewCashFlow::Unavailable);
        assert!(finance.check(value.selection).is_ok());
    }

    #[test]
    fn review_detail_identity_and_daily_event_counts_are_checked() {
        let manifest = manifest();
        let wire = serde_json::to_value(summary()).unwrap();
        for (pointer, invalid) in [
            ("/finance/spending/categories/0/account", json!("")),
            (
                "/finance/spending/categories/0/account",
                json!("x".repeat(257)),
            ),
            (
                "/finance/spending/categories/0/account",
                json!("Food\nOther"),
            ),
            ("/finance/cash_flow", Value::Null),
            ("/health/goal_kcal", json!(0)),
            ("/health/goal_kcal", json!(-200)),
            ("/events/items/0/owner_name", json!("")),
            ("/events/items/0/daily", json!(["1", "0", "0", "0"])),
            ("/events/items/0/daily", json!(["1", "0", "0", "0", "1"])),
            ("/events/items/0/daily", json!(["2", "-1", "0", "0", "0"])),
            ("/events/items/0/daily", json!(["01", "0", "0", "0", "0"])),
        ] {
            let mut value = wire.clone();
            *value.pointer_mut(pointer).unwrap() = invalid;
            assert!(
                serde_json::from_value::<ReviewSummary>(value)
                    .unwrap()
                    .check(&manifest, "2026-12-05")
                    .is_err(),
                "{pointer}"
            );
        }
        let mut value = wire;
        value["events"]["items"][0]["current"] = json!("9223372036854775807");
        value["events"]["items"][0]["daily"] = json!(["9223372036854775807", "1", "0", "0", "0"]);
        assert!(
            serde_json::from_value::<ReviewSummary>(value)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err()
        );
    }

    #[test]
    fn day_commands_use_declared_sections_and_exact_period() {
        let manifest = manifest();
        let grants = [Permission::ReadReview];
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Tab {
                tab: PageTab::Review,
            },
            ..Default::default()
        };
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let selection = ReviewSelection {
            period: ReviewPeriod::Week,
            back: 0,
            currency: ReviewCurrency::Cny,
        };
        for day in ["2026-11-30", "2026-12-06"] {
            // Either Monday- or Sunday-start convention.
            let effect = Effect::Command {
                command: Command::OpenReviewDay {
                    selection,
                    day: day.into(),
                },
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok()
            );
            assert!(
                effect
                    .check_context(&manifest, &[], &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_err()
            );
        }
        for day in ["2026-11-29", "2026-12-07", "2026-12-6", "2026-12-32"] {
            let effect = Effect::Command {
                command: Command::OpenReviewDay {
                    selection,
                    day: day.into(),
                },
            };
            assert!(
                effect
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_err()
            );
        }
        let previous = ReviewSelection {
            period: ReviewPeriod::Month,
            back: 1,
            ..selection
        };
        assert!(check_review_day(previous, "2026-11-30", "2026-12-06").is_ok());
        assert!(check_review_day(previous, "2026-12-01", "2026-12-06").is_err());
        let day = Effect::Command {
            command: Command::OpenReviewDay {
                selection,
                day: "2026-12-06".into(),
            },
        };
        let mut notes = manifest.clone();
        notes.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
        assert!(
            day.check_context(&notes, &grants, &inputs, Some(&action))
                .is_err()
        );
        let badscope = Inputs {
            scope: Scope::Tab {
                tab: PageTab::Assets,
            },
            ..inputs
        };
        assert!(
            day.check_context(&manifest, &grants, &badscope, Some(&action))
                .is_err()
        );
    }

    #[test]
    fn selected_projection_is_strict_and_money_is_exact() {
        let manifest = manifest();
        let good = summary();
        assert!(good.check(&manifest, "2026-12-05").is_ok());
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, bad) in [
            ("/finance", json!(null)),
            ("/selection/currency", json!("USD")),
            (
                "/finance/net_worth",
                json!({"status":"missing-rates","currencies":["CNY"]}),
            ),
            ("/finance/net_worth/change_minor", json!("901")),
            (
                "/finance/net_worth/contributions/spending_minor",
                json!("100"),
            ),
            ("/finance/income/current_minor", json!("01")),
            ("/finance/spending/categories/0/current_minor", json!(100)),
            ("/finance/spending/category_count", json!(2)),
            ("/health/current/logged_days", json!(2)),
            ("/health/current/average", json!(null)),
            ("/health/current/recovery/sleep_seconds", json!(1234.0)),
            ("/health/daily/0/day", json!("2026-12-02")),
            ("/health/daily/4/weight_kg", json!(405.0)),
            ("/events/items/0/current", json!("-1")),
            ("/events/items/0/current", json!("00")),
            ("/notes/items/0/day", json!("2026-12-06")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            let valid = serde_json::from_value::<ReviewSummary>(changed)
                .is_ok_and(|summary| summary.check(&manifest, "2026-12-05").is_ok());
            assert!(!valid, "accepted {pointer}");
        }
        let mut missing = wire.clone();
        missing.as_object_mut().unwrap().remove("notes");
        assert!(serde_json::from_value::<ReviewSummary>(missing).is_err());
        let mut scoped = manifest.clone();
        scoped.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
        assert!(good.check(&scoped, "2026-12-05").is_err());
        let mut notes = good;
        notes.finance = None;
        notes.health = None;
        notes.events = None;
        assert!(notes.check(&scoped, "2026-12-05").is_ok());
        assert_eq!(
            serde_json::to_value(&notes).unwrap()["finance"],
            Value::Null
        );
    }

    #[test]
    fn calendar_and_comparison_semantics_match_native_periods() {
        let mut manifest = manifest();
        manifest.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
        let mut value = summary();
        value.finance = None;
        value.health = None;
        value.events = None;
        value.notes.as_mut().unwrap().items.clear();
        let span = |from: &str, to: &str| ReviewSpan {
            from: from.into(),
            to: to.into(),
        };
        for (period, back, today, current, previous, previous_full) in [
            (
                ReviewPeriod::Week,
                0,
                "2026-12-06",
                span("2026-11-30", "2026-12-06"),
                span("2026-11-23", "2026-11-29"),
                span("2026-11-23", "2026-11-29"),
            ),
            (
                ReviewPeriod::Week,
                0,
                "2026-12-06",
                span("2026-12-06", "2026-12-06"),
                span("2026-11-29", "2026-11-29"),
                span("2026-11-29", "2026-12-05"),
            ),
            (
                ReviewPeriod::Week,
                1,
                "2026-12-06",
                span("2026-11-29", "2026-12-05"),
                span("2026-11-22", "2026-11-28"),
                span("2026-11-22", "2026-11-28"),
            ),
            (
                ReviewPeriod::Month,
                0,
                "2026-03-30",
                span("2026-03-01", "2026-03-30"),
                span("2026-02-01", "2026-02-28"),
                span("2026-02-01", "2026-02-28"),
            ),
            (
                ReviewPeriod::Month,
                1,
                "2024-03-02",
                span("2024-02-01", "2024-02-29"),
                span("2024-01-01", "2024-01-31"),
                span("2024-01-01", "2024-01-31"),
            ),
        ] {
            value.selection.period = period;
            value.selection.back = back;
            value.current = current;
            value.previous = previous;
            value.previous_full = previous_full;
            assert!(
                value.check(&manifest, today).is_ok(),
                "{:?}",
                value.selection
            );
            let mut bad = value.clone();
            bad.previous.to = bad.current.to.clone();
            assert!(bad.check(&manifest, today).is_err());
            let mut bad = value.clone();
            bad.current.from = bad.previous.from.clone();
            assert!(bad.check(&manifest, today).is_err());
        }
    }

    #[test]
    fn review_requests_and_navigation_are_permission_scope_and_area_checked() {
        let manifest = manifest();
        let selection = summary().selection;
        let grant = [Permission::ReadReview];
        let query = Effect::Query {
            id: "review".into(),
            query: Query::ReviewSummary { selection },
        };
        let command = Effect::Command {
            command: Command::OpenReviewDay {
                selection,
                day: "2026-12-03".into(),
            },
        };
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let event = Interaction::QueryResult {
            id: "review".into(),
            query: QueryKind::ReviewSummary,
            value: serde_json::to_value(summary()).unwrap(),
        };
        for (scope, allowed) in [
            (Scope::Page, true),
            (
                Scope::Tab {
                    tab: PageTab::Review,
                },
                true,
            ),
            (
                Scope::Feature {
                    route: "example".into(),
                    params: Default::default(),
                },
                true,
            ),
            (
                Scope::Tab {
                    tab: PageTab::Records,
                },
                false,
            ),
            (Scope::Today, false),
            (
                Scope::Review {
                    from: "2026-12-01".into(),
                    to: "2026-12-05".into(),
                },
                false,
            ),
            (
                Scope::Account {
                    id: "account".into(),
                },
                false,
            ),
        ] {
            let inputs = Inputs {
                today: "2026-12-05".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                query
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_ok(),
                allowed
            );
            assert_eq!(
                command
                    .check_context(&manifest, &grant, &inputs, Some(&action))
                    .is_ok(),
                allowed
            );
            assert_eq!(
                event
                    .check(&manifest, &grant, &inputs, Slot::ExtensionPage)
                    .is_ok(),
                allowed
            );
            assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
            assert!(
                command
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_err()
            );
            assert!(
                event
                    .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                    .is_err()
            );
        }
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let mut limited = manifest.clone();
        let spec = limited.inputs.review.as_mut().unwrap();
        spec.max_back = 0;
        spec.sections = vec![ReviewSection::Finance];
        assert!(
            command
                .check_context(&limited, &grant, &inputs, Some(&action))
                .is_err()
        );
        let query = Effect::Query {
            id: "review".into(),
            query: Query::ReviewSummary {
                selection: ReviewSelection {
                    back: 1,
                    ..selection
                },
            },
        };
        assert!(
            query
                .check_context(&limited, &grant, &inputs, None)
                .is_err()
        );
        limited
            .inputs
            .review
            .as_mut()
            .unwrap()
            .sections
            .push(ReviewSection::Finance);
        assert!(limited.check().is_err());
        limited.inputs.review.as_mut().unwrap().sections.pop();
        limited.permissions.clear();
        assert!(limited.check().is_err());
    }
}
