//! Exact selected holding and its bounded local price/trade history.
//! Querying never requests network data; refresh is an explicit owner action.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{
    Span, Timestamp,
    civil::{Date, DateTime},
};
use serde::{Deserialize, Serialize};

use crate::{
    EntryPointKind, Manifest, Page, PortfolioHolding, RouteParam, Scope,
    io::{civil, exact_integer, required_nullable},
    record_query::{exact_time, own_account},
};

pub type HoldingOverlay = (Option<String>, Option<(String, String)>);

/// Prices and pages use up to 93,424 bytes, plus a monthly overlay (at most
/// 30 observed days with a trade identity and the closing unit cost):
/// up to 106 price observations (trend90 + page16, 711 bytes each),
/// 16 trades (955 each), binding, valuation and provenance.
pub const MAX_HOLDING_DETAIL_RESULT_BYTES: usize = 112 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HoldingPeriod {
    Week,
    #[default]
    Month,
    Quarter,
    YearToDate,
    Year,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingDetailResult {
    pub day: String,
    pub holding: PortfolioHolding,
    #[serde(deserialize_with = "required_nullable")]
    pub average_price_scaled: Option<String>,
    pub realized_minor: String,
    pub dividends_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub closed_at: Option<String>,
    pub realized_total_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub quote_observation: Option<HoldingQuoteObservation>,
    pub period: HoldingPeriod,
    pub from: String,
    pub to: String,
    pub prices: Page<HoldingPricePoint>,
    pub trend: Vec<HoldingPricePoint>,
    /// Monthly trend only. Aligned closing cost and last trade on each observed day.
    pub overlay: Vec<HoldingOverlay>,
    pub trades: Page<HoldingTrade>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingBinding {
    pub market: String,
    pub symbol: String,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingQuoteObservation {
    #[serde(deserialize_with = "required_nullable")]
    pub observed_at: Option<String>,
    pub previous_close: bool,
    pub earlier: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingPricePoint {
    pub day: String,
    pub price_scaled: String,
    #[serde(deserialize_with = "required_nullable")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingTrade {
    pub id: String,
    pub day: String,
    pub time: String,
    pub kind: String,
    pub quantity_scaled: String,
    pub price_scaled: String,
    pub amount_minor: String,
    pub fee_minor: String,
    /// Native acquisition cost (opening), signed cash debit (buy), or net cash receipt.
    pub settlement_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub cash_account: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum HoldingAction {
    Record {},
    Alert {},
    Journal {},
    EditHolding {},
    UpdatePrice {},
    BindListing {},
    PriceHistory {},
    ExplorePrices {
        period: HoldingPeriod,
        #[serde(deserialize_with = "required_nullable")]
        cursor: Option<String>,
    },
    OpenTrade {
        id: String,
        day: String,
    },
    RefreshPrices {
        period: HoldingPeriod,
    },
}

pub(crate) fn valid_holding_detail_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 30 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub(crate) fn holding_feature_id<'a>(manifest: &Manifest, scope: &'a Scope) -> Option<&'a str> {
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    if manifest.entry_point(EntryPointKind::HoldingDetail) != Some(route.as_str())
        || params.len() != 1
    {
        return None;
    }
    match params.get("id")? {
        RouteParam::Text(id) if valid_holding_detail_id(id) => Some(id),
        _ => None,
    }
}

pub(crate) fn holding_read_scope(manifest: &Manifest, scope: &Scope, id: &str) -> bool {
    holding_feature_id(manifest, scope) == Some(id)
        || matches!(scope,Scope::Holding{id:scoped} if scoped==id && valid_holding_detail_id(scoped))
}

fn trade_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 180 && !id.chars().any(char::is_control)
}

fn amount(value: &str) -> Result<i64, String> {
    if !exact_integer(value) {
        return Err("invalid exact native holding amount".into());
    }
    value.parse().map_err(|_| "invalid native amount".into())
}

fn gross(quantity: i64, price: i64) -> Option<i64> {
    // Both quantities and prices are native millionths; gross is minor units.
    const DIVISOR: i128 = 10_000_000_000;
    i64::try_from((i128::from(quantity) * i128::from(price) + DIVISOR / 2) / DIVISOR).ok()
}

impl HoldingPeriod {
    pub(crate) fn is_month(&self) -> bool {
        *self == Self::Month
    }

    pub(crate) fn expected_start(self, today: Date) -> Option<Date> {
        match self {
            Self::Week => Some(today.saturating_sub(Span::new().days(6))),
            Self::Month => Some(today.saturating_sub(Span::new().days(29))),
            Self::Quarter => Some(today.saturating_sub(Span::new().days(89))),
            Self::YearToDate => Some(today.first_of_year().yesterday().unwrap_or(Date::MIN)),
            Self::Year => Some(
                today
                    .checked_sub(Span::new().years(1))
                    .and_then(Date::tomorrow)
                    .unwrap_or(Date::MIN),
            ),
            Self::All => None,
        }
    }
}

impl HoldingBinding {
    pub(crate) fn check(&self, currency: &str) -> Result<(), String> {
        let symbol = &self.symbol;
        let valid = match (self.market.as_str(), self.currency.as_str()) {
            ("cn_a", "CNY") => {
                symbol.len() == 6
                    && symbol.bytes().all(|b| b.is_ascii_digit())
                    && (matches!(
                        symbol.as_bytes()[0],
                        b'5' | b'6' | b'0' | b'1' | b'3' | b'4' | b'8'
                    ) || symbol.starts_with("920"))
            }
            ("hk_stock", "HKD") => {
                let code = symbol.strip_suffix(".HK").unwrap_or(symbol);
                (4..=5).contains(&code.len())
                    && code.bytes().all(|b| b.is_ascii_digit())
                    && !code.bytes().all(|b| b == b'0')
            }
            ("us_stock", "USD") => {
                symbol.len() <= 15
                    && symbol
                        .bytes()
                        .next()
                        .is_some_and(|b| b.is_ascii_uppercase())
                    && symbol.bytes().all(|b| {
                        b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-')
                    })
            }
            _ => false,
        };
        if !valid || self.currency != currency {
            return Err("invalid native holding listing binding".into());
        }
        Ok(())
    }
}

impl HoldingPricePoint {
    fn check(&self, from: Date, to: Date) -> Result<Date, String> {
        let date = civil(&self.day)
            .filter(|day| (from..=to).contains(day))
            .ok_or("holding price date outside selected range")?;
        if amount(&self.price_scaled)? <= 0
            || self.source.as_ref().is_some_and(|source| {
                source.trim().is_empty()
                    || source.chars().count() > 160
                    || source.chars().any(char::is_control)
            })
        {
            return Err("invalid native holding price or source".into());
        }
        Ok(date)
    }
}

impl HoldingTrade {
    fn check(&self, today: Date, currency: &str) -> Result<Date, String> {
        let day = civil(&self.day)
            .filter(|day| *day <= today)
            .ok_or("invalid holding trade day")?;
        if !trade_id(&self.id) || !exact_time(&self.time) {
            return Err("invalid holding trade identity or time".into());
        }
        let quantity = amount(&self.quantity_scaled)?;
        let price = amount(&self.price_scaled)?;
        let value = amount(&self.amount_minor)?;
        let fee = amount(&self.fee_minor)?;
        let settlement = amount(&self.settlement_minor)?;
        let valid_cash = self.cash_account.as_ref().is_some_and(|account| {
            own_account(account, currency)
                && account.starts_with("资产")
                && !account
                    .split_once(':')
                    .is_some_and(|(_, name)| name.starts_with("持仓·"))
        });
        if fee < 0 {
            return Err("invalid holding fee".into());
        }
        let valid = match self.kind.as_str() {
            "dividend" => {
                quantity == 0
                    && price == 0
                    && value > fee
                    && valid_cash
                    && value.checked_sub(fee) == Some(settlement)
            }
            "opening" | "buy" | "sell" if quantity > 0 && price > 0 && value == 0 => {
                let gross = gross(quantity, price)
                    .ok_or("holding trade settlement exceeds native money")?;
                match self.kind.as_str() {
                    "opening" => {
                        fee == 0 && self.cash_account.is_none() && gross > 0 && settlement == gross
                    }
                    "buy" => {
                        valid_cash
                            && gross
                                .checked_add(fee)
                                .is_some_and(|amount| amount > 0 && settlement == -amount)
                    }
                    "sell" => {
                        valid_cash && gross >= fee && gross.checked_sub(fee) == Some(settlement)
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        if !valid {
            return Err("holding trade disagrees with native kind or settlement".into());
        }
        Ok(day)
    }
}

impl HoldingDetailResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let day = civil(&self.day)
            .filter(|_| self.day == today)
            .ok_or("holding detail must describe today")?;
        let holding = &self.holding;
        holding.check(day)?;
        if !valid_holding_detail_id(&holding.id) {
            return Err("invalid native security identity".into());
        }
        let quantity = amount(&holding.quantity_scaled)?;
        let cost = amount(&holding.cost_minor)?;
        let value = amount(&holding.value_minor)?;
        let realized = amount(&self.realized_minor)?;
        let dividends = amount(&self.dividends_minor)?;
        if quantity < 0
            || cost < 0
            || value < 0
            || dividends < 0
            || self.realized_total_minor
                != (i128::from(realized) + i128::from(dividends)).to_string()
        {
            return Err("invalid holding position or realized total".into());
        }
        if quantity == 0
            && (cost != 0
                || value != 0
                || holding.basis != "cost"
                || holding.unrealized_minor.is_some())
        {
            return Err("closed or untraded holding cannot have open position valuation".into());
        }
        if let Some(closed) = &self.closed_at
            && (quantity != 0
                || !closed
                    .parse::<DateTime>()
                    .is_ok_and(|at| at.to_string() == *closed && at.date() <= day))
        {
            return Err("invalid holding closing provenance".into());
        }
        let expected_average = (quantity > 0)
            .then(|| {
                let divisor = i128::from(quantity) * 100;
                i64::try_from((i128::from(cost) * 1_000_000_000_000 + divisor / 2) / divisor)
                    .ok()
                    .map(|n| n.to_string())
            })
            .flatten();
        if self.average_price_scaled != expected_average {
            return Err("holding average price disagrees with native cost and quantity".into());
        }
        if holding.quote_day.is_some() != holding.price_scaled.is_some()
            || holding.quote_day.is_some() != self.quote_observation.is_some()
            || (holding.quote_day.is_none() && holding.quote_source.is_some())
            || holding
                .price_scaled
                .as_ref()
                .is_some_and(|price| amount(price).is_ok_and(|price| price <= 0))
        {
            return Err("holding quote and observation provenance disagree".into());
        }
        if quantity > 0 && (holding.basis == "quote") != holding.quote_day.is_some() {
            return Err("open holding valuation basis disagrees with observed quote".into());
        }
        if quantity > 0 {
            let expected_value = if holding.basis == "quote" {
                gross(
                    quantity,
                    amount(
                        holding
                            .price_scaled
                            .as_deref()
                            .ok_or("missing quote price")?,
                    )?,
                )
                .ok_or("holding valuation exceeds native money")?
            } else {
                cost
            };
            if value != expected_value {
                return Err("holding valuation disagrees with native quote or cost".into());
            }
        }
        if let Some(observation) = &self.quote_observation
            && ((observation.previous_close && observation.observed_at.is_none())
                || observation.observed_at.as_ref().is_some_and(|at| {
                    !at.parse::<Timestamp>()
                        .is_ok_and(|timestamp| timestamp.to_string() == *at)
                }))
        {
            return Err("invalid holding quote timestamp provenance".into());
        }
        let from = civil(&self.from)
            .filter(|date| *date <= day)
            .ok_or("invalid holding price range")?;
        if civil(&self.to) != Some(day)
            || self
                .period
                .expected_start(day)
                .is_some_and(|expected| from != expected)
        {
            return Err("holding price range disagrees with selected period".into());
        }
        self.prices.check()?;
        if self.trend.len() != self.prices.total.min(90) as usize {
            return Err("holding trend must contain bounded actual observations".into());
        }
        if !self.overlay.is_empty()
            && (self.period != HoldingPeriod::Month
                || self.overlay.len() != self.trend.len()
                || self.overlay.len() > 30)
        {
            return Err("invalid holding overlay length".into());
        }
        for (cost, trade) in &self.overlay {
            if cost
                .as_ref()
                .is_some_and(|v| !amount(v).is_ok_and(|n| n >= 0))
                || trade.as_ref().is_some_and(|(id, kind)| {
                    !trade_id(id)
                        || !matches!(kind.as_str(), "opening" | "buy" | "sell" | "dividend")
                })
            {
                return Err("invalid holding overlay".into());
            }
        }
        let mut trend_days = BTreeMap::new();
        let mut prior = None;
        for point in &self.trend {
            let date = point.check(from, day)?;
            if prior.is_some_and(|old| date <= old) {
                return Err("holding trend must be ascending unique observed dates".into());
            }
            prior = Some(date);
            trend_days.insert(date, point);
        }
        let selected_quote = holding
            .quote_day
            .as_ref()
            .filter(|date| civil(date).is_some_and(|date| (from..=day).contains(&date)));
        match (selected_quote, self.trend.last()) {
            (Some(quote_day), Some(last))
                if &last.day == quote_day
                    && Some(&last.price_scaled) == holding.price_scaled.as_ref()
                    && last.source == holding.quote_source => {}
            (None, None) => {}
            _ => {
                return Err("holding trend latest observation disagrees with current quote".into());
            }
        }
        if self.period == HoldingPeriod::All
            && self
                .trend
                .first()
                .map_or(from != day, |point| point.day != self.from)
        {
            return Err("all holding price range must start at first actual observation".into());
        }
        let mut prior = None;
        for point in &self.prices.items {
            let date = point.check(from, day)?;
            if prior.is_some_and(|old| date >= old)
                || (self.prices.total <= 90 && !trend_days.contains_key(&date))
                || trend_days
                    .get(&date)
                    .is_some_and(|observed| *observed != point)
            {
                return Err("holding price page or trend observations disagree".into());
            }
            prior = Some(date);
        }
        if self.prices.total <= 90
            && !self
                .trend
                .iter()
                .rev()
                .skip(self.prices.offset as usize)
                .take(usize::from(self.prices.limit))
                .eq(self.prices.items.iter())
        {
            return Err("holding price page does not match complete observed series offset".into());
        }
        if self.prices.offset == 0
            && self
                .prices
                .items
                .first()
                .is_some_and(|point| self.trend.last() != Some(point))
        {
            return Err("holding sampled trend must retain latest observation".into());
        }
        if self
            .prices
            .offset
            .saturating_add(self.prices.items.len() as u32)
            == self.prices.total
            && self
                .prices
                .items
                .last()
                .is_some_and(|point| self.trend.first() != Some(point))
        {
            return Err("holding sampled trend must retain earliest observation".into());
        }
        self.trades.check()?;
        let mut ids = BTreeSet::new();
        let mut previous = None;
        for trade in &self.trades.items {
            let day = trade.check(day, &holding.currency)?;
            let order = (day, trade.time.as_str());
            if !ids.insert(&trade.id) || previous.is_some_and(|old| order > old) {
                return Err("holding trade page has duplicate identities or invalid order".into());
            }
            previous = Some(order);
        }
        Ok(())
    }
}

impl HoldingAction {
    pub(crate) fn check(&self, today: Option<Date>) -> Result<(), String> {
        if let Self::ExplorePrices {
            cursor: Some(day), ..
        } = self
            && civil(day).is_none_or(|d| today.is_some_and(|t| d > t))
        {
            return Err("invalid price cursor".into());
        }
        if let Self::OpenTrade { id, day } = self
            && (!trade_id(id)
                || !civil(day).is_some_and(|day| today.is_none_or(|today| day <= today)))
        {
            return Err("invalid native holding trade identity or date".into());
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
        Manifest::parse(r#"{"id":"holding-reader","name":"Holdings","version":"1.0.0","api":"4","slots":["extension-page","holding-details"],"page_tab":"assets","permissions":["read-portfolio","read-holding-details"],"routes":[{"id":"holding","title":"Holding","params":{"id":"text"}},{"id":"other","title":"Other","params":{"id":"text"}}],"entry_points":[{"kind":"holding-detail","route":"holding"}]}"#).unwrap()
    }

    pub(crate) fn feature(id: &str) -> Scope {
        Scope::Feature {
            route: "holding".into(),
            params: [("id".into(), RouteParam::Text(id.into()))]
                .into_iter()
                .collect(),
        }
    }

    fn result() -> HoldingDetailResult {
        let points = vec![
            json!({"day":"2026-11-09","price_scaled":"13000000","source":"manual"}),
            json!({"day":"2026-12-02","price_scaled":"14000000","source":null}),
            json!({"day":"2026-12-05","price_scaled":"15000000","source":"tencent"}),
        ];
        serde_json::from_value(json!({
            "day":"2026-12-06","holding":{"id":"stock-1","name":"Stock","currency":"USD","quantity_scaled":"2000000","cost_minor":"2500","value_minor":"3000","unrealized_minor":"500","unrealized_tenths":"200","binding":{"market":"us_stock","symbol":"ABC","currency":"USD"},"quote_day":"2026-12-05","price_scaled":"15000000","quote_source":"tencent","previous_close":null,"basis":"quote","fx_day":"2026-12-05","fx_source":"manual"},
            "average_price_scaled":"12500000","realized_minor":"-100","dividends_minor":"200","closed_at":null,"realized_total_minor":"100",
            "quote_observation":{"observed_at":"2026-12-05T13:30:00Z","previous_close":false,"earlier":true},
            "period":"month","from":"2026-11-07","to":"2026-12-06",
            "prices":{"offset":0,"limit":16,"total":3,"items":points.iter().rev().collect::<Vec<_>>()},
            "trend":points,"overlay":[],
            "trades":{"offset":0,"limit":16,"total":2,"items":[
                {"id":"div-1","day":"2026-12-04","time":"08:30:00","kind":"dividend","quantity_scaled":"0","price_scaled":"0","amount_minor":"200","fee_minor":"0","settlement_minor":"200","cash_account":"资产/USD:Bank"},
                {"id":"buy-1","day":"2026-11-08","time":"09:30:00","kind":"buy","quantity_scaled":"2000000","price_scaled":"12000000","amount_minor":"0","fee_minor":"100","settlement_minor":"-2500","cash_account":"资产/USD:Bank"}
            ]}
        })).unwrap()
    }

    #[test]
    fn holding_detail_checks_native_arithmetic_binding_and_actual_price_dates() {
        let good = result();
        good.check("2026-12-06").unwrap();
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, bad) in [
            ("/day", json!("2026-12-05")),
            ("/holding/id", json!("bad/id")),
            ("/holding/quantity_scaled", json!("-1")),
            ("/holding/value_minor", json!("3001")),
            ("/average_price_scaled", json!("12500001")),
            ("/realized_total_minor", json!("101")),
            ("/holding/unrealized_tenths", json!("201")),
            ("/closed_at", json!("2026-12-05T00:00:00")),
            ("/holding/binding/currency", json!("CNY")),
            ("/holding/binding/symbol", json!("abc")),
            (
                "/quote_observation/observed_at",
                json!("2026-12-05T13:30:00"),
            ),
            ("/period", json!("week")),
            ("/from", json!("2026-11-06")),
            ("/trend/0/day", json!("2026-12-06")),
            ("/trend/2/price_scaled", json!("15000001")),
            ("/trend/2/source", json!("manual")),
            ("/prices/items/0/day", json!("2026-12-07")),
            ("/prices/items/0/price_scaled", json!("15000001")),
            ("/trades/items/0/amount_minor", json!("0")),
            ("/trades/items/0/cash_account", json!("负债/USD:Card")),
            ("/trades/items/1/cash_account", json!("资产:Bank")),
            ("/trades/items/1/amount_minor", json!("100")),
            ("/trades/items/1/fee_minor", json!("-1")),
            ("/trades/items/1/settlement_minor", json!("2500")),
            ("/trades/items/1/price_scaled", json!("0")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<HoldingDetailResult>(changed)
                    .unwrap()
                    .check("2026-12-06")
                    .is_err(),
                "{pointer}"
            );
        }
        let mut wrong_page = good.clone();
        wrong_page.prices.offset = 1;
        wrong_page.prices.limit = 1;
        wrong_page.prices.items.truncate(1);
        assert!(wrong_page.check("2026-12-06").is_err());
        let mut closed = good.clone();
        closed.holding.quantity_scaled = "0".into();
        closed.holding.cost_minor = "0".into();
        closed.holding.value_minor = "0".into();
        closed.holding.basis = "cost".into();
        closed.holding.unrealized_minor = None;
        closed.average_price_scaled = None;
        closed.holding.unrealized_tenths = None;
        closed.closed_at = Some("2026-12-06T09:30:00.123".into());
        assert!(
            closed.check("2026-12-06").is_ok(),
            "closed position retains actual quote provenance"
        );
        let mut no_quote = good;
        no_quote.holding.value_minor = no_quote.holding.cost_minor.clone();
        no_quote.holding.basis = "cost".into();
        no_quote.holding.quote_day = None;
        no_quote.holding.price_scaled = None;
        no_quote.holding.quote_source = None;
        no_quote.holding.unrealized_minor = None;
        no_quote.holding.unrealized_tenths = None;
        no_quote.quote_observation = None;
        no_quote.trend.clear();
        no_quote.prices.items.clear();
        no_quote.prices.total = 0;
        assert!(
            no_quote.check("2026-12-06").is_ok(),
            "no quote is not a fabricated zero price"
        );
    }

    #[test]
    fn holding_detail_scope_and_actions_are_exact_and_read_only_contributions() {
        let manifest = manifest();
        let grants = [Permission::ReadPortfolio, Permission::ReadHoldingDetails];
        let page = PageRequest {
            offset: 0,
            limit: 16,
        };
        let query = Effect::Query {
            id: "holding".into(),
            query: Query::HoldingDetail {
                id: "stock-1".into(),
                period: HoldingPeriod::Month,
                trades: page,
                prices: page,
            },
        };
        let response = Interaction::QueryResult {
            id: "holding".into(),
            query: QueryKind::HoldingDetail,
            value: serde_json::to_value(result()).unwrap(),
        };
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let command = Effect::Command {
            command: Command::HoldingAction {
                id: "stock-1".into(),
                target: HoldingAction::RefreshPrices {
                    period: HoldingPeriod::Year,
                },
            },
        };
        for (scope, can_read, can_act) in [
            (feature("stock-1"), true, true),
            (
                Scope::Holding {
                    id: "stock-1".into(),
                },
                true,
                false,
            ),
            (feature("stock-2"), false, false),
            (
                Scope::Holding {
                    id: "stock-2".into(),
                },
                false,
                false,
            ),
            (
                Scope::Feature {
                    route: "other".into(),
                    params: [("id".into(), RouteParam::Text("stock-1".into()))]
                        .into_iter()
                        .collect(),
                },
                false,
                false,
            ),
            (Scope::Page, false, false),
        ] {
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                query
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_ok(),
                can_read
            );
            assert_eq!(
                response
                    .check(&manifest, &grants, &inputs, Slot::ExtensionPage)
                    .is_ok(),
                can_read
            );
            assert_eq!(
                command
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok(),
                can_act
            );
            for denied in [&grants[..1], &grants[1..]] {
                assert!(
                    query
                        .check_context(&manifest, denied, &inputs, None)
                        .is_err()
                );
                assert!(
                    response
                        .check(&manifest, denied, &inputs, Slot::ExtensionPage)
                        .is_err()
                );
                assert!(
                    command
                        .check_context(&manifest, denied, &inputs, Some(&action))
                        .is_err()
                );
            }
            assert!(
                command
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_err()
            );
        }
        assert!(
            serde_json::from_value::<HoldingAction>(json!({"type":"record","id":"other"})).is_err()
        );
        let invalid = Effect::Command {
            command: Command::HoldingAction {
                id: "stock-1".into(),
                target: HoldingAction::OpenTrade {
                    id: "trade".into(),
                    day: "2026-12-07".into(),
                },
            },
        };
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: feature("stock-1"),
            ..Default::default()
        };
        assert!(
            invalid
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_err()
        );
    }

    pub(crate) fn large_result() -> HoldingDetailResult {
        let mut result = result();
        let today = civil(&result.day).unwrap();
        let first = today.checked_sub(Span::new().days(89)).unwrap();
        result.period = HoldingPeriod::Quarter;
        result.from = first.to_string();
        result.trend = (0..90)
            .map(|offset| HoldingPricePoint {
                day: first
                    .checked_add(Span::new().days(offset))
                    .unwrap()
                    .to_string(),
                price_scaled: "15000000".into(),
                source: Some("🌿".repeat(160)),
            })
            .collect();
        result.holding.quote_day = Some(result.day.clone());
        result.holding.quote_source = Some("🌿".repeat(160));
        result.holding.fx_source = Some("🌿".repeat(160));
        result.prices = Page {
            offset: 0,
            limit: 16,
            total: 90,
            items: result.trend.iter().rev().take(16).cloned().collect(),
        };
        result.trades = Page {
            offset: 0,
            limit: 16,
            total: 17,
            items: (0..16)
                .map(|index| HoldingTrade {
                    id: format!("{}{:02}", "\"".repeat(178), index),
                    day: "2026-12-04".into(),
                    time: "12:00:00".into(),
                    kind: "dividend".into(),
                    quantity_scaled: "0".into(),
                    price_scaled: "0".into(),
                    amount_minor: "100".into(),
                    fee_minor: "0".into(),
                    settlement_minor: "100".into(),
                    cash_account: Some(format!("资产/USD:{}", "🌿".repeat(40))),
                })
                .collect(),
        };
        result.dividends_minor = "1600".into();
        result.realized_total_minor = "1500".into();
        result
    }

    #[test]
    fn full_holding_price_and_trade_pages_fit_specialized_result_bound() {
        let result = large_result();
        result.check("2026-12-06").unwrap();
        let value = serde_json::to_value(result).unwrap();
        let bytes = serde_json::to_vec(&value).unwrap().len();
        assert!(
            bytes > 64 * 1024 && bytes < MAX_HOLDING_DETAIL_RESULT_BYTES,
            "{bytes}"
        );
        let manifest = manifest();
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: feature("stock-1"),
            ..Default::default()
        };
        let event = Interaction::QueryResult {
            id: "holding".into(),
            query: QueryKind::HoldingDetail,
            value: value.clone(),
        };
        event
            .check(
                &manifest,
                &[Permission::ReadPortfolio, Permission::ReadHoldingDetails],
                &inputs,
                Slot::ExtensionPage,
            )
            .unwrap();
        let mut finance = manifest;
        finance.permissions.push(Permission::ReadFinance);
        finance.inputs.transactions_days = Some(7);
        let other = Interaction::QueryResult {
            id: "spend".into(),
            query: QueryKind::Spending,
            value,
        };
        assert!(
            other
                .check(
                    &finance,
                    &[Permission::ReadFinance],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
    }
}
