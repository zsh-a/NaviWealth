//! Bounded, typed portfolio query results. Financial calculation remains in
//! the native domain: these checks establish the wire shape and provenance.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};

use crate::io::{civil, exact_integer, required_nullable};

/// Compact upper bound for all three Portfolio pages and the watchlist. The
/// conservative maximal encoding is under 192,000 bytes (32 maximal 1,497-byte
/// account/debt rows, 32 maximal 2,360-byte holdings and watched securities,
/// each with 31 dated prices of up to 63 bytes, aggregate metadata and delimiters). Includes escaped native IDs, four-byte
/// labels and maximal provenance.
pub const MAX_PORTFOLIO_RESULT_BYTES: usize = 192 * 1024;

/// Watched securities listed beside the holdings; the native list has them all.
pub const MAX_PORTFOLIO_WATCHLIST: usize = 16;

/// Requests one bounded page; an offset past the current total returns no items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageRequest {
    pub offset: u32,
    pub limit: u8,
}

impl PageRequest {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=16).contains(&self.limit) {
            return Err("page limit must be 1–16".into());
        }
        Ok(())
    }
}

/// A page echoes the requested offset and limit and discloses the full count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page<T> {
    pub offset: u32,
    pub limit: u8,
    pub total: u32,
    pub items: Vec<T>,
}

impl<T> Page<T> {
    pub fn request(&self) -> PageRequest {
        PageRequest {
            offset: self.offset,
            limit: self.limit,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        self.request().check()?;
        let expected = self
            .total
            .saturating_sub(self.offset)
            .min(u32::from(self.limit));
        if self.items.len() != expected as usize {
            return Err("page item count does not match offset, limit and total".into());
        }
        Ok(())
    }
}

/// Current native-currency cash/liability account. Unknown observation values
/// and provenance are explicit nulls; zero is a known balance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioAccount {
    pub id: String,
    pub name: String,
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub balance_minor: Option<String>,
    pub kind: String,
    #[serde(deserialize_with = "required_nullable")]
    pub purpose: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_plan: Option<bool>,
    pub archived: bool,
    #[serde(deserialize_with = "required_nullable")]
    pub checked_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_source: Option<String>,
}

/// Value and returns use the requested currency. Cost, dividends and
/// fees remain in the security's currency. No daily move is distinct from 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioMetrics {
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub value_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub gain_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub daily_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub lifetime_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub exchange_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub fees_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub average_scaled: Option<String>,
    /// Quote-day equivalent shares and the per-share readout after a unit change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_quantity_scaled: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjusted_price_scaled: Option<String>,
    pub dividends_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub weight_tenths: Option<u16>,
}

/// Current native-currency position. Its value is either the dated quote
/// valuation or the explicitly identified cost fallback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioHolding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<PortfolioMetrics>,
    pub id: String,
    pub name: String,
    pub currency: String,
    pub quantity_scaled: String,
    pub cost_minor: String,
    pub value_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub unrealized_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub unrealized_tenths: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub binding: Option<crate::HoldingBinding>,
    #[serde(deserialize_with = "required_nullable")]
    pub quote_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub price_scaled: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub quote_source: Option<String>,
    /// Close of the session before a current provider quote, when known.
    #[serde(deserialize_with = "required_nullable")]
    pub previous_close: Option<PortfolioClose>,
    /// Observed prices of the last thirty days.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<PortfolioClose>,
    pub basis: String,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioClose {
    pub day: String,
    pub price_scaled: String,
}

/// Today's aggregate reporting-currency valuation and independent, paginated native rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioResult {
    /// CNY per foreign unit in millionths, only as observed by the valuation day.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub display_rates: BTreeMap<String, crate::ValuationRatePoint>,
    pub day: String,
    pub currency: String,
    pub net_minor: String,
    pub assets_minor: String,
    pub debt_minor: String,
    pub missing_currencies: Vec<String>,
    pub accounts: Page<PortfolioAccount>,
    pub holdings: Page<PortfolioHolding>,
    /// Watched securities without a current position, most recent first.
    pub watchlist: Vec<PortfolioHolding>,
    pub debts: Page<PortfolioAccount>,
    pub cash_subtotal: PortfolioSubtotal,
    pub holdings_subtotal: PortfolioSubtotal,
    pub debt_subtotal: PortfolioSubtotal,
    pub has_values: bool,
    /// Across the complete portfolio, independently of the three pages.
    pub unchecked_count: u32,
    pub cost_count: u32,
    pub earlier_count: u32,
    /// Only FX observations used by the current conversion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stale_rates: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liquidity: Option<PortfolioLiquidity>,
    pub allocation: PortfolioAllocationSummary,
    pub unrealized: PortfolioGain,
    pub archived_account_count: u32,
    pub closed_holding_count: u32,
    pub quote_refresh: PortfolioQuoteRefresh,
    #[serde(deserialize_with = "required_nullable")]
    pub comparison: Option<PortfolioComparison>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioLiquidity {
    /// Single items are named inline. Only groups need a breakdown.
    #[serde(deserialize_with = "required_nullable")]
    pub single_reserve: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub single_repayment: Option<RepaymentSummary>,
    pub has_breakdown: bool,
    pub cash_minor: Option<String>,
    pub reserved_minor: Option<String>,
    pub upcoming_minor: Option<String>,
    pub available_minor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepaymentSummary {
    pub name: String,
    pub day: String,
}

/// Exact complete valuation endpoints, at most thirty calendar days apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioComparison {
    pub from: String,
    pub to: String,
    pub start_minor: String,
    pub end_minor: String,
    pub change_minor: String,
}

