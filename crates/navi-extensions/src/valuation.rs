//! Read-only local valuation archive. The native repositories own observations,
//! revisions and valuation calculations; the kernel bounds their wire projection.
use std::collections::{BTreeMap, BTreeSet};

use jiff::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

use crate::{
    EntryPointKind, HoldingPeriod, Manifest, Page, RouteParam, Scope,
    holding_detail::valid_holding_detail_id,
    io::{civil, exact_integer, required_nullable},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PriceMode {
    Line,
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PricePeriod {
    Week,
    Month,
    Quarter,
    HalfYear,
    Year,
    YearToDate,
    All,
}

impl PricePeriod {
    pub fn start(self, today: Date) -> Option<Date> {
        let period = match self {
            Self::Week => HoldingPeriod::Week,
            Self::Month => HoldingPeriod::Month,
            Self::Quarter => HoldingPeriod::Quarter,
            Self::HalfYear => {
                return Some(
                    today
                        .checked_sub(jiff::Span::new().months(6))
                        .and_then(Date::tomorrow)
                        .unwrap_or(Date::MIN),
                );
            }
            Self::Year => HoldingPeriod::Year,
            Self::YearToDate => HoldingPeriod::YearToDate,
            Self::All => HoldingPeriod::All,
        };
        period.expected_start(today)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceBucket {
    pub first: String,
    pub sessions: u32,
    pub partial: bool,
}

/// Canonical listing metadata, never a position or a trade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationInstrument {
    pub id: String,
    pub name: String,
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub symbol: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub market: Option<String>,
    pub recent: Vec<RecentPrice>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecentPrice {
    pub day: String,
    pub price_scaled: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationSecuritiesResult {
    pub page: Page<ValuationInstrument>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationSample {
    pub bucket: Option<PriceBucket>,
    pub day: String,
    pub price_scaled: String,
    #[serde(deserialize_with = "required_nullable")]
    pub source: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub previous: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub next: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub bar: Option<ValuationBar>,
    pub versions: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationSeriesResult {
    pub instrument: ValuationInstrument,
    pub period: PricePeriod,
    pub mode: PriceMode,
    pub candles: bool,
    pub has_bars: bool,
    pub refresh: Option<ValuationRateStatus>,
    pub count: u32,
    pub total: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub selected: Option<String>,
    pub points: Vec<ValuationSample>,
}

impl ValuationInstrument {
    fn check(&self, today: &str) -> Result<(), String> {
        check_security(Some(&self.id))?;
        if !bounded_text(&self.name, 160)
            || !matches!(self.currency.as_str(), "CNY" | "USD" | "HKD")
            || self.recent.len() > 30
            || self.symbol.is_some() != self.market.is_some()
        {
            return Err("invalid valuation instrument".into());
        }
        if let (Some(market), Some(symbol)) = (&self.market, &self.symbol) {
            ValuationCloseKey {
                market: market.clone(),
                symbol: symbol.clone(),
                currency: self.currency.clone(),
                day: today.into(),
            }
            .check()?;
        }
        let mut last = None;
        for point in &self.recent {
            let day = civil(&point.day).ok_or("invalid quote date")?;
            if amount(&point.price_scaled)? <= 0 || Some(day) > civil(today) || last >= Some(day) {
                return Err("invalid recent quote".into());
            }
            last = Some(day);
        }
        Ok(())
    }
}
impl ValuationSecuritiesResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        self.page.check()?;
        let mut ids = BTreeSet::new();
        for instrument in &self.page.items {
            instrument.check(today)?;
            if !ids.insert(&instrument.id) {
                return Err("duplicate price instrument".into());
            }
        }
        Ok(())
    }
}

impl ValuationSeriesResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        self.instrument.check(today)?;
        if let Some(status) = &self.refresh {
            status.check()?;
        }
        let today = civil(today).ok_or("invalid valuation date")?;
        let from = self.period.start(today).unwrap_or(Date::MIN);
        let grouped = matches!(self.mode, PriceMode::Week | PriceMode::Month);
        if self.candles != (self.mode != PriceMode::Line)
            || self.count > self.total
            || self.points.len() != self.count.min(90) as usize
            || (self.candles && self.count > 60)
            || (self.selected.is_none() != self.points.is_empty())
            || self
                .selected
                .as_ref()
                .is_some_and(|d| !self.points.iter().any(|p| &p.day == d))
        {
            return Err("invalid valuation series window".into());
        }
        let mut last = None;
        for p in &self.points {
            let day = civil(&p.day).ok_or("invalid price date")?;
            if last >= Some(day)
                || day < from
                || day > today
                || amount(&p.price_scaled)? <= 0
                || p.source.as_ref().is_some_and(|s| !bounded_text(s, 80))
                || p.previous
                    .as_ref()
                    .is_some_and(|d| !civil(d).is_some_and(|d| d >= from && d < day))
                || p.next
                    .as_ref()
                    .is_some_and(|d| !civil(d).is_some_and(|d| d <= today && d > day))
                || grouped != p.bucket.is_some()
                || p.bucket.as_ref().is_some_and(|b| {
                    !(1..=31).contains(&b.sessions)
                        || civil(&b.first).is_none_or(|first| {
                            first < from
                                || first > day
                                || last >= Some(first)
                                || if self.mode == PriceMode::Week {
                                    first.iso_week_date().week() != day.iso_week_date().week()
                                        || first.iso_week_date().year()
                                            != day.iso_week_date().year()
                                } else {
                                    first.first_of_month() != day.first_of_month()
                                }
                        })
                })
                || (p.versions > 0) != (p.bar.is_some() && !grouped)
                || (self.candles && p.bar.is_none())
            {
                return Err("invalid valuation series point".into());
            }
            if let Some(bar) = &p.bar {
                bar.check()?;
                if !self.has_bars
                    || self.instrument.symbol.is_none()
                    || (self.candles
                        && (p.price_scaled != bar.close_scaled
                            || p.source.as_ref() != Some(&bar.provider)))
                {
                    return Err("invalid candle source".into());
                }
            }
            last = Some(day);
        }
        Ok(())
    }
}

/// The maximum page+trend includes 108 observed rates (2 current, 16 page,
/// 90 trend) with at most 640 UTF-8 bytes of source each, 16 affected rows
/// with 640-byte names, and bounded date/status/page metadata (< 90 KiB).
pub const MAX_VALUATION_RATES_RESULT_BYTES: usize = 96 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationRatePoint {
    pub day: String,
    pub rate_scaled: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationRateStatus {
    pub state: String,
    #[serde(deserialize_with = "required_nullable")]
    pub failed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationRateCurrent {
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub rate: Option<ValuationRatePoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub status: Option<ValuationRateStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationAffected {
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationRatesResult {
    pub day: String,
    pub currency: String,
    pub period: HoldingPeriod,
    pub from: String,
    pub to: String,
    pub current: Vec<ValuationRateCurrent>,
    #[serde(deserialize_with = "required_nullable")]
    pub history_status: Option<ValuationRateStatus>,
    pub rates: Page<ValuationRatePoint>,
    pub trend: Vec<ValuationRatePoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub affected: Option<Page<ValuationAffected>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoricalRateGap {
    pub from: String,
    pub to: String,
}

/// Exact historical recovery scope, not the global valuation archive. Opening
/// and next observations are the only permitted evidence outside the interval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoricalRatesResult {
    pub currency: String,
    pub from: String,
    pub to: String,
    #[serde(deserialize_with = "required_nullable")]
    pub opening: Option<ValuationRatePoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub missing: Option<HistoricalRateGap>,
    pub rates: Page<ValuationRatePoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub next: Option<ValuationRatePoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub status: Option<ValuationRateStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationCloseKey {
    pub market: String,
    pub symbol: String,
    pub currency: String,
    pub day: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationBar {
    pub provider: String,
    pub open_scaled: String,
    pub high_scaled: String,
    pub low_scaled: String,
    pub close_scaled: String,
    #[serde(deserialize_with = "required_nullable")]
    pub volume: Option<String>,
    pub fetched_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationCloseGroup {
    pub key: ValuationCloseKey,
    pub latest: ValuationBar,
    pub version_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationClosesResult {
    #[serde(deserialize_with = "required_nullable")]
    pub security: Option<String>,
    pub page: Page<ValuationCloseGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationCloseVersionsResult {
    #[serde(deserialize_with = "required_nullable")]
    pub security: Option<String>,
    pub group: ValuationCloseKey,
    pub page: Page<ValuationBar>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationChange {
    pub id: String,
    pub kind: String,
    #[serde(deserialize_with = "required_nullable")]
    pub security: Option<String>,
    pub name: String,
    #[serde(deserialize_with = "required_nullable")]
    pub currency: Option<String>,
    pub day: String,
    pub received_at: String,
    pub value_scaled: String,
    #[serde(deserialize_with = "required_nullable")]
    pub source: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub symbol: Option<String>,
    pub previous_binding: bool,
    pub baseline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuationChangesResult {
    #[serde(deserialize_with = "required_nullable")]
    pub security: Option<String>,
    pub page: Page<ValuationChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ValuationAction {
    BindListing {},
    RefreshPrices {},
    ChartMode {
        mode: PriceMode,
    },
    EditPrice {
        day: String,
    },
    EditRate {
        currency: String,
        day: String,
    },
    RetryRate {
        currency: String,
    },
    RefreshRates {
        currency: String,
        period: HoldingPeriod,
    },
    EditHistoricalRate {
        day: String,
    },
    RetryHistoricalRate {},
}

pub(crate) fn valid_rate_currency(value: &str) -> bool {
    matches!(value, "USD" | "HKD")
}

pub(crate) fn check_security(value: Option<&str>) -> Result<(), String> {
    if value.is_some_and(|id| !valid_holding_detail_id(id)) {
        return Err("invalid valuation security identity".into());
    }
    Ok(())
}

/// Empty string is the global archive, never an implicit wildcard on a
/// security-specific route. Currency and section are initial navigation hints.
pub(crate) fn valuation_feature_scope<'a>(
    manifest: &Manifest,
    scope: &'a Scope,
) -> Option<&'a str> {
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    if manifest.entry_point(EntryPointKind::ValuationMaintenance) != Some(route.as_str()) {
        return None;
    }
    valuation_route_security(params)
}

pub(crate) fn valuation_route_security(params: &BTreeMap<String, RouteParam>) -> Option<&str> {
    let text = |key| match params.get(key)? {
        RouteParam::Text(value) => Some(value.as_str()),
        _ => None,
    };
    let security = text("security")?;
    match params.len() {
        3 => {}
        5 => {
            let period = text("period")?;
            let cursor = text("cursor")?;
            if (!period.is_empty()
                && (security.is_empty()
                    || serde_json::from_value::<HoldingPeriod>(serde_json::Value::String(
                        period.into(),
                    ))
                    .is_err()))
                || (!cursor.is_empty() && (period.is_empty() || civil(cursor).is_none()))
            {
                return None;
            }
        }
        _ => return None,
    }
    let currency = text("currency")?;
    let section = text("section")?;
    if !matches!(section, "rates" | "closes" | "changes")
        || (!security.is_empty()
            && (!valid_holding_detail_id(security) || !currency.is_empty() || section == "rates"))
        || (!currency.is_empty() && (!valid_rate_currency(currency) || section != "rates"))
    {
        return None;
    }
    Some(security)
}

pub(crate) fn archive_params(
    params: &BTreeMap<String, RouteParam>,
) -> Option<(&str, Option<ValuationCloseKey>)> {
    let text = |key| match params.get(key)? {
        RouteParam::Text(s) => Some(s.as_str()),
        _ => None,
    };
    let security = text("security")?;
    if !security.is_empty() && !valid_holding_detail_id(security) {
        return None;
    }
    match params.len() {
        2 if matches!(text("section")?, "closes" | "changes") => Some((security, None)),
        5 => {
            let group = ValuationCloseKey {
                market: text("market")?.into(),
                symbol: text("symbol")?.into(),
                currency: text("currency")?.into(),
                day: text("day")?.into(),
            };
            group.check().ok()?;
            Some((security, Some(group)))
        }
        _ => None,
    }
}

pub(crate) fn archive_scope<'a>(
    manifest: &Manifest,
    scope: &'a Scope,
    versions: bool,
) -> Option<(&'a str, Option<ValuationCloseKey>)> {
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    let kind = if versions {
        EntryPointKind::CloseVersions
    } else {
        EntryPointKind::ValuationRecords
    };
    if manifest.entry_point(kind) != Some(route.as_str()) {
        return None;
    }
    archive_params(params).filter(|(_, group)| group.is_some() == versions)
}

pub(crate) fn valuation_security_scope(
    manifest: &Manifest,
    scope: &Scope,
    security: Option<&str>,
) -> bool {
    valuation_feature_scope(manifest, scope) == Some(security.unwrap_or("")) && security != Some("")
}

pub(crate) fn historical_rate_route_params(
    params: &BTreeMap<String, RouteParam>,
) -> Option<(&str, Date, Date)> {
    if params.len() != 3 {
        return None;
    }
    let text = |key| match params.get(key)? {
        RouteParam::Text(value) => Some(value.as_str()),
        _ => None,
    };
    let currency = text("currency")?;
    let from = civil(text("from")?)?;
    let to = civil(text("to")?)?;
    (valid_rate_currency(currency) && from <= to).then_some((currency, from, to))
}

/// Date-bound historical route parameters, reused by the native dispatch.
pub fn historical_rate_params(
    params: &BTreeMap<String, RouteParam>,
    today: Date,
) -> Option<(&str, Date, Date)> {
    let (currency, from, to) = historical_rate_route_params(params)?;
    (to <= today).then_some((currency, from, to))
}

/// Historical recovery queries and actions inherit the exact immutable route;
/// a script may neither supply a replacement currency nor widen the dates.
pub fn historical_rate_scope<'a>(
    manifest: &Manifest,
    scope: &'a Scope,
    today: Date,
) -> Option<(&'a str, Date, Date)> {
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    if manifest.entry_point(EntryPointKind::HistoricalRate) != Some(route.as_str()) {
        return None;
    }
    historical_rate_params(params, today)
}

fn amount(value: &str) -> Result<i64, String> {
    if !exact_integer(value) {
        return Err("invalid exact valuation amount".into());
    }
    value.parse().map_err(|_| "invalid valuation amount".into())
}

fn bounded_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn timestamp(value: &str) -> Result<Timestamp, String> {
    let at = value
        .parse::<Timestamp>()
        .map_err(|_| "invalid valuation timestamp")?;
    if at.to_string() != value {
        return Err("noncanonical valuation timestamp".into());
    }
    Ok(at)
}

impl ValuationRatePoint {
    fn check(&self, from: Date, to: Date) -> Result<Date, String> {
        let day = civil(&self.day)
            .filter(|day| *day >= from && *day <= to)
            .ok_or("rate observation outside interval")?;
        if amount(&self.rate_scaled)? <= 0 || !bounded_text(&self.source, 160) {
            return Err("invalid rate observation".into());
        }
        Ok(day)
    }
}

impl ValuationRateStatus {
    fn check(&self) -> Result<(), String> {
        match (self.state.as_str(), self.failed_at.as_deref()) {
            ("failed", Some(at)) => {
                timestamp(at)?;
            }
            ("loading" | "ready" | "empty", None) => {}
            _ => return Err("invalid rate status/provenance".into()),
        }
        Ok(())
    }
}

impl HistoricalRatesResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let today = civil(today).ok_or("invalid host day")?;
        let from = civil(&self.from).ok_or("invalid historical rate start")?;
        let to = civil(&self.to).ok_or("invalid historical rate end")?;
        if !valid_rate_currency(&self.currency) || from > to || to > today {
            return Err("invalid historical rate interval or currency".into());
        }
        self.rates.check()?;
        if let Some(status) = &self.status {
            status.check()?;
        }

        if let Some(opening) = &self.opening {
            opening.check(
                Date::MIN,
                from.yesterday()
                    .map_err(|_| "opening rate must precede interval")?,
            )?;
            if self.missing.is_some() {
                return Err("opening rate excludes a leading gap".into());
            }
        }
        if let Some(next) = &self.next {
            if self.opening.is_some() || self.rates.total != 0 {
                return Err("next rate is only evidence for an uncovered interval".into());
            }
            next.check(
                to.tomorrow()
                    .map_err(|_| "next rate must follow interval")?,
                today,
            )?;
        }
        let missing_to = self
            .missing
            .as_ref()
            .map(|gap| -> Result<Date, String> {
                let start = civil(&gap.from).ok_or("invalid historical gap start")?;
                let end = civil(&gap.to).ok_or("invalid historical gap end")?;
                if start != from || end < from || end > to {
                    return Err("historical gap must be a leading interval".into());
                }
                Ok(end)
            })
            .transpose()?;

        if self.rates.total == 0 {
            if self.opening.is_none() && missing_to != Some(to) {
                return Err("uncovered interval requires an entire missing gap".into());
            }
            return Ok(());
        }

        // One observation per actual date. An opening value is only used when
        // no observation exists on the first day itself.
        let first = if let Some(end) = missing_to {
            end.tomorrow()
                .map_err(|_| "gap must end before observations")?
        } else if self.opening.is_some() {
            from.tomorrow()
                .map_err(|_| "opening rate must precede observations")?
        } else {
            from
        };
        if first > to || self.rates.total > (to - first).get_days() as u32 + 1 {
            return Err("historical rate count exceeds covered dates".into());
        }
        let mut newest = None;
        let mut oldest = None;
        for rate in &self.rates.items {
            let day = rate.check(first, to)?;
            if oldest.is_some_and(|last| last <= day) {
                return Err("historical rate observations must descend".into());
            }
            newest.get_or_insert(day);
            oldest = Some(day);
        }
        if let Some((newest, oldest)) = newest.zip(oldest) {
            let after = self.rates.offset;
            let before = self.rates.total - after - self.rates.items.len() as u32;
            if after > (to - newest).get_days() as u32
                || before > (oldest - first).get_days() as u32
                || (before == 0 && self.opening.is_none() && oldest != first)
            {
                return Err("historical rate page disagrees with coverage".into());
            }
        }
        Ok(())
    }
}

impl ValuationRatesResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let today = civil(today).ok_or("invalid host day")?;
        let from = civil(&self.from).ok_or("invalid rate start")?;
        let to = civil(&self.to).ok_or("invalid rate end")?;
        if civil(&self.day) != Some(today)
            || to != today
            || from > to
            || self
                .period
                .expected_start(today)
                .is_some_and(|expected| expected != from)
            || !valid_rate_currency(&self.currency)
            || self.current.len() != 2
            || self.current[0].currency == self.current[1].currency
        {
            return Err("invalid rate period or selected currencies".into());
        }
        for row in &self.current {
            if !valid_rate_currency(&row.currency) {
                return Err("invalid current rate currency".into());
            }
            if let Some(rate) = &row.rate {
                rate.check(Date::MIN, today)?;
            }
            if let Some(status) = &row.status {
                status.check()?;
            }
        }
        if let Some(status) = &self.history_status {
            status.check()?;
        }
        self.rates.check()?;
        let selected = self
            .current
            .iter()
            .find(|row| row.currency == self.currency)
            .unwrap();
        if self.trend.len() != self.rates.total.min(90) as usize {
            return Err("rate trend must retain bounded actual observations".into());
        }
        let mut last = None;
        for point in &self.trend {
            let day = point.check(from, to)?;
            if last.is_some_and(|last| last >= day) {
                return Err("rate trend days must ascend".into());
            }
            last = Some(day);
        }
        let mut last = None;
        for point in &self.rates.items {
            let day = point.check(from, to)?;
            if last.is_some_and(|last| last <= day) {
                return Err("rate observations must descend".into());
            }
            last = Some(day);
            if self
                .trend
                .iter()
                .find(|p| p.day == point.day)
                .is_some_and(|p| p != point)
            {
                return Err("rate trend and page disagree".into());
            }
        }
        if self.rates.total <= 90 {
            let expected = self
                .trend
                .iter()
                .rev()
                .skip(self.rates.offset as usize)
                .take(self.rates.limit as usize);
            if !self.rates.items.iter().eq(expected) {
                return Err("complete rate trend and page disagree".into());
            }
        }
        if self.rates.offset == 0 && self.rates.items.first() != self.trend.last() {
            return Err("rate trend omits latest observation".into());
        }
        if self
            .rates
            .offset
            .saturating_add(self.rates.items.len() as u32)
            == self.rates.total
            && !self.rates.items.is_empty()
            && self.rates.items.last() != self.trend.first()
        {
            return Err("rate trend omits earliest observation".into());
        }
        if self.period == HoldingPeriod::All
            && self
                .trend
                .first()
                .map_or(self.day.as_str(), |point| point.day.as_str())
                != self.from
        {
            return Err("all rate history must start at earliest actual observation".into());
        }
        if selected
            .rate
            .as_ref()
            .filter(|rate| civil(&rate.day).is_some_and(|day| day >= from))
            != self.trend.last()
        {
            return Err("current rate must match latest in-period observation".into());
        }
        if let Some(affected) = &self.affected {
            affected.check()?;
            if affected.items.iter().any(|row| {
                !matches!(row.kind.as_str(), "cash" | "debt" | "holding")
                    || !bounded_text(&row.name, 160)
            }) {
                return Err("invalid affected valuation object".into());
            }
        }
        Ok(())
    }
}

impl ValuationCloseKey {
    pub fn check(&self) -> Result<(), String> {
        let valid = match (self.market.as_str(), self.currency.as_str()) {
            ("cn_a", "CNY") => self.symbol.split_once('.').is_some_and(|(code, exchange)| {
                code.len() == 6
                    && code.bytes().all(|v| v.is_ascii_digit())
                    && match code.as_bytes()[0] {
                        b'5' | b'6' => exchange == "SH",
                        b'0' | b'1' | b'3' => exchange == "SZ",
                        b'4' | b'8' => exchange == "BJ",
                        b'9' if code.starts_with("920") => exchange == "BJ",
                        _ => false,
                    }
            }),
            ("hk_stock", "HKD") => self.symbol.strip_suffix(".HK").is_some_and(|code| {
                code.len() == 5 && code.bytes().all(|v| v.is_ascii_digit()) && code != "00000"
            }),
            ("us_stock", "USD") => self.symbol.strip_suffix(".US").is_some_and(|code| {
                (1..=15).contains(&code.len())
                    && code.as_bytes()[0].is_ascii_uppercase()
                    && code.bytes().all(|v| {
                        v.is_ascii_uppercase() || v.is_ascii_digit() || matches!(v, b'.' | b'-')
                    })
            }),
            _ => false,
        };
        if !valid || civil(&self.day).is_none() {
            return Err("invalid canonical close group".into());
        }
        Ok(())
    }
}

impl ValuationBar {
    fn check(&self) -> Result<Timestamp, String> {
        let open = amount(&self.open_scaled)?;
        let close = amount(&self.close_scaled)?;
        let low = amount(&self.low_scaled)?;
        let high = amount(&self.high_scaled)?;
        if open <= 0
            || close <= 0
            || low <= 0
            || low > open.min(close)
            || high < open.max(close)
            || !bounded_text(&self.provider, 80)
            || !self
                .provider
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || b":_-".contains(&v))
        {
            return Err("invalid immutable close bar".into());
        }
        if let Some(volume) = &self.volume
            && amount(volume)? < 0
        {
            return Err("invalid close volume".into());
        }
        timestamp(&self.fetched_at)
    }
}

impl ValuationClosesResult {
    pub fn check(&self) -> Result<(), String> {
        check_security(self.security.as_deref())?;
        self.page.check()?;
        let mut last: Option<&ValuationCloseKey> = None;
        for group in &self.page.items {
            group.key.check()?;
            group.latest.check()?;
            if group.version_count == 0
                || last.is_some_and(|key| {
                    civil(&key.day) < civil(&group.key.day)
                        || (key.day == group.key.day
                            && (&key.market, &key.symbol, &key.currency)
                                >= (&group.key.market, &group.key.symbol, &group.key.currency))
                })
            {
                return Err("invalid close group count or order".into());
            }
            last = Some(&group.key);
        }
        Ok(())
    }
}

impl ValuationCloseVersionsResult {
    pub fn check(&self) -> Result<(), String> {
        check_security(self.security.as_deref())?;
        self.group.check()?;
        self.page.check()?;
        let mut last = None;
        let mut identities = BTreeSet::new();
        for bar in &self.page.items {
            let at = bar.check()?;
            if !identities.insert((&bar.provider, at)) {
                return Err("duplicate close revision provenance".into());
            }
            if last.is_some_and(|last| last < at) {
                return Err("close revisions must be newest first".into());
            }
            last = Some(at);
        }
        Ok(())
    }
}

impl ValuationChangesResult {
    pub fn check(&self) -> Result<(), String> {
        check_security(self.security.as_deref())?;
        self.page.check()?;
        let mut last = None;
        for row in &self.page.items {
            let id = amount(&row.id)?;
            let value = amount(&row.value_scaled)?;
            if id <= 0
                || last.is_some_and(|last| last <= id)
                || civil(&row.day).is_none()
                || !bounded_text(&row.name, 160)
                || row.source.as_ref().is_some_and(|s| !bounded_text(s, 160))
                || row.symbol.as_ref().is_some_and(|s| !bounded_text(s, 32))
                || row
                    .currency
                    .as_deref()
                    .is_some_and(|s| !matches!(s, "CNY" | "USD" | "HKD"))
            {
                return Err("invalid price audit revision".into());
            }
            timestamp(&row.received_at)?;
            match row.kind.as_str() {
                "rate"
                    if self.security.is_none()
                        && row.security.is_none()
                        && row.currency.is_some()
                        && row.symbol.is_none()
                        && !row.previous_binding
                        && value > 0
                        && (row.currency.as_deref() != Some("CNY") || value == 1_000_000) => {}
                "security"
                    if row.security.as_deref().is_some_and(valid_holding_detail_id)
                        && self
                            .security
                            .as_ref()
                            .is_none_or(|security| row.security.as_ref() == Some(security))
                        && value >= 0 => {}
                _ => {
                    return Err("valuation change outside selected security or invalid kind".into());
                }
            }
            last = Some(id);
        }
        Ok(())
    }
}

impl ValuationAction {
    pub(crate) fn check(&self, today: Option<Date>) -> Result<(), String> {
        match self {
            Self::EditPrice { day } => {
                if civil(day).is_none_or(|d| today.is_some_and(|t| d > t)) {
                    return Err("invalid price edit date".into());
                }
            }
            Self::RetryHistoricalRate {}
            | Self::BindListing {}
            | Self::RefreshPrices {}
            | Self::ChartMode { .. } => {}
            Self::EditHistoricalRate { day } => {
                if civil(day).is_none_or(|day| today.is_some_and(|today| day > today)) {
                    return Err("invalid historical rate edit target".into());
                }
            }
            Self::EditRate { currency, day } => {
                if !valid_rate_currency(currency)
                    || civil(day).is_none_or(|day| today.is_some_and(|today| day > today))
                {
                    return Err("invalid exchange rate edit target".into());
                }
            }
            Self::RetryRate { currency } => {
                if !valid_rate_currency(currency) {
                    return Err("invalid rate retry currency".into());
                }
            }
            Self::RefreshRates { currency, period } => {
                if !valid_rate_currency(currency)
                    || !matches!(
                        period,
                        HoldingPeriod::Quarter
                            | HoldingPeriod::YearToDate
                            | HoldingPeriod::Year
                            | HoldingPeriod::All
                    )
                {
                    return Err("rate refresh requires supported long window".into());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        Command, Effect, Inputs, Interaction, PageRequest, Permission, Query, QueryKind, Slot,
    };
    use serde_json::json;

    pub(crate) fn manifest() -> Manifest {
        Manifest::parse(r#"{"id":"valuation","name":"Valuation","version":"1","api":"3","slots":["extension-page"],"permissions":["read-valuation-records"],"routes":[{"id":"valuation","title":"Valuation","params":{"security":"text","currency":"text","section":"text"}}],"entry_points":[{"kind":"valuation-maintenance","route":"valuation"}]}"#).unwrap()
    }

    pub(crate) fn feature(security: &str, currency: &str, section: &str) -> Scope {
        Scope::Feature {
            route: "valuation".into(),
            params: [
                ("security", security),
                ("currency", currency),
                ("section", section),
            ]
            .map(|(key, value)| (key.into(), RouteParam::Text(value.into())))
            .into(),
        }
    }

    fn historical_manifest() -> Manifest {
        Manifest::parse(r#"{
          "id":"valuation","name":"Valuation","version":"1","api":"3",
          "slots":["extension-page"],"permissions":["read-valuation-records"],
          "routes":[
            {"id":"valuation","title":"Valuation","params":{"security":"text","currency":"text","section":"text"}},
            {"id":"historical-rate","title":"Historical rate","params":{"currency":"text","from":"day","to":"day"}}
          ],
          "entry_points":[{"kind":"valuation-maintenance","route":"valuation"},{"kind":"historical-rate","route":"historical-rate"}]
        }"#).unwrap()
    }

    fn historical_feature(currency: &str, from: &str, to: &str) -> Scope {
        Scope::Feature {
            route: "historical-rate".into(),
            params: [("currency", currency), ("from", from), ("to", to)]
                .map(|(key, value)| (key.into(), RouteParam::Text(value.into())))
                .into(),
        }
    }

    fn observation(day: &str) -> ValuationRatePoint {
        ValuationRatePoint {
            day: day.into(),
            rate_scaled: "7123456".into(),
            source: "manual".into(),
        }
    }

    fn historical_result() -> HistoricalRatesResult {
        HistoricalRatesResult {
            currency: "USD".into(),
            from: "2026-11-21".into(),
            to: "2026-12-05".into(),
            opening: Some(observation("2026-11-20")),
            missing: None,
            rates: Page {
                offset: 0,
                limit: 16,
                total: 2,
                items: vec![observation("2026-12-05"), observation("2026-11-25")],
            },
            next: None,
            status: Some(ValuationRateStatus {
                state: "ready".into(),
                failed_at: None,
            }),
        }
    }

    #[test]
    fn historical_rate_manifest_and_route_require_valuation_family_and_exact_dates() {
        let manifest = historical_manifest();
        for changed in [
            {
                let mut m = manifest.clone();
                m.entry_points.remove(0);
                m
            },
            {
                let mut m = manifest.clone();
                m.permissions.clear();
                m
            },
            {
                let mut m = manifest.clone();
                m.routes[1]
                    .params
                    .insert("from".into(), crate::RouteParamKind::Text);
                m
            },
            {
                let mut m = manifest.clone();
                m.routes[1].params.remove("to");
                m
            },
        ] {
            assert!(changed.check().is_err());
        }
        for (currency, from, to, valid) in [
            ("USD", "2026-11-21", "2026-12-05", true),
            ("HKD", "2026-12-05", "2026-12-05", true),
            ("CNY", "2026-11-21", "2026-12-05", false),
            ("USD", "2026-12-05", "2026-11-21", false),
            ("USD", "2026-11-2", "2026-12-05", false),
            ("USD", "2026-02-30", "2026-12-05", false),
        ] {
            let scope = historical_feature(currency, from, to);
            let Scope::Feature { route, params } = &scope else {
                unreachable!()
            };
            assert_eq!(manifest.route(route, params).is_ok(), valid);
        }
        let today = civil("2026-12-06").unwrap();
        let future = historical_feature("USD", "2026-12-05", "2026-12-07");
        assert!(historical_rate_scope(&manifest, &future, today).is_none());
        assert!(
            historical_rate_scope(
                &super::tests::manifest(),
                &historical_feature("USD", "2026-11-21", "2026-12-05"),
                today
            )
            .is_none()
        );
    }

    #[test]
    fn historical_rates_and_actions_cannot_escape_exact_scope_or_owner_grant() {
        let manifest = historical_manifest();
        let page = PageRequest {
            offset: 0,
            limit: 16,
        };
        let history = Effect::Query {
            id: "rate".into(),
            query: Query::HistoricalRates { page },
        };
        let general_rates = Effect::Query {
            id: "rate".into(),
            query: Query::ValuationRates {
                currency: "USD".into(),
                period: HoldingPeriod::Month,
                rates: page,
                affected: page,
            },
        };
        let archive = Effect::Query {
            id: "archive".into(),
            query: Query::ValuationChanges {
                security: None,
                page,
            },
        };
        let event = Interaction::Action {
            id: "tap".into(),
            payload: None,
        };
        let grant = [Permission::ReadValuationRecords];
        let result = Interaction::QueryResult {
            id: "rate".into(),
            query: QueryKind::HistoricalRates,
            value: serde_json::to_value(historical_result()).unwrap(),
        };
        for (scope, historical, exact_result, general) in [
            (
                historical_feature("USD", "2026-11-21", "2026-12-05"),
                true,
                true,
                false,
            ),
            (
                historical_feature("HKD", "2026-11-21", "2026-12-05"),
                true,
                false,
                false,
            ),
            (
                historical_feature("USD", "2026-11-22", "2026-12-05"),
                true,
                false,
                false,
            ),
            (
                historical_feature("USD", "2026-11-21", "2026-12-07"),
                false,
                false,
                false,
            ),
            (feature("", "USD", "rates"), false, false, true),
            (feature("stock-1", "", "closes"), false, false, false),
            (Scope::Page, false, false, false),
            (
                Scope::Holding {
                    id: "stock-1".into(),
                },
                false,
                false,
                false,
            ),
        ] {
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                history
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_ok(),
                historical
            );
            assert_eq!(
                general_rates
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_ok(),
                general
            );
            assert_eq!(
                archive
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_ok(),
                general
            );
            assert_eq!(
                result
                    .check(&manifest, &grant, &inputs, Slot::ExtensionPage)
                    .is_ok(),
                exact_result
            );
            assert!(
                history
                    .check_context(&manifest, &[], &inputs, None)
                    .is_err()
            );
            assert!(
                result
                    .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                    .is_err()
            );
            for (target, accepted) in [
                (ValuationAction::RetryHistoricalRate {}, historical),
                (
                    ValuationAction::EditHistoricalRate {
                        day: "2026-11-25".into(),
                    },
                    historical,
                ),
                (
                    ValuationAction::EditHistoricalRate {
                        day: "2026-11-20".into(),
                    },
                    false,
                ),
                (
                    ValuationAction::EditHistoricalRate {
                        day: "2026-12-06".into(),
                    },
                    false,
                ),
                (
                    ValuationAction::RetryRate {
                        currency: "USD".into(),
                    },
                    general,
                ),
                (
                    ValuationAction::EditRate {
                        currency: "USD".into(),
                        day: "2026-11-25".into(),
                    },
                    general,
                ),
                (
                    ValuationAction::RefreshRates {
                        currency: "USD".into(),
                        period: HoldingPeriod::Quarter,
                    },
                    general,
                ),
            ] {
                let effect = Effect::Command {
                    command: Command::ValuationAction { target },
                };
                assert_eq!(
                    effect
                        .check_context(&manifest, &grant, &inputs, Some(&event))
                        .is_ok(),
                    accepted
                );
                assert!(
                    effect
                        .check_context(&manifest, &grant, &inputs, None)
                        .is_err()
                );
                assert!(
                    effect
                        .check_context(&manifest, &[], &inputs, Some(&event))
                        .is_err()
                );
            }
        }
        assert!(
            serde_json::from_value::<Query>(
                json!({"type":"historical-rates","currency":"USD","page":page})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<ValuationAction>(
                json!({"type":"retry-historical-rate","from":"2026-11-21"})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<ValuationAction>(
                json!({"type":"edit-historical-rate","day":"2026-11-21","currency":"USD"})
            )
            .is_err()
        );
    }

    #[test]
    fn historical_rate_evidence_keeps_actual_observations_and_leading_gaps_distinct() {
        let today = "2026-12-06";
        let mut result = historical_result();
        result.check(today).unwrap();
        result.rates.items[1].day = result.from.clone();
        assert!(
            result.check(today).is_err(),
            "a same-day observation supersedes the opening rate"
        );
        result.opening = None;
        result.check(today).unwrap();
        result.rates.items[1].day = "2026-11-25".into();
        assert!(
            result.check(today).is_err(),
            "no fabricated rate before the first observation"
        );
        result.missing = Some(HistoricalRateGap {
            from: result.from.clone(),
            to: "2026-11-24".into(),
        });
        result.check(today).unwrap();
        let mut changed = result.clone();
        changed.missing.as_mut().unwrap().to = "2026-11-23".into();
        assert!(changed.check(today).is_err());
        changed = result.clone();
        changed.rates.items[0].day = "2026-11-25".into();
        assert!(changed.check(today).is_err());
        changed = result.clone();
        changed.rates.items[0].rate_scaled = "07123456".into();
        assert!(changed.check(today).is_err());
        changed = result.clone();
        changed.rates.items[0].day = "2026-12-06".into();
        assert!(changed.check(today).is_err());
        changed = result.clone();
        changed.rates.items[0].source = "🌿".repeat(161);
        assert!(changed.check(today).is_err());
        changed = result.clone();
        changed.status = Some(ValuationRateStatus {
            state: "failed".into(),
            failed_at: None,
        });
        assert!(changed.check(today).is_err());
        changed = result.clone();
        changed.rates.offset = 1;
        assert!(changed.check(today).is_err());

        // The gap remains the same even when the oldest observation falls
        // on a later page. The final page establishes its exact endpoint.
        result.rates.limit = 1;
        result.rates.items.pop();
        result.check(today).unwrap();
        result.rates.offset = 1;
        result.rates.items[0] = observation("2026-11-25");
        result.check(today).unwrap();
        result.rates.items[0].day = "2026-11-26".into();
        assert!(result.check(today).is_err());

        result.rates.offset = 0;
        result.rates.total = 0;
        result.rates.items.clear();
        assert!(result.check(today).is_err());
        result.missing.as_mut().unwrap().to = result.to.clone();
        result.next = Some(observation(today));
        result.check(today).unwrap();
        result.next.as_mut().unwrap().day = result.to.clone();
        assert!(result.check(today).is_err());
        result.next.as_mut().unwrap().day = "2026-12-07".into();
        assert!(result.check(today).is_err());
        result.next = None;
        result.check(today).unwrap();
        result.opening = Some(observation("2026-11-20"));
        assert!(result.check(today).is_err());
        result.missing = None;
        result.check(today).unwrap();
    }

    #[test]
    fn historical_rate_max_page_remains_within_the_normal_query_budget() {
        let mut result = historical_result();
        result.from = "2026-11-01".into();
        result.opening = Some(ValuationRatePoint {
            day: "2026-10-31".into(),
            rate_scaled: i64::MAX.to_string(),
            source: "🌿".repeat(160),
        });
        result.rates.items = (2..=17)
            .rev()
            .map(|day| ValuationRatePoint {
                day: format!("2026-11-{day:02}"),
                rate_scaled: i64::MAX.to_string(),
                source: "🌿".repeat(160),
            })
            .collect();
        result.rates.total = 16;
        result.check("2026-12-06").unwrap();
        let value = serde_json::to_value(&result).unwrap();
        assert!(serde_json::to_vec(&value).unwrap().len() < 64 * 1024);
        let manifest = historical_manifest();
        let result = Interaction::QueryResult {
            id: "rates".into(),
            query: QueryKind::HistoricalRates,
            value,
        };
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: historical_feature("USD", "2026-11-01", "2026-12-05"),
            ..Default::default()
        };
        result
            .check(
                &manifest,
                &[Permission::ReadValuationRecords],
                &inputs,
                Slot::ExtensionPage,
            )
            .unwrap();
    }

    #[test]
    fn valuation_manifest_and_semantic_scope_require_exact_independent_grant() {
        let manifest = manifest();
        let mut changed = manifest.clone();
        changed.permissions.clear();
        assert!(changed.check().is_err());
        let mut changed = manifest.clone();
        changed.entry_points.clear();
        assert!(changed.check().is_err());
        let mut changed = manifest.clone();
        changed.routes[0].params.remove("section");
        assert!(changed.check().is_err());

        for (scope, valid, global) in [
            (feature("", "", "rates"), true, true),
            (feature("", "USD", "rates"), true, true),
            (feature("", "", "closes"), true, true),
            (feature("stock-1", "", "changes"), true, false),
            (feature("stock-1", "", "closes"), true, false),
            (feature("stock-1", "", "rates"), false, false),
            (feature("stock-1", "HKD", "closes"), false, false),
            (feature("", "USD", "changes"), false, false),
            (feature("", "CNY", "rates"), false, false),
            (feature("", "", "other"), false, false),
            (feature("bad/id", "", "closes"), false, false),
            (Scope::Page, false, false),
        ] {
            if let Scope::Feature { route, params } = &scope {
                assert_eq!(manifest.route(route, params).is_ok(), valid);
            }
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            let page = PageRequest {
                offset: 0,
                limit: 16,
            };
            let grant = [Permission::ReadValuationRecords];
            for (query, allowed) in [
                (Query::ValuationSecurities { page }, global),
                (
                    Query::ValuationSeries {
                        security: "stock-1".into(),
                        period: PricePeriod::All,
                        cursor: Some("2026-01-01".into()),
                        span: 0,
                        candles: Some(false),
                        mode: None,
                    },
                    valid && !global,
                ),
                (
                    Query::ValuationSeries {
                        security: "stock-2".into(),
                        period: PricePeriod::Month,
                        cursor: None,
                        span: 10,
                        candles: None,
                        mode: Some(PriceMode::Week),
                    },
                    false,
                ),
            ] {
                let request = Effect::Query {
                    id: "price".into(),
                    query,
                };
                assert_eq!(
                    request
                        .check_context(&manifest, &grant, &inputs, None)
                        .is_ok(),
                    allowed
                );
                assert!(
                    request
                        .check_context(&manifest, &[], &inputs, None)
                        .is_err()
                );
            }
            let edit_price = Effect::Command {
                command: Command::ValuationAction {
                    target: ValuationAction::EditPrice {
                        day: "2026-12-05".into(),
                    },
                },
            };
            let edit = Interaction::Action {
                id: "edit-price".into(),
                payload: None,
            };
            assert_eq!(
                edit_price
                    .check_context(&manifest, &grant, &inputs, Some(&edit))
                    .is_ok(),
                valid && !global
            );
            assert!(
                edit_price
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_err()
            );
            let rate = Effect::Query {
                id: "rate".into(),
                query: Query::ValuationRates {
                    currency: "USD".into(),
                    period: HoldingPeriod::Month,
                    rates: page,
                    affected: page,
                },
            };
            let command = Effect::Command {
                command: Command::ValuationAction {
                    target: ValuationAction::RetryRate {
                        currency: "HKD".into(),
                    },
                },
            };
            let action = Interaction::Action {
                id: "open".into(),
                payload: None,
            };
            assert_eq!(
                rate.check_context(&manifest, &grant, &inputs, None).is_ok(),
                global
            );
            assert_eq!(
                command
                    .check_context(&manifest, &grant, &inputs, Some(&action))
                    .is_ok(),
                global
            );
            assert!(
                command
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_err()
            );
            assert!(
                command
                    .check_context(&manifest, &[], &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                rate.check_context(&manifest, &[Permission::ReadPortfolio], &inputs, None)
                    .is_err()
            );
            for security in [None, Some("stock-1".into()), Some("stock-2".into())] {
                let result = Interaction::QueryResult {
                    id: "changes".into(),
                    query: QueryKind::ValuationChanges,
                    value: json!({"security":security,"page":{"offset":0,"limit":16,"total":0,"items":[]}}),
                };
                let expected = valid
                    && if global {
                        security.is_none()
                    } else {
                        security.as_deref() == Some("stock-1")
                    };
                let query = Effect::Query {
                    id: "changes".into(),
                    query: Query::ValuationChanges { security, page },
                };
                assert_eq!(
                    query
                        .check_context(&manifest, &grant, &inputs, None)
                        .is_ok(),
                    expected
                );
                assert_eq!(
                    result
                        .check(&manifest, &grant, &inputs, Slot::ExtensionPage)
                        .is_ok(),
                    expected
                );
                assert!(
                    result
                        .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                        .is_err()
                );
            }
        }
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: feature("", "", "rates"),
            ..Default::default()
        };
        for target in [
            ValuationAction::EditRate {
                currency: "USD".into(),
                day: "2026-12-07".into(),
            },
            ValuationAction::RefreshRates {
                currency: "USD".into(),
                period: HoldingPeriod::Month,
            },
            ValuationAction::RetryRate {
                currency: "CNY".into(),
            },
        ] {
            let effect = Effect::Command {
                command: Command::ValuationAction { target },
            };
            assert!(
                effect
                    .check_context(
                        &manifest,
                        &manifest.permissions,
                        &inputs,
                        Some(&Interaction::Action {
                            id: "run".into(),
                            payload: None
                        })
                    )
                    .is_err()
            );
        }
        assert!(
            serde_json::from_value::<Query>(
                json!({"type":"valuation-changes","page":{"offset":0,"limit":1}})
            )
            .is_err()
        );
    }

    pub(crate) fn large_result() -> ValuationRatesResult {
        let today = civil("2026-12-06").unwrap();
        let mut points = Vec::new();
        for day in 0..90 {
            points.push(ValuationRatePoint {
                day: today
                    .saturating_sub(jiff::Span::new().days(89 - day))
                    .to_string(),
                rate_scaled: i64::MAX.to_string(),
                source: "🌿".repeat(160),
            });
        }
        ValuationRatesResult {
            day: today.to_string(),
            currency: "USD".into(),
            period: HoldingPeriod::Quarter,
            from: points[0].day.clone(),
            to: today.to_string(),
            current: vec![
                ValuationRateCurrent {
                    currency: "USD".into(),
                    rate: points.last().cloned(),
                    status: Some(ValuationRateStatus {
                        state: "failed".into(),
                        failed_at: Some("2026-12-06T00:00:00Z".into()),
                    }),
                },
                ValuationRateCurrent {
                    currency: "HKD".into(),
                    rate: points.last().cloned(),
                    status: None,
                },
            ],
            history_status: Some(ValuationRateStatus {
                state: "loading".into(),
                failed_at: None,
            }),
            rates: Page {
                offset: 0,
                limit: 16,
                total: 90,
                items: points.iter().rev().take(16).cloned().collect(),
            },
            trend: points,
            affected: Some(Page {
                offset: 0,
                limit: 16,
                total: 16,
                items: (0..16)
                    .map(|_| ValuationAffected {
                        kind: "cash".into(),
                        name: "🌿".repeat(160),
                    })
                    .collect(),
            }),
        }
    }

    #[test]
    fn valuation_rates_are_dated_exact_and_bounded() {
        let result = large_result();
        result.check("2026-12-06").unwrap();
        let encoded = serde_json::to_vec(&result).unwrap().len();
        assert!(
            encoded > 64 * 1024 && encoded < MAX_VALUATION_RATES_RESULT_BYTES,
            "{encoded}"
        );
        let invalid = [
            ("from", json!("2026-12-04")),
            ("currency", json!("CNY")),
            ("history_status", json!({"state":"failed","failed_at":null})),
            (
                "history_status",
                json!({"state":"ready","failed_at":"2026-12-06T00:00:00Z"}),
            ),
            (
                "history_status",
                json!({"state":"failed","failed_at":"2026-12-06"}),
            ),
        ];
        for (field, value) in invalid {
            let mut changed = serde_json::to_value(&result).unwrap();
            changed[field] = value;
            assert!(
                serde_json::from_value::<ValuationRatesResult>(changed)
                    .unwrap()
                    .check("2026-12-06")
                    .is_err()
            );
        }
        let mut changed = result.clone();
        changed.rates.items[1].rate_scaled = "01".into();
        assert!(changed.check("2026-12-06").is_err());
        let mut changed = result.clone();
        changed.trend.swap(1, 2);
        assert!(changed.check("2026-12-06").is_err());
        let mut changed = result.clone();
        changed.current[0].rate = None;
        assert!(changed.check("2026-12-06").is_err());
        let mut changed = result;
        changed.rates.offset = 1;
        assert!(changed.check("2026-12-06").is_err());
    }

    #[test]
    fn version_page_reads_only_its_selected_daily_close() {
        let manifest = Manifest::parse(include_str!(
            "../../../extensions/valuation-maintenance/manifest.json"
        ))
        .unwrap();
        let group = ValuationCloseKey {
            market: "cn_a".into(),
            symbol: "510300.SH".into(),
            currency: "CNY".into(),
            day: "2026-12-04".into(),
        };
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Feature {
                route: "close-versions".into(),
                params: [
                    ("security", "stock-1"),
                    ("market", &group.market),
                    ("symbol", &group.symbol),
                    ("currency", &group.currency),
                    ("day", &group.day),
                ]
                .map(|(k, v)| (k.into(), RouteParam::Text(v.into())))
                .into(),
            },
            ..Default::default()
        };
        let grant = [Permission::ReadValuationRecords];
        let page = PageRequest {
            offset: 0,
            limit: 6,
        };
        let check = |query| {
            Effect::Query {
                id: "archive".into(),
                query,
            }
            .check_context(&manifest, &grant, &inputs, None)
        };
        let security = Some("stock-1".to_string());
        let read = |security, group| Query::ValuationCloseVersions {
            security,
            group,
            page,
        };
        check(read(security.clone(), group.clone())).unwrap();
        let allowed = |q| check(q).is_ok();
        assert!(!allowed(read(None, group.clone())));
        assert!(!allowed(read(
            security.clone(),
            ValuationCloseKey {
                day: "2026-12-03".into(),
                ..group
            }
        )));
        assert!(!allowed(Query::ValuationChanges { security, page }));
        assert!(
            Command::ValuationAction {
                target: ValuationAction::BindListing {}
            }
            .check_context(&manifest, &grant, &inputs)
            .is_err()
        );
    }

    #[test]
    fn valuation_archive_checks_ohlc_identity_provenance_and_exact_audit_scope() {
        let key =
            json!({"market":"hk_stock","symbol":"00700.HK","currency":"HKD","day":"2026-12-04"});
        let bar = json!({"provider":"tencent","open_scaled":"100","high_scaled":"200","low_scaled":"90","close_scaled":"190","volume":null,"fetched_at":"2026-12-05T00:00:00Z"});
        let groups = json!({"security":null,"page":{"offset":0,"limit":16,"total":1,"items":[{"key":key,"latest":bar,"version_count":1}]}});
        let parsed: ValuationClosesResult = serde_json::from_value(groups.clone()).unwrap();
        parsed.check().unwrap();
        for (field, value) in [
            ("low_scaled", json!("101")),
            ("high_scaled", json!("189")),
            ("volume", json!("-1")),
            ("provider", json!("a/b")),
        ] {
            let mut changed = groups.clone();
            changed["page"]["items"][0]["latest"][field] = value;
            assert!(
                serde_json::from_value::<ValuationClosesResult>(changed)
                    .unwrap()
                    .check()
                    .is_err()
            );
        }
        let mut changed = parsed;
        changed.page.items[0].key.symbol = "0700.HK".into();
        assert!(changed.check().is_err());
        let versions = json!({"security":"stock-1","group":key,"page":{"offset":0,"limit":16,"total":2,"items":[bar,bar]}});
        assert!(
            serde_json::from_value::<ValuationCloseVersionsResult>(versions)
                .unwrap()
                .check()
                .is_err()
        );
        let rate = json!({"id":"2","kind":"rate","security":null,"name":"USD","currency":"USD","day":"2026-12-04","received_at":"2026-12-05T00:00:00Z","value_scaled":"7123456","source":"manual","symbol":null,"previous_binding":false,"baseline":false});
        let old = json!({"id":"1","kind":"security","security":"stock-1","name":"Unknown stock","currency":null,"day":"2026-11-01","received_at":"2026-12-05T00:00:00Z","value_scaled":"0","source":"manual_retracted","symbol":null,"previous_binding":false,"baseline":false});
        let changes =
            json!({"security":null,"page":{"offset":0,"limit":16,"total":2,"items":[rate,old]}});
        let mut changes: ValuationChangesResult = serde_json::from_value(changes).unwrap();
        changes.check().unwrap();
        changes.security = Some("stock-1".into());
        assert!(changes.check().is_err());
        changes.page.items.remove(0);
        changes.page.total = 1;
        changes.check().unwrap();
        changes.security = Some("stock-2".into());
        assert!(changes.check().is_err());
    }
}
