//! Bounded, aggregate native Review projections. No raw ledger, meal or
//! event rows are exposed through this contract.

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};

use crate::{
    Manifest, PageTab, Scope,
    io::{civil, exact_integer, required_nullable},
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewArea {
    Finance,
    Body,
    Events,
    Notes,
    Reading,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSpec {
    pub max_back: u16,
    pub sections: Vec<ReviewSection>,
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
    pub income: ReviewFlow,
    #[serde(deserialize_with = "required_nullable")]
    pub budget_minor: Option<String>,
    pub net_worth: ReviewNetWorth,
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
    pub current_minor: String,
    pub previous_minor: String,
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
    pub name: String,
    pub kind: String,
    pub unit: String,
    pub current: String,
    pub previous: String,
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
        Ok(())
    }

    pub fn check_selection(&self, selection: &ReviewSelection) -> Result<(), String> {
        if selection.back > self.max_back {
            return Err("review selection exceeds declared history".into());
        }
        Ok(())
    }

    pub fn check_area(&self, area: ReviewArea) -> Result<(), String> {
        let section = match area {
            ReviewArea::Finance => ReviewSection::Finance,
            ReviewArea::Body => ReviewSection::Health,
            ReviewArea::Events => ReviewSection::Events,
            ReviewArea::Notes => ReviewSection::Notes,
            ReviewArea::Reading => return Ok(()),
        };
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

/// Check calendar windows without knowing the owner's week-start preference.
/// Either locale convention is accepted, but all three spans must agree.
fn check_spans(summary: &ReviewSummary, today: Date) -> Result<(Date, Date, u32), String> {
    let current = summary.current.dates()?;
    let previous = summary.previous.dates()?;
    let previous_full = summary.previous_full.dates()?;
    let back = i64::from(summary.selection.back);
    let (first, last, previous_first) = match summary.selection.period {
        ReviewPeriod::Week => {
            let start = current.0.weekday().to_monday_zero_offset();
            if !matches!(start, 0 | 6) {
                return Err("Review week must start Monday or Sunday".into());
            }
            let offset =
                (i64::from(today.weekday().to_monday_zero_offset()) + 7 - i64::from(start)) % 7;
            let first = day_shift(today, -offset - back * 7)?;
            (first, day_shift(first, 6)?, day_shift(first, -7)?)
        }
        ReviewPeriod::Month => {
            let first = today
                .first_of_month()
                .checked_sub(Span::new().months(back))
                .map_err(|e| e.to_string())?;
            let previous = first
                .checked_sub(Span::new().months(1))
                .map_err(|e| e.to_string())?;
            (first, first.last_of_month(), previous)
        }
    };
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

fn bounded_text(text: &str, max: usize, allow_empty: bool) -> bool {
    (allow_empty || !text.trim().is_empty())
        && text.chars().count() <= max
        && !text.chars().any(char::is_control)
}

impl ReviewFlow {
    fn check(&self) -> Result<(), String> {
        amount(&self.current_minor)?;
        amount(&self.previous_minor)?;
        if self.categories.len() != self.category_count.min(12) as usize {
            return Err(
                "Review categories must contain the bounded projection of their count".into(),
            );
        }
        for category in &self.categories {
            if !bounded_text(&category.name, 160, false) {
                return Err("invalid Review category label".into());
            }
            amount(&category.current_minor)?;
            amount(&category.previous_minor)?;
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

impl ReviewFinance {
    fn check(&self, selection: ReviewSelection) -> Result<(), String> {
        self.spending.check()?;
        self.income.check()?;
        if let Some(budget) = &self.budget_minor
            && (amount(budget)? <= 0
                || selection.period != ReviewPeriod::Month
                || selection.currency != ReviewCurrency::Cny)
        {
            return Err("Review budget requires positive monthly CNY amount".into());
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

impl ReviewEvents {
    fn check(&self) -> Result<(), String> {
        if self.items.len() != self.total.min(24) as usize {
            return Err("Review event count and bounded projection disagree".into());
        }
        for (index, item) in self.items.iter().enumerate() {
            if !crate::valid_extension_id(&item.owner)
                || !crate::valid_extension_id(&item.kind)
                || item.kind.len() > 32
                || self.items[..index]
                    .iter()
                    .any(|old| old.owner == item.owner && old.kind == item.kind)
                || !bounded_text(&item.name, 40, false)
                || !bounded_text(&item.unit, 160, true)
                || amount(&item.current)? < 0
                || amount(&item.previous)? < 0
            {
                return Err("invalid Review event summary".into());
            }
        }
        Ok(())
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
        if !serde_json::to_vec(self).is_ok_and(|bytes| bytes.len() <= 64 * 1024) {
            return Err("Review summary exceeds 64 KiB".into());
        }
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_selection(&self.selection)?;
        let (from, to, previous_days) =
            check_spans(self, civil(today).ok_or("invalid Review origin day")?)?;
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
            events.check()?;
        }
        if let Some(notes) = &self.notes {
            notes.check(from, to)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Effect, Inputs, Interaction, Permission, Query, QueryKind, Slot};
    use serde_json::{Value, json};

    fn manifest() -> Manifest {
        Manifest::parse(r#"{"id":"review-test","name":"Review","version":"1","api":"2","slots":["extension-page"],"page_tab":"review","permissions":["read-review"],"inputs":{"review":{"max_back":120,"sections":["finance","health","events","notes"]}}}"#).unwrap()
    }

    fn summary() -> ReviewSummary {
        let recovery = json!({"measured_days":0,"sleep_seconds":null,"sleep_score":null,"resting_hr":null,"hrv_ms":null,"body_battery_high":null,"steps":null,"stress_avg":null,"burned_kcal":null,"burned_days":0});
        let previous = json!({"logged_days":0,"average":null,"weight_days":0,"weight_change_kg":null,"recovery":recovery});
        let current = json!({"logged_days":1,"average":{"kcal":340.0,"protein_g":15.0,"carbs_g":30.0,"fat_g":17.0},"weight_days":1,"weight_change_kg":-0.2,"recovery":recovery});
        let daily: Vec<_> = (1..=5).map(|day| json!({"day":format!("2026-12-{day:02}"),"kcal":if day==5 {json!(340)} else {Value::Null},"weight_kg": if day==5 {json!(65.0)} else {Value::Null}})).collect();
        let spending = json!({"current_minor":"100","current_records":1,"previous_minor":"0","previous_records":0,"category_count":1,"categories":[{"name":"Meals","current_minor":"100","previous_minor":"0"}]});
        let income = json!({"current_minor":"1000","current_records":1,"previous_minor":"0","previous_records":0,"category_count":0,"categories":[]});
        serde_json::from_value(json!({
            "selection":{"period":"month","back":0,"currency":"CNY"},
            "current":{"from":"2026-12-01","to":"2026-12-05"},
            "previous":{"from":"2026-11-01","to":"2026-11-05"},
            "previous_full":{"from":"2026-11-01","to":"2026-11-30"},
            "finance":{"spending":spending,"income":income,"budget_minor":"300000","net_worth":{"status":"complete","start_minor":"9007199254740993","end_minor":"9007199254741893","change_minor":"900","contributions":{"income_minor":"1000","spending_minor":"-100","investment_minor":"0","openings_minor":"0","adjustments_minor":"0","exchange_minor":"0"}}},
            "health":{"current":current,"previous":previous,"daily":daily,"garmin_connected":false,"garmin_covered":false},
            "events":{"total":1,"items":[{"owner":"tracker","name":"Walk","kind":"walk","unit":"times","current":"1","previous":"0"}]},
            "notes":{"items":[{"day":"2026-12-05","text":"Good day"}]}
        })).unwrap()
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
            command: Command::OpenReview {
                selection,
                area: ReviewArea::Body,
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
        let reading = Effect::Command {
            command: Command::OpenReview {
                selection,
                area: ReviewArea::Reading,
            },
        };
        assert!(
            reading
                .check_context(&limited, &grant, &inputs, Some(&action))
                .is_ok()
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
