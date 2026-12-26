//! Exact, paginated estimates for the owner's selected Assets history period.
//! The native ledger supplies observations and attribution, never the script.
use std::collections::{BTreeMap, BTreeSet};

use jiff::{
    Span,
    civil::{Date, DateTime},
};
use serde::{Deserialize, Serialize};

use crate::{
    EntryPointKind, HoldingPeriod, Manifest, Page, PortfolioHistoryPoint, ReviewContributions,
    RouteParam, Scope,
    holding_detail::valid_holding_detail_id,
    io::{civil, exact_integer, required_nullable},
    portfolio::valid_portfolio_id,
    record_query::own_account,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetHistoryPeriod {
    /// Yesterday's close to today: the Assets overview's "today" change.
    Day,
    Week,
    Month,
    Quarter,
    YearToDate,
    Year,
    All,
    Comparison,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetRange {
    pub from: String,
    pub to: String,
}

impl AssetRange {
    pub fn dates(&self, today: Date) -> Result<(Date, Date), String> {
        civil(&self.from)
            .zip(civil(&self.to))
            .filter(|(from, to)| from <= to && *to <= today)
            .ok_or_else(|| "Select an ordered asset interval ending no later than today".into())
    }
}

impl AssetHistoryPeriod {
    pub fn bounds(
        self,
        today: Date,
        first_record: Option<Date>,
        comparison: Option<(Date, Date)>,
    ) -> Option<(Date, Date)> {
        let period = match self {
            Self::Day => return Some((today.yesterday().ok()?, today)),
            Self::Week => HoldingPeriod::Week,
            Self::Month => HoldingPeriod::Month,
            Self::Quarter => HoldingPeriod::Quarter,
            Self::YearToDate => HoldingPeriod::YearToDate,
            Self::Year => return Some((today.saturating_sub(Span::new().days(365)), today)),
            Self::All => return Some((first_record.unwrap_or(today).min(today), today)),
            Self::Comparison => return comparison.filter(|(from, to)| from <= to && *to <= today),
        };
        Some((period.expected_start(today)?, today))
    }

    pub(crate) fn check_day(
        self,
        today: Date,
        comparison: Option<(Date, Date)>,
        day: Date,
    ) -> Result<(), String> {
        // Actual first-record date is native truth; All has no earlier bound
        // at the wire boundary, but all supplied dates still end at today.
        let (from, to) = self
            .bounds(today, Some(Date::MIN), comparison)
            .ok_or("history comparison requires exact invocation range")?;
        if !(from..=to).contains(&day) {
            return Err("history day exceeds selected period".into());
        }
        Ok(())
    }
}

pub(crate) fn asset_history_route_params(
    params: &BTreeMap<String, RouteParam>,
) -> Option<Option<(Date, Date)>> {
    if params.len() != 2 {
        return None;
    }
    let (RouteParam::Text(from), RouteParam::Text(to)) = (params.get("from")?, params.get("to")?)
    else {
        return None;
    };
    if from.is_empty() && to.is_empty() {
        return Some(None);
    }
    let (from, to) = (civil(from)?, civil(to)?);
    (from <= to).then_some(Some((from, to)))
}

pub fn asset_history_params(
    params: &BTreeMap<String, RouteParam>,
    today: Date,
) -> Option<Option<(Date, Date)>> {
    asset_history_route_params(params).filter(|span| span.is_none_or(|(_, to)| to <= today))
}

/// Carry both the actual observation and the same preset that supplied it.
pub fn asset_history_cursor(
    params: &BTreeMap<String, RouteParam>,
    today: Date,
) -> Option<(Date, AssetHistoryPeriod)> {
    let RouteParam::Text(day) = params.get("day")? else {
        return None;
    };
    let day = civil(day)?;
    // A provider can expose a stand-alone day or a day within a named preset.
    let period: AssetHistoryPeriod = match (params.len(), params.get("period")) {
        (1, None) => AssetHistoryPeriod::All,
        (2, Some(RouteParam::Text(value))) => {
            serde_json::from_value(serde_json::Value::String(value.clone())).ok()?
        }
        _ => return None,
    };
    if period == AssetHistoryPeriod::Day {
        return None;
    }
    period.check_day(today, None, day).ok()?;
    Some((day, period))
}

pub(crate) fn asset_history_scope(
    manifest: &Manifest,
    scope: &Scope,
    today: Date,
) -> Option<Option<(Date, Date)>> {
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    if manifest.entry_point(EntryPointKind::AssetHistory) == Some(route.as_str()) {
        return asset_history_params(params, today);
    }
    if manifest.entry_point(EntryPointKind::AssetHistoryAt) == Some(route.as_str()) {
        return asset_history_cursor(params, today).map(|_| None);
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetHistoryGap {
    pub kind: String,
    #[serde(deserialize_with = "required_nullable")]
    pub currency: Option<String>,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetHistoryResult {
    pub currency: crate::ReviewCurrency,
    pub day: String,
    pub period: AssetHistoryPeriod,
    pub from: String,
    pub to: String,
    #[serde(deserialize_with = "required_nullable")]
    pub first_record: Option<String>,
    pub points: Page<PortfolioHistoryPoint>,
    /// Up to 90 complete samples, separated by actual missing observations.
    pub trend: Vec<PortfolioHistoryPoint>,
    /// The actual observation selected on Assets, even if absent from the
    /// sampled plot or incomplete. It does not replace either endpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<PortfolioHistoryPoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub baseline: Option<PortfolioHistoryPoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub latest: Option<PortfolioHistoryPoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub change_minor: Option<String>,
    pub complete_days: u32,
    pub gaps: Page<AssetHistoryGap>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetHistoryDetail {
    pub kind: String,
    #[serde(deserialize_with = "required_nullable")]
    pub id: Option<String>,
    pub name: String,
    #[serde(deserialize_with = "required_nullable")]
    pub day: Option<String>,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvestmentPerformance {
    pub net_flow_minor: String,
    pub profit_minor: String,
    pub twr_tenths: String,
    pub drawdown_tenths: String,
    #[serde(deserialize_with = "required_nullable")]
    pub xirr_tenths: Option<String>,
    pub series: Vec<(String, Vec<String>)>,
    pub comparisons: Vec<(String, String, String)>,
    pub contributors: Vec<(String, String, String)>,
    pub largest: Vec<(String, String, String)>,
    pub closing_minor: String,
    pub daily: Vec<DailyProfit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DailyProfit {
    pub traded: bool,
    pub day: String,
    pub profit_minor: String,
    pub leaders: Vec<(String, String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetHistoryBreakdownResult {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exchange_currencies: Vec<String>,
    pub currency: crate::ReviewCurrency,
    /// Event categories on up to four observed days; no raw payees or postings.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub events: BTreeMap<String, Vec<String>>,
    #[serde(deserialize_with = "required_nullable")]
    pub performance: Option<InvestmentPerformance>,
    pub from: String,
    pub to: String,
    pub status: String,
    pub missing_currencies: Vec<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub start_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub end_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub change_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub contributions: Option<ReviewContributions>,
    pub details: Page<AssetHistoryDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AssetHistoryAction {
    ExchangeRate {
        period: AssetHistoryPeriod,
        end: String,
        currency: String,
    },
    OpenDay {
        period: AssetHistoryPeriod,
        end: String,
        day: String,
    },
    Refresh {
        period: AssetHistoryPeriod,
    },
    HistoricalRate {
        period: AssetHistoryPeriod,
        currency: String,
        from: String,
        to: String,
    },
    OpenHolding {
        period: AssetHistoryPeriod,
        end: String,
        id: String,
    },
    OpenTransaction {
        period: AssetHistoryPeriod,
        end: String,
        id: String,
        day: String,
    },
}

fn text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}
fn foreign(value: &str) -> bool {
    matches!(value, "HKD" | "USD")
}
fn missing(values: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    values
        .iter()
        .all(|value| foreign(value) && seen.insert(value))
}
fn amount(value: &str) -> Result<i64, String> {
    if !exact_integer(value) {
        return Err("invalid exact history amount".into());
    }
    value.parse().map_err(|_| "invalid history amount".into())
}
fn delta(start: Option<&str>, end: Option<&str>) -> Option<String> {
    end?.parse::<i64>()
        .ok()?
        .checked_sub(start?.parse::<i64>().ok()?)
        .map(|n| n.to_string())
}
fn point_day(point: &PortfolioHistoryPoint, from: Date, to: Date) -> Result<Date, String> {
    let day = civil(&point.day)
        .filter(|day| (from..=to).contains(day))
        .ok_or("history observation outside period")?;
    let valid = match point.status.as_str() {
        "complete" => {
            point.net_minor.as_deref().is_some_and(exact_integer)
                && point.missing_currencies.is_empty()
        }
        "missing-fx" => point.net_minor.is_none() && !point.missing_currencies.is_empty(),
        "unavailable" => point.net_minor.is_none() && point.missing_currencies.is_empty(),
        _ => false,
    };
    if !valid || !missing(&point.missing_currencies) {
        return Err("invalid history observation status".into());
    }
    Ok(day)
}

fn day_count(from: Date, to: Date) -> Result<u32, String> {
    let days = from
        .until(to)
        .map_err(|_| "invalid history interval")?
        .get_days();
    u32::try_from(days)
        .map_err(|_| "invalid history day count".into())
        .and_then(|days| {
            days.checked_add(1)
                .ok_or("history day count overflow".into())
        })
}
impl AssetHistoryResult {
    pub fn check(&self, today: &str, comparison: Option<(Date, Date)>) -> Result<(), String> {
        let today = civil(today).ok_or("invalid host day")?;
        let first_record = self
            .first_record
            .as_deref()
            .map(|date| {
                civil(date)
                    .filter(|day| *day <= today)
                    .ok_or("invalid first record date")
            })
            .transpose()?;
        let (from, to) = self
            .period
            .bounds(today, first_record, comparison)
            .ok_or("invalid history period")?;
        if self.day != today.to_string()
            || self.from != from.to_string()
            || self.to != to.to_string()
        {
            return Err("history result exceeds exact period".into());
        }
        self.points.check()?;
        self.gaps.check()?;
        let first = first_record
            .map(|day| day.max(from))
            .filter(|day| *day <= to);
        let total = first
            .map(|day| day_count(day, to))
            .transpose()?
            .unwrap_or(0);
        if self.points.total != total
            || self.complete_days > total
            || self.trend.len() > 180
            || self.trend.iter().filter(|p| p.net_minor.is_some()).count()
                != self.complete_days.min(90) as usize
            || self.gaps.total > total.saturating_sub(self.complete_days).saturating_mul(2)
        {
            return Err("history observation counts do not match interval".into());
        }
        let actual_day = first.unwrap_or(from);
        let mut known = BTreeMap::<Date, &PortfolioHistoryPoint>::new();
        for (i, point) in self.points.items.iter().enumerate() {
            let day = point_day(point, actual_day, to)?;
            let index = i64::from(self.points.offset) + i as i64;
            if to.checked_sub(Span::new().days(index)).ok() != Some(day) {
                return Err("history page not in exact newest-first order".into());
            }
            known.insert(day, point);
        }
        let mut previous: Option<&PortfolioHistoryPoint> = None;
        for point in &self.trend {
            let day = point_day(point, actual_day, to)?;
            if previous.is_some_and(|prev| prev.day >= point.day)
                || point.net_minor.is_none() && previous.is_none_or(|prev| prev.net_minor.is_none())
                || known.get(&day).is_some_and(|prior| *prior != point)
            {
                return Err(
                    "history trend is not actual ascending observations with distinct gaps".into(),
                );
            }
            previous = Some(point);
            known.insert(day, point);
        }
        if !matches!(
            self.period,
            AssetHistoryPeriod::Comparison | AssetHistoryPeriod::Day
        ) {
            if self.baseline.as_ref() != self.trend.first() {
                return Err("preset baseline is not first complete observation".into());
            }
        } else if self.baseline.as_ref().map(|p| p.day.clone()) != first.map(|day| day.to_string())
        {
            return Err("history baseline is not actual opening day".into());
        }
        if self.latest.as_ref().map(|p| p.day.clone()) != first.map(|_| to.to_string()) {
            return Err("history latest is not selected ending day".into());
        }
        for point in [&self.baseline, &self.latest, &self.cursor]
            .into_iter()
            .flatten()
        {
            let day = point_day(point, actual_day, to)?;
            if known.get(&day).is_some_and(|prior| *prior != point) {
                return Err("history endpoints disagree with page or trend".into());
            }
            known.insert(day, point);
        }
        if self.change_minor
            != delta(
                self.baseline.as_ref().and_then(|p| p.net_minor.as_deref()),
                self.latest.as_ref().and_then(|p| p.net_minor.as_deref()),
            )
            || known
                .values()
                .filter(|point| point.status == "complete")
                .count()
                > self.complete_days as usize
        {
            return Err("history change or complete count is invalid".into());
        }
        // Samples include the first and last complete observations, even
        // when the entire multi-year series does not fit in the trend.
        if known.values().find(|point| point.status == "complete") != self.trend.first().as_ref()
            || known
                .values()
                .rev()
                .find(|point| point.status == "complete")
                != self.trend.iter().rfind(|p| p.net_minor.is_some()).as_ref()
            || !self.trend.is_empty() && self.trend.last() != self.latest.as_ref()
        {
            return Err("history trend endpoints omit known complete observations".into());
        }
        let mut ranges = BTreeMap::<Option<&str>, Date>::new();
        let mut gap_spans = Vec::new();
        for gap in &self.gaps.items {
            let (start, end) = civil(&gap.from)
                .zip(civil(&gap.to))
                .ok_or("invalid history gap")?;
            let currency = gap.currency.as_deref();
            if start < actual_day
                || end > to
                || start > end
                || total == 0
                || !matches!(
                    (gap.kind.as_str(), currency),
                    ("missing-fx", Some("HKD" | "USD")) | ("unavailable", None)
                )
                || ranges.get(&currency).is_some_and(|previous| {
                    start <= *previous || previous.tomorrow().ok() == Some(start)
                })
            {
                return Err("invalid or overlapping history gap".into());
            }
            if self.trend.windows(2).any(|pair| {
                pair[0].net_minor.is_some()
                    && pair[1].net_minor.is_some()
                    && pair[0].day < gap.from
                    && gap.to < pair[1].day
            }) {
                return Err("history trend crosses a known gap".into());
            }
            for (_, point) in known.range(start..=end) {
                if currency
                    .is_some_and(|value| !point.missing_currencies.iter().any(|c| c == value))
                    || currency.is_none() && point.status != "unavailable"
                {
                    return Err("history gap disagrees with actual observation".into());
                }
            }
            if gap_spans
                .iter()
                .any(|(start2, end2, currency2): &(Date, Date, Option<&str>)| {
                    start <= *end2 && *start2 <= end && (currency.is_none() || currency2.is_none())
                })
            {
                return Err("unavailable and missing-FX gap spans overlap".into());
            }
            gap_spans.push((start, end, currency));
            ranges.insert(currency, end);
        }
        if self.gaps.offset == 0 && self.gaps.total == self.gaps.items.len() as u32 {
            // Union overlapping currency gaps without double counting days or
            // allocating every calendar day of a potentially long history.
            gap_spans.sort_unstable_by_key(|(from, _, _)| *from);
            let mut union: Vec<(Date, Date)> = Vec::new();
            for (start, end, _) in &gap_spans {
                if let Some((_, last)) = union.last_mut()
                    && (*start <= *last || last.tomorrow().ok() == Some(*start))
                {
                    *last = (*last).max(*end);
                } else {
                    union.push((*start, *end));
                }
            }
            let missing_days = union.into_iter().try_fold(0u32, |count, (start, end)| {
                let days = day_count(start, end)?;
                count
                    .checked_add(days)
                    .ok_or_else(|| "history gap day count overflow".to_owned())
            })?;
            if missing_days != total - self.complete_days {
                return Err("history gap total does not match missing observations".into());
            }
            for (day, point) in known {
                if point.status == "unavailable"
                    && !gap_spans.iter().any(|(start, end, currency)| {
                        currency.is_none() && (*start..=*end).contains(&day)
                    })
                    || point.missing_currencies.iter().any(|missing| {
                        !gap_spans.iter().any(|(start, end, currency)| {
                            *currency == Some(missing.as_str()) && (*start..=*end).contains(&day)
                        })
                    })
                {
                    return Err("history gap list omits a known missing day".into());
                }
            }
        }
        Ok(())
    }
}

impl AssetHistoryBreakdownResult {
    pub fn check(&self, today: Date) -> Result<(), String> {
        let (from, to) = civil(&self.from)
            .zip(civil(&self.to))
            .ok_or("invalid breakdown span")?;
        if from > to
            || to > today
            || !missing(&self.missing_currencies)
            || !missing(&self.exchange_currencies)
        {
            return Err("invalid breakdown interval or currencies".into());
        }
        if self.events.len() > 4
            || self.events.iter().any(|(day, kinds)| {
                !civil(day).is_some_and(|d| d > from && d <= to)
                    || kinds.is_empty()
                    || kinds.len() > 6
                    || kinds.iter().any(|kind| {
                        !matches!(
                            kind.as_str(),
                            "income" | "spending" | "trade" | "dividend" | "opening" | "adjustment"
                        )
                    })
            })
        {
            return Err("invalid asset event day".into());
        }
        if let Some(p) = &self.performance {
            if from == to
                || p.comparisons.len() > 12
                || !(-1000..=0).contains(&amount(&p.drawdown_tenths)?)
                || amount(&p.twr_tenths)? < -1000
            {
                return Err("invalid performance".into());
            }
            if !(2..=60).contains(&p.series.len())
                || p.series[0].0 != self.from
                || p.series[0].1.iter().any(|v| v != "0")
                || p.series.last().is_none_or(|(day, values)| {
                    day != &self.to
                        || values.first() != Some(&p.twr_tenths)
                        || values.iter().skip(1).ne(p.comparisons.iter().map(|v| &v.1))
                })
                || p.series.windows(2).any(|w| w[0].0 >= w[1].0)
                || p.series.iter().any(|(day, row)| {
                    civil(day).is_none()
                        || row.len() != p.comparisons.len() + 1
                        || row.iter().any(|v| !amount(v).is_ok_and(|v| v >= -1000))
                })
            {
                return Err("invalid performance series".into());
            }
            let check_rank = |rows: &[(String, String, String)],
                              limit: usize,
                              positive: bool|
             -> Result<(), String> {
                let mut last = u64::MAX;
                if rows.len() > limit {
                    return Err("too many performance rows".into());
                }
                let mut ids = BTreeSet::new();
                for (name, value, id) in rows {
                    let n = amount(value)?;
                    if !valid_holding_detail_id(id)
                        || !ids.insert(id)
                        || name.trim().is_empty()
                        || name.len() > 256
                        || n == 0
                        || (positive && n < 0)
                        || n.unsigned_abs() > last
                    {
                        return Err("invalid performance rank".into());
                    }
                    last = n.unsigned_abs();
                }
                Ok(())
            };
            check_rank(&p.contributors, 12, false)?;
            check_rank(&p.largest, 3, true)?;
            let closing = amount(&p.closing_minor)?;
            let mut remaining = closing;
            for (_, value, _) in &p.largest {
                remaining = remaining
                    .checked_sub(amount(value)?)
                    .ok_or("invalid closing weights")?;
            }
            if remaining < 0 || (closing > 0 && p.largest.is_empty()) || p.daily.len() > 62 {
                return Err("invalid closing weights or calendar".into());
            }
            let mut last = from;
            for DailyProfit {
                traded: _,
                day,
                profit_minor: profit,
                leaders,
            } in &p.daily
            {
                let day = civil(day).ok_or("invalid performance day")?;
                if day <= last
                    || day > to
                    || to
                        .since(day)
                        .map_err(|_| "invalid performance day")?
                        .get_days()
                        >= 62
                {
                    return Err("invalid performance day".into());
                }
                last = day;
                amount(profit)?;
                check_rank(leaders, 3, false)?;
            }
            amount(&p.net_flow_minor)?;
            amount(&p.profit_minor)?;
            if let Some(x) = &p.xirr_tenths {
                amount(x)?;
            }
            let mut ids = BTreeSet::new();
            for (name, change, id) in &p.comparisons {
                if !valid_holding_detail_id(id)
                    || !ids.insert(id)
                    || name.is_empty()
                    || name.len() > 256
                    || amount(change)? < -1000
                {
                    return Err("invalid comparison".into());
                }
            }
        }
        self.details.check()?;
        for value in [&self.start_minor, &self.end_minor, &self.change_minor]
            .into_iter()
            .flatten()
        {
            amount(value)?;
        }
        match self.status.as_str() {
            "complete" => {
                let contribution = self
                    .contributions
                    .as_ref()
                    .ok_or("missing breakdown contributions")?;
                let values = [
                    &contribution.income_minor,
                    &contribution.spending_minor,
                    &contribution.investment_minor,
                    &contribution.openings_minor,
                    &contribution.adjustments_minor,
                    &contribution.exchange_minor,
                ];
                let sum = values.into_iter().try_fold(0i128, |sum, value| {
                    Ok::<_, String>(sum + i128::from(amount(value)?))
                })?;
                if from >= to
                    || !self.missing_currencies.is_empty()
                    || self.change_minor.is_none()
                    || self.change_minor
                        != delta(self.start_minor.as_deref(), self.end_minor.as_deref())
                    || sum != i128::from(amount(self.change_minor.as_deref().unwrap())?)
                {
                    return Err("breakdown contribution totals disagree".into());
                }
            }
            "opening" => {
                if from != to
                    || self.start_minor.is_none()
                    || self.start_minor != self.end_minor
                    || self.change_minor.as_deref() != Some("0")
                    || self.contributions.is_some()
                    || self.details.total != 0
                    || !self.missing_currencies.is_empty()
                {
                    return Err("invalid opening observation".into());
                }
            }
            "missing-fx" | "unavailable" => {
                if self.change_minor.is_some()
                    || self.contributions.is_some()
                    || self.details.total != 0
                    || (self.status == "missing-fx") == self.missing_currencies.is_empty()
                {
                    return Err("incomplete breakdown cannot disclose attribution".into());
                }
            }
            _ => return Err("unknown breakdown status".into()),
        }
        let mut seen = BTreeSet::new();
        for detail in &self.details.items {
            amount(&detail.minor)?;
            let valid = match detail.kind.as_str() {
                "holding" => {
                    detail.id.as_deref().is_none_or(valid_holding_detail_id) && detail.day.is_none()
                }
                "opening" | "adjustment" | "income" | "spending" => {
                    detail.id.as_deref().is_some_and(valid_portfolio_id)
                        && detail
                            .day
                            .as_deref()
                            .and_then(civil)
                            .is_some_and(|day| day > from && day <= to)
                }
                _ => false,
            };
            if !valid || !text(&detail.name, 160) || !seen.insert((&detail.kind, &detail.id)) {
                return Err("invalid breakdown detail".into());
            }
        }
        Ok(())
    }
}

impl AssetHistoryAction {
    pub(crate) fn period(&self) -> AssetHistoryPeriod {
        match self {
            Self::ExchangeRate { period, .. }
            | Self::OpenDay { period, .. }
            | Self::Refresh { period }
            | Self::HistoricalRate { period, .. }
            | Self::OpenHolding { period, .. }
            | Self::OpenTransaction { period, .. } => *period,
        }
    }
    pub(crate) fn check(&self) -> Result<(), String> {
        match self {
            Self::Refresh {
                period: AssetHistoryPeriod::Week | AssetHistoryPeriod::Month,
            } => Err("short history refresh not supported".into()),
            Self::HistoricalRate {
                currency, from, to, ..
            } if !foreign(currency)
                || civil(from)
                    .zip(civil(to))
                    .is_none_or(|(first, last)| first > last) =>
            {
                Err("invalid historical rate gap".into())
            }
            Self::ExchangeRate { end, currency, .. }
                if civil(end).is_none() || !foreign(currency) =>
            {
                Err("Invalid exchange rate".into())
            }
            Self::OpenDay { end, day, .. }
                if civil(day).zip(civil(end)).is_none_or(|(d, e)| d > e) =>
            {
                Err("Invalid investment day".into())
            }
            Self::OpenHolding { id, end, .. }
                if !valid_holding_detail_id(id) || civil(end).is_none() =>
            {
                Err("invalid history holding target".into())
            }
            Self::OpenTransaction { id, day, end, .. }
                if !valid_portfolio_id(id)
                    || civil(day)
                        .zip(civil(end))
                        .is_none_or(|(day, end)| day > end) =>
            {
                Err("invalid history transaction target".into())
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn check_scope(
        &self,
        today: Date,
        comparison: Option<(Date, Date)>,
    ) -> Result<(), String> {
        match self {
            Self::Refresh { period } => period
                .bounds(today, None, comparison)
                .map(|_| ())
                .ok_or("comparison has no exact scope".into()),
            Self::HistoricalRate {
                period, from, to, ..
            } => {
                period.check_day(today, comparison, civil(from).ok_or("invalid gap date")?)?;
                period.check_day(today, comparison, civil(to).ok_or("invalid gap date")?)
            }
            Self::ExchangeRate { period, end, .. } | Self::OpenHolding { period, end, .. } => {
                period.check_day(today, comparison, civil(end).ok_or("invalid end date")?)
            }
            Self::OpenDay { period, end, day }
            | Self::OpenTransaction {
                period, end, day, ..
            } => {
                period.check_day(
                    today,
                    comparison,
                    civil(day).ok_or("invalid transaction day")?,
                )?;
                period.check_day(today, comparison, civil(end).ok_or("invalid end date")?)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HistorySource {
    Income,
    Spending,
    Holding,
    Opening,
    Adjustment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetArchiveKind {
    ArchivedAccounts,
    ClosedHoldings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AssetArchiveRow {
    Account {
        id: String,
        name: String,
        currency: String,
        #[serde(deserialize_with = "required_nullable")]
        balance_minor: Option<String>,
        kind: String,
        purpose: String,
    },
    Holding {
        id: String,
        name: String,
        currency: String,
        closed_at: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetArchiveResult {
    pub kind: AssetArchiveKind,
    pub page: Page<AssetArchiveRow>,
}
impl AssetArchiveResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let today = civil(today).ok_or("invalid host day")?;
        self.page.check()?;
        let mut seen = BTreeSet::new();
        let mut previous = None;
        for row in &self.page.items {
            match row {
                AssetArchiveRow::Account {
                    id,
                    name,
                    currency,
                    balance_minor,
                    kind,
                    purpose,
                } if self.kind == AssetArchiveKind::ArchivedAccounts => {
                    if !own_account(id, currency)
                        || !text(name, 40)
                        || !text(purpose, 160)
                        || id.split_once(':').is_none_or(|(prefix, account)| {
                            account != name
                                || !matches!(
                                    (prefix.starts_with("资产"), kind.as_str()),
                                    (true, "asset") | (false, "liability")
                                )
                        })
                        || balance_minor
                            .as_deref()
                            .is_some_and(|value| !exact_integer(value))
                        || !seen.insert(id)
                    {
                        return Err("invalid archived account".into());
                    }
                }
                AssetArchiveRow::Holding {
                    id,
                    name,
                    currency,
                    closed_at,
                } if self.kind == AssetArchiveKind::ClosedHoldings => {
                    let closed = closed_at
                        .parse::<DateTime>()
                        .map_err(|_| "invalid closed holding date")?;
                    if !valid_holding_detail_id(id)
                        || !text(name, 40)
                        || !matches!(currency.as_str(), "CNY" | "USD" | "HKD")
                        || closed.to_string() != *closed_at
                        || closed.date() > today
                        || previous.is_some_and(|prior| prior < closed)
                        || !seen.insert(id)
                    {
                        return Err("invalid closed holding".into());
                    }
                    previous = Some(closed);
                }
                _ => return Err("archive row does not match selected kind".into()),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Inputs, PageRequest, Permission, Query};
    use serde_json::json;

    #[test]
    fn the_day_period_spans_yesterday_to_today() {
        let today = jiff::civil::date(2026, 12, 1);
        assert_eq!(
            AssetHistoryPeriod::Day.bounds(today, None, None),
            Some((jiff::civil::date(2026, 11, 30), today))
        );
        assert_eq!(
            serde_json::to_value(AssetHistoryPeriod::Day).unwrap(),
            json!("day")
        );
        assert!(
            AssetHistoryPeriod::Day
                .check_day(today, None, jiff::civil::date(2026, 11, 29))
                .is_err()
        );
    }

    fn manifest() -> Manifest {
        Manifest::parse(
            r#"{
            "id":"asset-test","name":"Asset Test","version":"1.0.0","api":"4",
            "slots":["extension-page"],"page_tab":"assets",
            "permissions":["read-asset-history","read-portfolio"],
            "entry_points":[{"kind":"asset-history","route":"history"},
                {"kind":"asset-history-at","route":"history-at"}],
            "routes":[{"id":"history","title":"History","params":{"from":"text","to":"text"}},
                {"id":"history-at","title":"History","params":{"day":"day","period":"text"}}]
        }"#,
        )
        .unwrap()
    }
    fn history_scope(from: &str, to: &str) -> Scope {
        Scope::Feature {
            route: "history".into(),
            params: BTreeMap::from([
                ("from".into(), RouteParam::Text(from.into())),
                ("to".into(), RouteParam::Text(to.into())),
            ]),
        }
    }
    fn inputs(scope: Scope) -> Inputs {
        Inputs {
            today: "2026-12-06".into(),
            scope,
            ..Default::default()
        }
    }
    fn page() -> PageRequest {
        PageRequest {
            offset: 0,
            limit: 16,
        }
    }
    #[test]
    fn semantic_entries_require_declared_grants_and_distinct_routes() {
        let mut manifest = manifest();
        manifest
            .permissions
            .retain(|p| *p != Permission::ReadAssetHistory);
        assert!(manifest.check().is_err());
        let mut manifest = self::manifest();
        manifest.entry_points[1].route = manifest.entry_points[0].route.clone();
        assert!(manifest.check().is_err());
    }

    #[test]
    fn itemized_breakdowns_stay_in_the_chosen_analysis_and_date_order() {
        let m = manifest();
        let owner = inputs(history_scope("", ""));
        let tab = inputs(Scope::Tab {
            tab: crate::PageTab::Assets,
        });
        let breakdown = |from: &str, end: &str, to: &str| Query::AssetHistoryBreakdown {
            period: AssetHistoryPeriod::Comparison,
            currency: Default::default(),
            range: Some(AssetRange {
                from: from.into(),
                to: to.into(),
            }),
            end: end.into(),
            source: Some(HistorySource::Income),
            page: page(),
        };
        let first = "2026-12-01";
        let last = "2026-12-04";
        let valid = breakdown(first, last, last);
        assert!(valid.check_context(&m, &m.permissions, &owner).is_ok());
        assert!(valid.check_context(&m, &m.permissions, &tab).is_err());
        assert!(
            breakdown(first, &owner.today, last)
                .check_context(&m, &m.permissions, &owner)
                .is_err()
        );
        assert!(
            breakdown(last, last, first)
                .check_context(&m, &m.permissions, &owner)
                .is_err()
        );
        assert!(
            breakdown(first, last, "2026-12-07")
                .check_context(&m, &m.permissions, &owner)
                .is_err()
        );
    }

    #[test]
    fn the_assets_tab_reads_only_cursors_within_presets_and_pages_only_today() {
        let manifest = manifest();
        let grant = [Permission::ReadAssetHistory];
        let tab = Scope::Tab {
            tab: crate::PageTab::Assets,
        };
        let today = inputs(tab.clone()).today;
        let breakdown = |period, end: &str| Query::AssetHistoryBreakdown {
            range: None,
            source: None,
            currency: Default::default(),
            period,
            end: end.into(),
            page: page(),
        };
        let day = breakdown(AssetHistoryPeriod::Day, &today);
        assert!(
            day.check_context(&manifest, &grant, &inputs(tab.clone()))
                .is_ok()
        );
        assert!(
            day.check_context(&manifest, &grant, &inputs(Scope::Page))
                .is_ok()
        );
        assert!(
            day.check_context(
                &manifest,
                &[Permission::ReadPortfolio],
                &inputs(tab.clone())
            )
            .is_err()
        );
        assert!(
            breakdown(AssetHistoryPeriod::Day, "2026-12-01")
                .check_context(&manifest, &grant, &inputs(tab.clone()))
                .is_err()
        );
        assert!(
            breakdown(AssetHistoryPeriod::Week, &today)
                .check_context(&manifest, &grant, &inputs(tab.clone()))
                .is_ok()
        );
        assert!(
            breakdown(AssetHistoryPeriod::Comparison, &today)
                .check_context(&manifest, &grant, &inputs(tab))
                .is_err()
        );
        let assets = inputs(Scope::Tab {
            tab: crate::PageTab::Assets,
        });
        for (end, valid) in [
            ("2026-11-28", false),
            ("2026-12-02", true),
            ("2026-12-07", false),
        ] {
            assert_eq!(
                breakdown(AssetHistoryPeriod::Week, end)
                    .check_context(&manifest, &grant, &assets)
                    .is_ok(),
                valid
            );
        }
        let records = Scope::Tab {
            tab: crate::PageTab::Records,
        };
        assert!(
            day.check_context(&manifest, &grant, &inputs(records))
                .is_err()
        );
    }

    #[test]
    fn asset_analysis_draft_needs_both_grants_and_a_non_future_interval() {
        let manifest = manifest();
        let tab = inputs(Scope::Tab {
            tab: crate::PageTab::Assets,
        });
        let grants = [Permission::ReadAssetHistory, Permission::ReadPortfolio];
        let ask = |from: &str, to: &str| Command::AskAsset {
            question: crate::AssetQuestion::Change {},
            currency: Default::default(),
            from: from.into(),
            to: to.into(),
        };
        let valid = ask("2026-12-01", &tab.today);
        assert!(valid.check_context(&manifest, &grants, &tab).is_ok());
        for permission in grants {
            assert!(valid.check_context(&manifest, &[permission], &tab).is_err());
        }
        assert!(
            valid
                .check_context(&manifest, &grants, &inputs(Scope::Page))
                .is_err()
        );
        assert!(
            ask("2026-12-01", "2026-12-02")
                .check_context(&manifest, &grants, &tab)
                .is_ok()
        );
        assert!(
            ask("2026-12-01", "2026-12-07")
                .check_context(&manifest, &grants, &tab)
                .is_err()
        );
        assert!(
            ask("2026-12-07", &tab.today)
                .check_context(&manifest, &grants, &tab)
                .is_err()
        );
    }

    #[test]
    fn cursor_opens_full_history_and_explains_the_range_it_shows() {
        let manifest = manifest();
        let grant = [Permission::ReadAssetHistory];
        let full = Query::AssetHistory {
            range: None,
            currency: Default::default(),
            period: AssetHistoryPeriod::All,
            page: page(),
            gaps: page(),
        };
        let cursor = |day: &str| {
            inputs(Scope::Feature {
                route: "history-at".into(),
                params: BTreeMap::from([
                    ("day".into(), RouteParam::Text(day.into())),
                    ("period".into(), RouteParam::Text("all".into())),
                ]),
            })
        };
        let day = cursor("2026-12-03");
        full.check_context(&manifest, &grant, &day).unwrap();
        assert!(full.check_context(&manifest, &[], &day).is_err());
        for invalid in ["", "2026-02-29", "2026-12-07"] {
            assert!(
                full.check_context(&manifest, &grant, &cursor(invalid))
                    .is_err()
            );
        }
        // The same frame explains the range it shows, and nothing outside it.
        let details = |period, end: &str| Query::AssetHistoryBreakdown {
            range: None,
            source: None,
            currency: Default::default(),
            period,
            end: end.into(),
            page: page(),
        };
        details(AssetHistoryPeriod::All, "2026-12-04")
            .check_context(&manifest, &grant, &day)
            .unwrap();
        assert!(
            details(AssetHistoryPeriod::Comparison, "2026-12-04")
                .check_context(&manifest, &grant, &day)
                .is_err()
        );
        assert!(
            details(AssetHistoryPeriod::All, "2026-12-04")
                .check_context(&manifest, &[], &day)
                .is_err()
        );
    }

    #[test]
    fn history_is_separately_granted_and_requires_exact_semantic_scope() {
        let manifest = manifest();
        let grant = [Permission::ReadAssetHistory];
        let comparison = Query::AssetHistory {
            range: None,
            currency: Default::default(),
            period: AssetHistoryPeriod::Comparison,
            page: page(),
            gaps: page(),
        };
        let standard = Query::AssetHistory {
            range: None,
            currency: Default::default(),
            period: AssetHistoryPeriod::All,
            page: page(),
            gaps: page(),
        };
        for (scope, valid, has_comparison) in [
            (history_scope("", ""), true, false),
            (history_scope("2026-01-02", "2026-12-03"), true, true),
            (history_scope("2026-01-02", "2026-12-07"), false, false),
            (history_scope("", "2026-12-06"), false, false),
            (history_scope("2026-12-06", "2026-12-05"), false, false),
            (Scope::Page, false, false),
            (
                Scope::Tab {
                    tab: crate::PageTab::Assets,
                },
                true,
                false,
            ),
            (
                Scope::Tab {
                    tab: crate::PageTab::Today,
                },
                false,
                false,
            ),
        ] {
            let inputs = inputs(scope);
            assert_eq!(
                standard.check_context(&manifest, &grant, &inputs).is_ok(),
                valid
            );
            assert_eq!(
                comparison.check_context(&manifest, &grant, &inputs).is_ok(),
                has_comparison
            );
            assert!(
                standard
                    .check_context(&manifest, &[Permission::ReadPortfolio], &inputs)
                    .is_err()
            );
        }
        let month = Query::AssetHistory {
            range: None,
            currency: Default::default(),
            period: AssetHistoryPeriod::Month,
            page: page(),
            gaps: page(),
        };
        let tab = inputs(Scope::Tab {
            tab: crate::PageTab::Assets,
        });
        assert!(month.check_context(&manifest, &grant, &tab).is_err());
        let inputs = inputs(history_scope("2026-12-02", "2026-12-04"));
        let bad = Query::AssetHistoryBreakdown {
            range: None,
            source: None,
            currency: Default::default(),
            period: AssetHistoryPeriod::Comparison,
            end: "2026-12-05".into(),
            page: page(),
        };
        assert!(bad.check_context(&manifest, &grant, &inputs).is_err());
        let target = AssetHistoryAction::HistoricalRate {
            period: AssetHistoryPeriod::Comparison,
            currency: "USD".into(),
            from: "2026-12-01".into(),
            to: "2026-12-04".into(),
        };
        assert!(
            Command::AssetHistoryAction {
                range: None,
                currency: Default::default(),
                target
            }
            .check_context(&manifest, &grant, &inputs)
            .is_err()
        );
    }

    #[test]
    fn estimate_pages_keep_missing_opening_and_actual_complete_dates() {
        // A daily estimate can be incomplete without discarding later usable
        // values, and cannot substitute a partial sum for missing FX.
        let sample = json!({
            "currency":"CNY","day":"2026-12-06","period":"comparison","from":"2026-12-02","to":"2026-12-04","first_record":"2026-12-03",
            "points":{"offset":0,"limit":16,"total":2,"items":[
                {"day":"2026-12-04","net_minor":"9007199254740993","missing_currencies":[],"status":"complete"},
                {"day":"2026-12-03","net_minor":null,"missing_currencies":["USD"],"status":"missing-fx"}
            ]},
            "trend":[{"day":"2026-12-04","net_minor":"9007199254740993","missing_currencies":[],"status":"complete"}],
            "baseline":{"day":"2026-12-03","net_minor":null,"missing_currencies":["USD"],"status":"missing-fx"},
            "latest":{"day":"2026-12-04","net_minor":"9007199254740993","missing_currencies":[],"status":"complete"},
            "change_minor":null,"complete_days":1,
            "gaps":{"offset":0,"limit":16,"total":1,"items":[{"kind":"missing-fx","currency":"USD","from":"2026-12-03","to":"2026-12-03"}]}
        });
        let comparison = Some(("2026-12-02".parse().unwrap(), "2026-12-04".parse().unwrap()));
        let result: AssetHistoryResult = serde_json::from_value(sample.clone()).unwrap();
        result.check("2026-12-06", comparison).unwrap();
        assert!(result.check("2026-12-06", None).is_err());
        for (pointer, value) in [
            ("/points/items/1/net_minor", json!("100")),
            ("/points/items/1/day", json!("2026-12-02")),
            ("/change_minor", json!("0")),
            ("/gaps/items/0/currency", json!("HKD")),
            ("/first_record", json!("2026-12-02")),
            ("/complete_days", json!(2)),
            ("/baseline", sample["latest"].clone()),
            ("/gaps", json!({"offset":0,"limit":16,"total":0,"items":[]})),
        ] {
            let mut changed = sample.clone();
            *changed.pointer_mut(pointer).unwrap() = value;
            let result: AssetHistoryResult = serde_json::from_value(changed).unwrap();
            assert!(result.check("2026-12-06", comparison).is_err(), "{pointer}");
        }
    }

    #[test]
    fn breakdown_checks_exact_conserved_change_and_detail_members() {
        let sample = json!({
            "currency":"CNY","from":"2026-12-01","to":"2026-12-04","status":"complete","missing_currencies":[],
            "start_minor":"9007199254740993","end_minor":"9007199254741003","change_minor":"10",
            "contributions":{"income_minor":"20","spending_minor":"-10","investment_minor":"2","openings_minor":"0","adjustments_minor":"-2","exchange_minor":"0"},
            "performance":null, "details":{"offset":0,"limit":16,"total":2,"items":[
                {"kind":"holding","id":"holding-a","name":"Fund","day":null,"minor":"2"},
                {"kind":"adjustment","id":"record-a","name":"Correction","day":"2026-12-04","minor":"-2"}
            ]}
        });
        let today = "2026-12-06".parse().unwrap();
        let result: AssetHistoryBreakdownResult = serde_json::from_value(sample.clone()).unwrap();
        result.check(today).unwrap();
        for (pointer, value) in [
            ("/change_minor", json!("0")),
            ("/contributions/income_minor", json!("9007199254741003")),
            ("/details/items/1/day", json!("2026-12-01")),
            ("/status", json!("unavailable")),
        ] {
            let mut changed = sample.clone();
            *changed.pointer_mut(pointer).unwrap() = value;
            let result: AssetHistoryBreakdownResult = serde_json::from_value(changed).unwrap();
            assert!(result.check(today).is_err(), "{pointer}");
        }
    }

    #[test]
    fn archives_belong_to_the_assets_page_and_its_portfolio_grant() {
        let manifest = manifest();
        let grant = [Permission::ReadPortfolio];
        let assets = inputs(Scope::Tab {
            tab: crate::PageTab::Assets,
        });
        for kind in [
            AssetArchiveKind::ArchivedAccounts,
            AssetArchiveKind::ClosedHoldings,
        ] {
            let query = Query::AssetArchive { kind, page: page() };
            assert!(query.check_context(&manifest, &grant, &assets).is_ok());
            for scope in [Scope::Page, history_scope("", "")] {
                assert!(
                    query
                        .check_context(&manifest, &grant, &inputs(scope))
                        .is_err()
                );
            }
            assert!(
                query
                    .check_context(&manifest, &[Permission::ReadAssetHistory], &assets)
                    .is_err()
            );
        }
        let archive: AssetArchiveResult = serde_json::from_value(json!({
                "kind":"archived-accounts","page":{"offset":0,"limit":16,"total":1,"items":[{"type":"account","id":"负债/HKD:Card","name":"Card","currency":"HKD","balance_minor":"-9007199254740993","kind":"liability","purpose":"Credit card"}]}
            })).unwrap();
        archive.check(&assets.today).unwrap();
    }
}