/// The foreground quote request does not affect saved valuation amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PortfolioQuoteRefresh {
    Idle,
    Loading,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioSubtotal {
    #[serde(deserialize_with = "required_nullable")]
    pub minor: Option<String>,
    pub missing_currencies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioGain {
    #[serde(deserialize_with = "required_nullable")]
    pub minor: Option<String>,
    pub unavailable_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PortfolioDimension {
    Market,
    Member,
    Type,
    Currency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioAllocationSlice {
    pub key: String,
    pub minor: String,
    pub share_tenths: u16,
    pub member_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioAllocationSummary {
    pub total_minor: String,
    pub debt_minor: String,
    pub excluded_currencies: Vec<String>,
    pub negative_asset_accounts: u32,
    pub negative_balances: BTreeMap<String, String>,
    pub by_type: Vec<PortfolioAllocationSlice>,
    pub by_currency: Vec<PortfolioAllocationSlice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_member: Vec<PortfolioAllocationSlice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_market: Vec<PortfolioAllocationSlice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioHistoryPoint {
    pub day: String,
    #[serde(deserialize_with = "required_nullable")]
    pub net_minor: Option<String>,
    pub missing_currencies: Vec<String>,
    pub status: String,
}

/// Estimated CNY daily valuations. Unavailable dates remain explicit gaps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioHistoryResult {
    pub from: String,
    pub to: String,
    pub currency: String,
    pub basis: String,
    pub points: Vec<PortfolioHistoryPoint>,
}

fn currency(value: &str) -> bool {
    matches!(value, "CNY" | "HKD" | "USD")
}

fn missing_currencies(values: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    values
        .iter()
        .all(|value| matches!(value.as_str(), "HKD" | "USD") && seen.insert(value))
}

pub(crate) fn valid_portfolio_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 180
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

fn label(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn provenance_day(value: Option<&str>, day: Date) -> bool {
    value.is_none_or(|value| civil(value).is_some_and(|date| date <= day))
}

fn provenance_source(value: Option<&str>) -> bool {
    value.is_none_or(|value| label(value, 160))
}

fn identity(id: &str, name: &str, currency_code: &str) -> bool {
    valid_portfolio_id(id) && label(name, 80) && currency(currency_code)
}

impl PortfolioAccount {
    pub(crate) fn check(&self, day: Date) -> Result<(), String> {
        if !identity(&self.id, &self.name, &self.currency)
            || !self.balance_minor.as_deref().is_none_or(exact_integer)
            || !matches!(self.kind.as_str(), "asset" | "liability")
            || self
                .purpose
                .as_ref()
                .is_some_and(|purpose| match self.kind.as_str() {
                    "asset" => {
                        !matches!(purpose.as_str(), "cash" | "bank" | "wallet" | "brokerage")
                    }
                    "liability" => !matches!(purpose.as_str(), "credit" | "loan"),
                    _ => true,
                })
            || !provenance_day(self.checked_day.as_deref(), day)
            || !provenance_day(self.fx_day.as_deref(), day)
            || !provenance_source(self.fx_source.as_deref())
        {
            return Err("invalid portfolio account".into());
        }
        Ok(())
    }
}

impl PortfolioHolding {
    pub(crate) fn check(&self, day: Date) -> Result<(), String> {
        if !identity(&self.id, &self.name, &self.currency)
            || !exact_integer(&self.quantity_scaled)
            || !exact_integer(&self.cost_minor)
            || !exact_integer(&self.value_minor)
            || !self.price_scaled.as_deref().is_none_or(exact_integer)
            || !matches!(self.basis.as_str(), "quote" | "cost")
            || !provenance_day(self.quote_day.as_deref(), day)
            || !provenance_day(self.fx_day.as_deref(), day)
            || !provenance_source(self.quote_source.as_deref())
            || !provenance_source(self.fx_source.as_deref())
        {
            return Err("invalid portfolio holding".into());
        }
        if self.basis == "quote" && (self.quote_day.is_none() || self.price_scaled.is_none()) {
            return Err("quote-based portfolio holding requires quote date and price".into());
        }
        let expected = if self.basis == "quote" {
            self.value_minor
                .parse::<i64>()
                .ok()
                .zip(self.cost_minor.parse::<i64>().ok())
                .and_then(|(value, cost)| value.checked_sub(cost))
                .map(|minor| minor.to_string())
        } else {
            None
        };
        if self.unrealized_minor != expected {
            return Err("portfolio holding unrealized value disagrees with quote and cost".into());
        }
        let cost = self.cost_minor.parse::<i64>().expect("checked cost");
        let expected_ratio = if cost > 0 {
            self.unrealized_minor.as_ref().map(|gain| {
                let gain = i128::from(gain.parse::<i64>().expect("checked gain"));
                let cost = i128::from(cost);
                ((gain.abs() * 1000 + cost / 2) / cost * gain.signum()).to_string()
            })
        } else {
            None
        };
        if self.unrealized_tenths != expected_ratio {
            return Err("holding unrealized percentage disagrees with exact native gain".into());
        }
        if let Some(binding) = &self.binding {
            binding.check(&self.currency)?;
        }
        if let Some(close) = &self.previous_close {
            let quoted = self.quote_day.as_deref().and_then(civil);
            if self.quote_source.as_deref().is_none_or(|s| s == "manual")
                || !exact_integer(&close.price_scaled)
                || close.price_scaled.starts_with(['-', '0'])
                || !civil(&close.day)
                    .zip(quoted)
                    .is_some_and(|(day, quoted)| day < quoted)
            {
                return Err("previous close disagrees with the current quote".into());
            }
        }
        if let Some(m) = &self.metrics {
            if !currency(&m.currency)
                || m.weight_tenths.is_some_and(|n| n > 1000)
                || m.exchange_minor.is_some() && m.lifetime_minor.is_none()
                || [
                    &m.value_minor,
                    &m.gain_minor,
                    &m.daily_minor,
                    &m.lifetime_minor,
                    &m.exchange_minor,
                    &m.fees_minor,
                    &m.average_scaled,
                    &m.quote_quantity_scaled,
                    &m.adjusted_price_scaled,
                ]
                .into_iter()
                .flatten()
                .any(|value| !exact_integer(value))
                || m.quote_quantity_scaled.is_some() != m.adjusted_price_scaled.is_some()
                || m.quote_quantity_scaled
                    .as_ref()
                    .is_some_and(|q| q.starts_with('-') || self.quote_day.is_none())
                || amount(&m.dividends_minor)? < 0
            {
                return Err("invalid holding metrics".into());
            }
            if let Some(before) = &m.quote_quantity_scaled {
                let shares = amount(&self.quantity_scaled)?;
                let quote = amount(
                    self.price_scaled
                        .as_deref()
                        .ok_or("missing original quote")?,
                )?;
                if shares <= 0
                    || m.adjusted_price_scaled
                        != Some(((amount(before)? * quote + shares / 2) / shares).to_string())
                {
                    return Err("share adjustment disagrees with the quoted units".into());
                }
            }
        }
        if self.recent.len() > 31
            || self.recent.iter().any(|p| {
                civil(&p.day).is_none_or(|d| d > day)
                    || !exact_integer(&p.price_scaled)
                    || p.price_scaled.starts_with(['-', '0'])
            })
            || self
                .recent
                .windows(2)
                .any(|p| civil(&p[0].day) >= civil(&p[1].day))
        {
            return Err("invalid recent prices".into());
        }
        Ok(())
    }
}

fn amount(value: &str) -> Result<i128, String> {
    if !exact_integer(value) {
        return Err("invalid exact portfolio amount".into());
    }
    Ok(i128::from(value.parse::<i64>().expect("validated amount")))
}

impl PortfolioSubtotal {
    fn check(&self) -> Result<(), String> {
        if !self.minor.as_deref().is_none_or(exact_integer)
            || !missing_currencies(&self.missing_currencies)
        {
            return Err("invalid portfolio subtotal or missing currencies".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllocationGroup {
    pub dimension: PortfolioDimension,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AssetFilter {
    Allocation {
        investments: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<AllocationGroup>,
    },
    Search {
        term: String,
    },
    Checks {},
    Commitments {},
}

impl AssetFilter {
    pub(crate) fn check(&self) -> Result<(), String> {
        match self {
            Self::Allocation { group: Some(g), .. } if !g.dimension.accepts_key(&g.key) => {
                Err("invalid allocation group".into())
            }
            Self::Search { term }
                if term.trim() != term
                    || term.chars().count() > 80
                    || term.chars().any(char::is_control) =>
            {
                Err("invalid asset search".into())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetKind {
    Account,
    Holding,
    Rate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetIssue {
    Movement,
    Unpriced,
    Earlier,
    MissingRate,
    EarlierRate,
    Archived,
    Closed,
    Watch,
    Reserve,
    Repayment,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetDirectoryRow {
    pub kind: AssetKind,
    pub id: String,
    pub name: String,
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub issue: Option<AssetIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetDirectoryResult {
    pub currency: String,
    pub day: String,
    #[serde(deserialize_with = "required_nullable")]
    pub allocation: Option<PortfolioAllocationSummary>,
    pub page: Page<AssetDirectoryRow>,
}

impl PortfolioDimension {
    fn accepts_key(self, key: &str) -> bool {
        match self {
            Self::Type => matches!(
                key,
                "holdings" | "bank" | "wallet" | "cash" | "brokerage" | "unclassified-cash"
            ),
            Self::Currency => currency(key),
            Self::Market => matches!(key, "funds" | "unbound" | "hk_stock" | "us_stock" | "cn_a"),
            Self::Member => {
                key == "remainder"
                    || key.split_once(':').is_some_and(|(rank, name)| {
                        matches!(rank, "1" | "2" | "3" | "4" | "5" | "6") && label(name, 86)
                    })
            }
        }
    }

    fn slices(self, summary: &PortfolioAllocationSummary) -> &[PortfolioAllocationSlice] {
        match self {
            Self::Type => &summary.by_type,
            Self::Currency => &summary.by_currency,
            Self::Market => &summary.by_market,
            Self::Member => &summary.by_member,
        }
    }
}

impl PortfolioAllocationSummary {
    pub fn check(&self) -> Result<(), String> {
        let total = amount(&self.total_minor)?;
        if self.negative_balances.len() > self.negative_asset_accounts as usize
            || self.negative_balances.is_empty() != (self.negative_asset_accounts == 0)
            || !self.negative_balances.iter().all(|(code, value)| {
                currency(code)
                    && value
                        .parse::<i128>()
                        .is_ok_and(|v| v < 0 && v.to_string() == *value)
            })
        {
            return Err("invalid excluded asset balances".into());
        }
        if total < 0
            || amount(&self.debt_minor)? < 0
            || !missing_currencies(&self.excluded_currencies)
        {
            return Err("invalid portfolio allocation total, debt or excluded currency".into());
        }
        let mut member_count = None;
        for dimension in [
            PortfolioDimension::Type,
            PortfolioDimension::Currency,
            PortfolioDimension::Market,
            PortfolioDimension::Member,
        ] {
            let slices = dimension.slices(self);
            if slices.is_empty()
                && matches!(
                    dimension,
                    PortfolioDimension::Market | PortfolioDimension::Member
                )
            {
                continue;
            }
            if dimension == PortfolioDimension::Member && slices.len() > 6 {
                return Err("too many named portfolio slices".into());
            }
            let mut keys = BTreeSet::new();
            let mut sum = 0i128;
            let mut tenths = 0u32;
            let mut count = 0u64;
            for slice in slices {
                let minor = amount(&slice.minor)?;
                if !dimension.accepts_key(&slice.key)
                    || !keys.insert(&slice.key)
                    || (dimension == PortfolioDimension::Currency
                        && self.excluded_currencies.contains(&slice.key))
                    || minor <= 0
                    || total <= 0
                    || slice.share_tenths > 1000
                    || slice.member_count == 0
                {
                    return Err("invalid portfolio allocation slice".into());
                }
                let scaled = minor * 1000;
                let floor = scaled / total;
                let ceil = (scaled + total - 1) / total;
                if !(floor..=ceil).contains(&i128::from(slice.share_tenths)) {
                    return Err("portfolio allocation share disagrees with exact amount".into());
                }
                sum += minor;
                tenths += u32::from(slice.share_tenths);
                count += u64::from(slice.member_count);
            }
            if sum != total || tenths != if total == 0 { 0 } else { 1000 } {
                return Err(
                    "portfolio allocation slices must conserve exact amount and shares".into(),
                );
            }
            if member_count.is_some_and(|previous| previous != count) {
                return Err("portfolio allocation dimensions must cover the same members".into());
            }
            member_count = Some(count);
        }
        Ok(())
    }
}

impl PortfolioResult {
    /// Checks the current-date typed response without recomputing domain totals.
    pub fn check(&self, today: &str) -> Result<(), String> {
        let day = civil(&self.day)
            .filter(|_| self.day == today)
            .ok_or("portfolio response must be for the current day")?;
        if let Some(l) = &self.liquidity
            && [
                &l.cash_minor,
                &l.reserved_minor,
                &l.upcoming_minor,
                &l.available_minor,
            ]
            .into_iter()
            .flatten()
            .any(|v| !exact_integer(v))
        {
            return Err("invalid liquidity projection".into());
        }
        if self.display_rates.iter().any(|(code, point)| {
            !matches!(code.as_str(), "USD" | "HKD")
                || !provenance_day(Some(&point.day), day)
                || !provenance_source(Some(&point.source))
                || !exact_integer(&point.rate_scaled)
                || !point.rate_scaled.parse::<i64>().is_ok_and(|rate| rate > 0)
        }) {
            return Err("invalid portfolio display rate".into());
        }
        if !currency(&self.currency)
            || !exact_integer(&self.net_minor)
            || !exact_integer(&self.assets_minor)
            || !exact_integer(&self.debt_minor)
            || !missing_currencies(&self.missing_currencies)
        {
            return Err("invalid portfolio totals or currency".into());
        }
        if let Some(comparison) = &self.comparison {
            let from = civil(&comparison.from).ok_or("invalid portfolio comparison day")?;
            let days = day
                .since(from)
                .map_err(|_| "invalid portfolio comparison window")?
                .get_days();
            let start = comparison
                .start_minor
                .parse::<i64>()
                .map_err(|_| "invalid comparison start")?;
            let end = comparison
                .end_minor
                .parse::<i64>()
                .map_err(|_| "invalid comparison end")?;
            let change = comparison
                .change_minor
                .parse::<i64>()
                .map_err(|_| "invalid comparison change")?;
            if !(1..=30).contains(&days)
                || comparison.to != self.day
                || !self.has_values
                || !self.missing_currencies.is_empty()
                || comparison.end_minor != self.net_minor
                || !exact_integer(&comparison.start_minor)
                || !exact_integer(&comparison.change_minor)
                || end.checked_sub(start) != Some(change)
                || (days < 30 && change == 0)
            {
                return Err("invalid complete portfolio comparison".into());
            }
        }
        self.accounts.check()?;
        self.holdings.check()?;
        self.debts.check()?;
        self.cash_subtotal.check()?;
        self.holdings_subtotal.check()?;
        self.debt_subtotal.check()?;
        self.allocation.check()?;
        if !missing_currencies(&self.stale_rates)
            || self
                .stale_rates
                .iter()
                .any(|c| !self.display_rates.contains_key(c))
            || self.unchecked_count > self.accounts.total.saturating_add(self.debts.total)
            || self.cost_count.saturating_add(self.earlier_count) > self.holdings.total
        {
            return Err("invalid portfolio valuation counts".into());
        }
        if self.unrealized.unavailable_count > self.holdings.total
            || self.unrealized.minor.is_some()
                != (self.holdings.total > self.unrealized.unavailable_count)
            || !self.unrealized.minor.as_deref().is_none_or(exact_integer)
        {
            return Err("invalid portfolio unrealized aggregate".into());
        }
        let mut account_ids = BTreeSet::new();
        for (kind, rows) in [
            ("asset", &self.accounts.items),
            ("liability", &self.debts.items),
        ] {
            for account in rows {
                account.check(day)?;
                if account.kind != kind || !account_ids.insert(&account.id) {
                    return Err("duplicate portfolio account identity".into());
                }
            }
        }
        let mut holding_ids = BTreeSet::new();
        for holding in &self.holdings.items {
            holding.check(day)?;
            if holding
                .metrics
                .as_ref()
                .is_some_and(|m| m.currency != self.currency)
            {
                return Err("holding unit differs from portfolio".into());
            }
            if !holding_ids.insert(&holding.id) {
                return Err("duplicate portfolio holding identity".into());
            }
        }
        if self.watchlist.len() > MAX_PORTFOLIO_WATCHLIST {
            return Err("portfolio watchlist is too long".into());
        }
        for watched in &self.watchlist {
            watched.check(day)?;
            if watched.quantity_scaled != "0" || !holding_ids.insert(&watched.id) {
                return Err("portfolio watchlist repeats a held security".into());
            }
        }
        Ok(())
    }
}

impl PortfolioHistoryResult {
    /// Checks dates, observation states and exact optional amounts. The
    /// invocation additionally checks the extension's authorized interval.
    pub fn check(&self) -> Result<(), String> {
        let (first, last) = civil(&self.from)
            .zip(civil(&self.to))
            .ok_or("invalid portfolio history interval")?;
        if !currency(&self.currency)
            || self.basis != "estimated"
            || !(1..=366).contains(&self.points.len())
            || first > last
        {
            return Err("invalid portfolio history result".into());
        }
        let mut expected = first;
        for (index, point) in self.points.iter().enumerate() {
            if point.day != expected.to_string() || !missing_currencies(&point.missing_currencies) {
                return Err("portfolio history dates or missing currencies do not match".into());
            }
            let status_ok = match point.status.as_str() {
                "complete" => {
                    point.net_minor.as_deref().is_some_and(exact_integer)
                        && point.missing_currencies.is_empty()
                }
                "missing-fx" => point.net_minor.is_none() && !point.missing_currencies.is_empty(),
                "unavailable" => point.net_minor.is_none() && point.missing_currencies.is_empty(),
                _ => false,
            };
            if !status_ok {
                return Err("portfolio history observation status does not match its value".into());
            }
            if index + 1 < self.points.len() {
                expected = expected
                    .checked_add(Span::new().days(1))
                    .map_err(|_| "invalid portfolio history point date")?;
            }
        }
        if expected != last {
            return Err("portfolio history must contain each day of its interval".into());
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn example() -> Value {
        let mut value = json!({
            "day":"2026-12-06","currency":"CNY",
            "net_minor":"-9007199254740993","assets_minor":"1000","debt_minor":"9007199254741993",
            "missing_currencies":["HKD"],"archived_account_count":3,"closed_holding_count":1,"quote_refresh":"idle","comparison":null,
            "debts":{"offset":0,"limit":16,"total":0,"items":[]},
            "cash_subtotal":{"minor":null,"missing_currencies":[]},
            "holdings_subtotal":{"minor":"1000","missing_currencies":[]},
            "debt_subtotal":{"minor":null,"missing_currencies":["HKD"]},
            "has_values":true,
            "unrealized":{"minor":"1000","unavailable_count":0},
            "allocation":{"total_minor":"0","debt_minor":"0","excluded_currencies":[],"negative_asset_accounts":0,"negative_balances":{},"by_type":[],"by_currency":[]},
            "accounts":{"offset":4,"limit":2,"total":5,"items":[{
                "id":"资产:银行卡","name":"银行卡","currency":"CNY","balance_minor":null,
                "kind":"asset","purpose":"bank","archived":false,"checked_day":null,"fx_day":"2026-12-06","fx_source":"base"
            }]},
            "holdings":{"offset":0,"limit":1,"total":9,"items":[{
                "id":"stock","name":"Stock","currency":"USD","quantity_scaled":"123000000",
                "cost_minor":"13900","value_minor":"14900","unrealized_minor":"1000","unrealized_tenths":"72","binding":null,"quote_day":"2026-12-05","price_scaled":"120000",
                "quote_source":null,"previous_close":null,"basis":"quote","fx_day":"2026-12-05","fx_source":"provider"
            }]},
            "watchlist":[]
        });
        for field in ["unchecked_count", "cost_count", "earlier_count"] {
            value[field] = json!(0);
        }
        value
    }

    #[test]
    fn previous_closes_and_watched_rows_are_consistent_with_quotes() {
        let mut value = serde_json::from_value::<PortfolioResult>(example()).unwrap();
        let close = |day: &str, price: &str| {
            Some(PortfolioClose {
                day: day.into(),
                price_scaled: price.into(),
            })
        };
        let row = &mut value.holdings.items[0];
        row.quote_source = Some("tencent".into());
        row.previous_close = close("2026-12-04", "110000");
        let watched = PortfolioHolding {
            id: "watched".into(),
            quantity_scaled: "0".into(),
            cost_minor: "0".into(),
            value_minor: "0".into(),
            unrealized_minor: None,
            unrealized_tenths: None,
            basis: "cost".into(),
            ..row.clone()
        };
        value.watchlist = vec![watched.clone()];
        value.check("2026-12-06").unwrap();
        for (source, previous) in [
            (Some("tencent"), close("2026-12-05", "110000")),
            (Some("tencent"), close("2026-12-04", "0")),
            (Some("tencent"), close("2026-12-04", "-1")),
            (Some("manual"), close("2026-12-04", "110000")),
            (None, close("2026-12-04", "110000")),
        ] {
            let mut changed = value.clone();
            changed.watchlist[0].quote_source = source.map(Into::into);
            changed.watchlist[0].previous_close = previous;
            assert!(changed.check("2026-12-06").is_err());
        }
        let mut held = value.clone();
        held.watchlist[0].id = "stock".into();
        assert!(held.check("2026-12-06").is_err());
        let mut long = value;
        long.watchlist = (0..=MAX_PORTFOLIO_WATCHLIST)
            .map(|index| PortfolioHolding {
                id: format!("watched-{index}"),
                ..watched.clone()
            })
            .collect();
        assert!(long.check("2026-12-06").is_err());
    }

    #[test]
    fn portfolio_comparison_requires_complete_exact_current_endpoints() {
        let mut value = serde_json::from_value::<PortfolioResult>(example()).unwrap();
        value.missing_currencies.clear();
        value.comparison = Some(PortfolioComparison {
            from: "2026-11-06".into(),
            to: value.day.clone(),
            start_minor: "-9007199254740994".into(),
            end_minor: value.net_minor.clone(),
            change_minor: "1".into(),
        });
        assert!(value.check("2026-12-06").is_ok());
        let wire = serde_json::to_value(&value).unwrap();
        for (pointer, bad) in [
            ("/comparison/from", json!("2026-11-05")),
            ("/comparison/to", json!("2026-12-05")),
            ("/comparison/change_minor", json!("2")),
            ("/comparison/end_minor", json!("0")),
            ("/missing_currencies", json!(["USD"])),
            ("/has_values", json!(false)),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<PortfolioResult>(changed)
                    .unwrap()
                    .check("2026-12-06")
                    .is_err(),
                "{pointer}"
            );
        }
        let mut comparison = value.comparison.clone().unwrap();
        comparison.from = "2026-12-05".into();
        comparison.start_minor = value.net_minor.clone();
        comparison.change_minor = "0".into();
        value.comparison = Some(comparison);
        assert!(value.check("2026-12-06").is_err());
    }

    fn allocation_summary() -> PortfolioAllocationSummary {
        serde_json::from_value(json!({
            "total_minor":"600","debt_minor":"100","excluded_currencies":["HKD"],"negative_asset_accounts":1,"negative_balances":{"CNY":"-3450"},
            "by_type":[{"key":"bank","minor":"200","share_tenths":333,"member_count":2},{"key":"holdings","minor":"400","share_tenths":667,"member_count":1}],
            "by_currency":[{"key":"CNY","minor":"200","share_tenths":333,"member_count":2},{"key":"USD","minor":"400","share_tenths":667,"member_count":1}]
        })).unwrap()
    }

    #[test]
    fn allocation_dimensions_conserve_exact_values_counts_and_proportions() {
        let good = allocation_summary();
        assert!(good.check().is_ok());
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, bad) in [
            ("/total_minor", json!("601")),
            ("/negative_balances", json!({})),
            ("/negative_balances", json!({"CNY":"-1","USD":"-2"})),
            ("/negative_balances", json!({"JPY":"-1"})),
            ("/negative_balances/CNY", json!("0")),
            ("/negative_balances/CNY", json!("-01")),
            ("/debt_minor", json!("-1")),
            ("/excluded_currencies", json!(["CNY"])),
            ("/excluded_currencies", json!(["USD"])),
            ("/by_type/0/key", json!("unknown")),
            ("/by_type/0/key", json!("holdings")),
            ("/by_type/0/member_count", json!(0)),
            ("/by_type/0/minor", json!("0")),
            ("/by_currency/0/member_count", json!(3)),
            ("/by_currency/0/share_tenths", json!(334)),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<PortfolioAllocationSummary>(changed)
                    .unwrap()
                    .check()
                    .is_err(),
                "{pointer}"
            );
        }
        let mut wrong = good.clone();
        wrong.by_type[0].share_tenths = 500;
        wrong.by_type[1].share_tenths = 500;
        assert!(
            wrong.check().is_err(),
            "1000 alone does not validate proportions"
        );
        let mut empty = good;
        empty.total_minor = "0".into();
        empty.by_type.clear();
        empty.by_currency.clear();
        assert!(empty.check().is_ok());
    }

    #[test]
    fn asset_new_entry_keeps_its_grant_and_scope() {
        use crate::{AssetTool, Command, Inputs, Manifest, Permission, Scope};
        let manifest=Manifest::parse(r#"{"id":"portfolio","name":"Portfolio","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-portfolio"]}"#).unwrap();
        let grants = [Permission::ReadPortfolio];
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let command = Command::OpenAssetTool {
            tool: AssetTool::NewEntry,
        };
        assert!(command.check_context(&manifest, &grants, &inputs).is_ok());
        assert!(command.check_context(&manifest, &[], &inputs).is_err());
    }

    pub(crate) fn large_portfolio() -> PortfolioResult {
        let account = |kind: &str, index: usize, balance: &str| PortfolioAccount {
            id: format!("{}-{}{:02}", kind, "\"".repeat(160), index),
            name: "🌿".repeat(80),
            currency: "USD".into(),
            balance_minor: Some(balance.into()),
            kind: kind.into(),
            purpose: None,
            card_plan: None,
            archived: false,
            checked_day: Some("2026-12-06".into()),
            fx_day: Some("2026-12-06".into()),
            fx_source: Some("🌿".repeat(160)),
        };
        let holdings = (0..16)
            .map(|index| PortfolioHolding {
                metrics: None,
                id: format!("hold-{}{:02}", "\"".repeat(170), index),
                name: "🌿".repeat(80),
                currency: "USD".into(),
                quantity_scaled: "100000000".into(),
                cost_minor: "10".into(),
                value_minor: "20".into(),
                unrealized_minor: Some("10".into()),
                unrealized_tenths: Some("1000".into()),
                binding: None,
                quote_day: Some("2026-12-06".into()),
                price_scaled: Some("200000".into()),
                quote_source: Some("🌿".repeat(160)),
                recent: (6..=30)
                    .map(|day| PortfolioClose {
                        day: format!("2026-11-{day:02}"),
                        price_scaled: i64::MAX.to_string(),
                    })
                    .chain((1..=6).map(|day| PortfolioClose {
                        day: format!("2026-12-{day:02}"),
                        price_scaled: i64::MAX.to_string(),
                    }))
                    .collect(),
                previous_close: Some(PortfolioClose {
                    day: "2026-12-05".into(),
                    price_scaled: "190000".into(),
                }),
                basis: "quote".into(),
                fx_day: Some("2026-12-06".into()),
                fx_source: Some("🌿".repeat(160)),
            })
            .collect::<Vec<_>>();
        let watchlist = holdings
            .iter()
            .enumerate()
            .map(|(index, row)| PortfolioHolding {
                id: format!("wtch-{}{:02}", "\"".repeat(170), index),
                quantity_scaled: "0".into(),
                cost_minor: "0".into(),
                value_minor: "0".into(),
                unrealized_minor: None,
                unrealized_tenths: None,
                basis: "cost".into(),
                ..row.clone()
            })
            .collect();
        let subtotal = |minor: &str| PortfolioSubtotal {
            minor: Some(minor.into()),
            missing_currencies: vec![],
        };
        PortfolioResult{
            display_rates:BTreeMap::new(),day:"2026-12-06".into(),currency:"CNY".into(),net_minor:"400".into(),assets_minor:"480".into(),debt_minor:"80".into(),missing_currencies:vec![],
            accounts:Page{offset:0,limit:16,total:16,items:(0..16).map(|index|account("asset",index,"10")).collect()},
            holdings:Page{offset:0,limit:16,total:16,items:holdings},watchlist,
            debts:Page{offset:0,limit:16,total:16,items:(0..16).map(|index|account("liability",index,"5")).collect()},
            cash_subtotal:subtotal("160"),holdings_subtotal:subtotal("320"),debt_subtotal:subtotal("80"),has_values:true,unchecked_count:0,cost_count:0,earlier_count:0,liquidity:None,stale_rates:vec![],
            allocation:serde_json::from_value(json!({"total_minor":"480","debt_minor":"80","excluded_currencies":[],"negative_asset_accounts":0,"negative_balances":{},
                "by_type":[{"key":"bank","minor":"160","share_tenths":333,"member_count":16},{"key":"holdings","minor":"320","share_tenths":667,"member_count":16}],
                "by_currency":[{"key":"USD","minor":"480","share_tenths":1000,"member_count":32}]})).unwrap(),
            unrealized:PortfolioGain{minor:Some("160".into()),unavailable_count:0},archived_account_count:0,closed_holding_count:0,quote_refresh:PortfolioQuoteRefresh::Idle,comparison:None,
        }
    }

    #[test]
    fn complete_three_page_portfolio_uses_its_dedicated_bound() {
        let portfolio = large_portfolio();
        portfolio.check("2026-12-06").unwrap();
        let value = serde_json::to_value(&portfolio).unwrap();
        let bytes = serde_json::to_vec(&value).unwrap().len();
        assert!(
            bytes > 64 * 1024 && bytes < MAX_PORTFOLIO_RESULT_BYTES,
            "{bytes}"
        );
        let mut wrong = portfolio.clone();
        wrong.accounts.items[0].kind = "liability".into();
        assert!(wrong.check("2026-12-06").is_err());
        let mut wrong = portfolio.clone();
        wrong.debts.items[0].kind = "asset".into();
        assert!(wrong.check("2026-12-06").is_err());
        let mut wrong = portfolio.clone();
        wrong.unrealized.minor = None;
        assert!(wrong.check("2026-12-06").is_err());
        let mut wrong = portfolio.clone();
        wrong.unrealized.unavailable_count = wrong.holdings.total;
        assert!(wrong.check("2026-12-06").is_err());
        let mut wrong = portfolio;
        wrong.holdings.items[0].unrealized_minor = Some("11".into());
        assert!(wrong.check("2026-12-06").is_err());
    }

    #[test]
    fn page_echoes_request_and_has_exact_remaining_count() {
        let page = Page {
            offset: 4,
            limit: 4,
            total: 6,
            items: vec![(), ()],
        };
        assert_eq!(
            page.request(),
            PageRequest {
                offset: 4,
                limit: 4
            }
        );
        assert!(page.check().is_ok());
        assert!(
            Page {
                items: vec![()],
                ..page.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Page {
                items: vec![(), (), ()],
                ..page.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Page {
                offset: u32::MAX,
                limit: 16,
                total: u32::MAX - 1,
                items: Vec::<()>::new()
            }
            .check()
            .is_ok()
        );
        assert!(
            Page {
                limit: 0,
                ..page.clone()
            }
            .check()
            .is_err()
        );
        assert!(Page { limit: 17, ..page }.check().is_err());
    }

    #[test]
    fn portfolio_checks_exact_numbers_native_provenance_and_current_day() {
        let value = example();
        let parse = |value: &Value| serde_json::from_value::<PortfolioResult>(value.clone());
        let result = parse(&value).unwrap();
        assert!(result.check("2026-12-06").is_ok());
        assert!(result.check("2026-12-07").is_err());
        assert!(result.accounts.items[0].balance_minor.is_none());
        assert_eq!(serde_json::to_value(&result).unwrap(), value);
        for invalid in ["00", "+1", "-0", "1.0", "1e2", "9223372036854775808"] {
            let mut changed = value.clone();
            changed["net_minor"] = json!(invalid);
            assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
        }
        for (path, bad) in [
            ("/currency", json!("EUR")),
            ("/missing_currencies", json!(["CNY"])),
            ("/missing_currencies", json!(["HKD", "HKD"])),
            ("/holdings/items/0/currency", json!("EUR")),
            ("/holdings/items/0/quote_day", json!("2026-12-07")),
            ("/holdings/items/0/fx_day", json!("2026-12-32")),
            ("/holdings/items/0/quote_day", json!(null)),
            ("/holdings/items/0/price_scaled", json!("1.2")),
            ("/holdings/items/0/basis", json!("last")),
            ("/holdings/items/0/fx_source", json!("")),
            ("/accounts/items/0/checked_day", json!("2026-12-07")),
            ("/accounts/items/0/kind", json!("category")),
            ("/accounts/items/0/id", json!(" trailing ")),
            ("/accounts/items/0/name", json!("line\nbreak")),
            ("/accounts/items/0/balance_minor", json!("1e3")),
        ] {
            let mut changed = value.clone();
            *changed.pointer_mut(path).unwrap() = bad;
            assert!(
                parse(&changed).unwrap().check("2026-12-06").is_err(),
                "{path}"
            );
        }
        let mut changed = value.clone();
        changed["accounts"]["limit"] = json!(3);
        changed["accounts"]["total"] = json!(10);
        assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
        changed["accounts"]["limit"] = json!(2);
        changed["accounts"]["total"] = json!(6);
        let dup = changed["accounts"]["items"][0].clone();
        changed["accounts"]["items"]
            .as_array_mut()
            .unwrap()
            .push(dup);
        assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
        let mut changed = value.clone();
        changed["holdings"]["limit"] = json!(2);
        let dup = changed["holdings"]["items"][0].clone();
        changed["holdings"]["items"]
            .as_array_mut()
            .unwrap()
            .push(dup);
        assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
    }

    #[test]
    fn required_nullable_fields_are_not_optional_wire_properties() {
        let value = example();
        for (path, key) in [
            ("/accounts/items/0", "balance_minor"),
            ("/accounts/items/0", "checked_day"),
            ("/accounts/items/0", "fx_day"),
            ("/accounts/items/0", "fx_source"),
            ("/holdings/items/0", "quote_day"),
            ("/holdings/items/0", "price_scaled"),
            ("/holdings/items/0", "quote_source"),
            ("/holdings/items/0", "fx_day"),
            ("/holdings/items/0", "fx_source"),
        ] {
            let mut changed = value.clone();
            changed
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            assert!(
                serde_json::from_value::<PortfolioResult>(changed).is_err(),
                "{path}/{key}"
            );
        }
    }

    #[test]
    fn portfolio_history_full_year_is_bounded_by_complete_civil_day_rows() {
        let start = civil("2025-12-06").unwrap();
        let points = std::iter::successors(Some(start), |day| day.tomorrow().ok())
            .take(366)
            .map(|day| PortfolioHistoryPoint {
                day: day.to_string(),
                net_minor: Some(i64::MIN.to_string()),
                missing_currencies: Vec::new(),
                status: "complete".into(),
            })
            .collect();
        let mut result = PortfolioHistoryResult {
            from: start.to_string(),
            to: "2026-12-06".into(),
            basis: "estimated".into(),
            currency: "CNY".into(),
            points,
        };
        assert!(result.check().is_ok());
        assert!(serde_json::to_vec(&result).unwrap().len() < 64 * 1024);
        result.to = "2026-12-07".into();
        result.points.push(PortfolioHistoryPoint {
            day: result.to.clone(),
            net_minor: None,
            missing_currencies: vec![],
            status: "unavailable".into(),
        });
        assert!(result.check().is_err());
    }

    #[test]
    fn history_points_use_exact_dates_and_explicit_unavailable_amounts() {
        let value = json!({
            "from":"2026-12-04","to":"2026-12-06","basis":"estimated","currency":"CNY",
            "points":[
                {"day":"2026-12-04","net_minor":"0","missing_currencies":[],"status":"complete"},
                {"day":"2026-12-05","net_minor":null,"missing_currencies":["USD"],"status":"missing-fx"},
                {"day":"2026-12-06","net_minor":null,"missing_currencies":[],"status":"unavailable"}
            ]
        });
        let parse = |value: Value| serde_json::from_value::<PortfolioHistoryResult>(value);
        assert!(parse(value.clone()).unwrap().check().is_ok());
        for (path, bad) in [
            ("/points/0/day", json!("2026-12-05")),
            ("/points/0/net_minor", json!(null)),
            ("/points/1/net_minor", json!("0")),
            ("/points/1/missing_currencies", json!([])),
            ("/points/2/status", json!("complete")),
            ("/points/2/missing_currencies", json!(["USD"])),
            ("/points/2/status", json!("unknown")),
            ("/to", json!("2026-12-07")),
            ("/currency", json!("EUR")),
            ("/basis", json!("recorded")),
        ] {
            let mut changed = value.clone();
            *changed.pointer_mut(path).unwrap() = bad;
            assert!(parse(changed).unwrap().check().is_err(), "{path}");
        }
        let mut changed = value.clone();
        changed["points"].as_array_mut().unwrap().remove(1);
        assert!(parse(changed).unwrap().check().is_err());
        let mut changed = value;
        changed["points"][1]
            .as_object_mut()
            .unwrap()
            .remove("net_minor");
        assert!(parse(changed).is_err());
    }
}
