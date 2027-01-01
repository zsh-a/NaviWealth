//! A native-currency portfolio: exact quantities/prices, moving-average cost and
//! confirmed trades. Cash and security cost share the double-entry journal.
pub mod store;

use crate::{
    account::{Account, AccountKind, defaults},
    assets,
    currency::{Currency, FxRate, Reporting},
    journal::{Posting, Source, Transaction},
    money::Minor,
};
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const SCALE: i64 = 1_000_000;
pub const ACCOUNT_PREFIX: &str = "持仓·";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Security {
    pub id: String,
    pub name: String,
    pub account: Account,
}
impl Security {
    pub const MAX_NAME: usize = 40;

    pub fn name_key(name: &str) -> String {
        name.trim().to_lowercase()
    }
    pub fn new(id: &str, name: &str) -> Result<Self, Error> {
        Self::new_in(id, name, Currency::CNY)
    }
    pub fn currency(&self) -> Currency {
        self.account.currency()
    }
    pub fn new_in(id: &str, name: &str, currency: Currency) -> Result<Self, Error> {
        let name = name.trim();
        if id.is_empty()
            || id.len() > 30
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            || name.is_empty()
            || name.chars().count() > Self::MAX_NAME
            || name.chars().any(char::is_control)
        {
            return Err(Error::Invalid);
        }
        Ok(Self {
            id: id.into(),
            name: name.into(),
            account: Account::new_in(
                AccountKind::Assets,
                &format!("{ACCOUNT_PREFIX}{id}"),
                currency,
            )
            .map_err(|_| Error::Invalid)?,
        })
    }
}

fn fit_name(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    let prefix: String = trimmed.chars().take(max_chars).collect();
    // Prefer cutting cleanly at the last whitespace when it keeps most of the name.
    let tidy = match prefix.rfind(char::is_whitespace) {
        Some(pos) if pos >= prefix.len() / 2 => &prefix[..pos],
        _ => prefix.as_str(),
    };
    tidy.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '-' | '/' | '·'))
        .to_owned()
}

/// Suggests a valid, conflict-free display name for a catalog listing.
/// Preserves the listing name verbatim when it fits within [`Security::MAX_NAME`]
/// and does not collide with an existing security; otherwise trims cleanly or
/// appends the ticker symbol (e.g. `Alphabet Inc. (GOOGL)`).
pub fn suggested_name(preferred: &str, symbol: &str, existing: &[Security]) -> String {
    let taken = |candidate: &str| {
        let key = Security::name_key(candidate);
        existing.iter().any(|s| Security::name_key(&s.name) == key)
    };
    let sym = fit_name(symbol, Security::MAX_NAME);
    let base = fit_name(preferred, Security::MAX_NAME);
    let base = if base.is_empty() { sym.clone() } else { base };
    if !base.is_empty() && !taken(&base) {
        return base;
    }
    if !sym.is_empty() {
        let suffix = format!(" ({sym})");
        let suffix_len = suffix.chars().count();
        if suffix_len < Security::MAX_NAME {
            let head = fit_name(preferred, Security::MAX_NAME - suffix_len);
            if !head.is_empty() {
                let candidate = format!("{head}{suffix}");
                if !taken(&candidate) {
                    return candidate;
                }
            }
        }
        if !taken(&sym) {
            return sym;
        }
    }
    for n in 2..=99 {
        let suffix = format!(" ({n})");
        let head = fit_name(&base, Security::MAX_NAME - suffix.chars().count());
        let candidate = if head.is_empty() {
            format!("Holding {n}")
        } else {
            format!("{head}{suffix}")
        };
        if !taken(&candidate) {
            return candidate;
        }
    }
    base
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShareChange {
    Split,
    Consolidation,
    Bonus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Opening,
    Buy,
    Sell,
    Dividend,
    Shares {
        change: ShareChange,
        /// The owner identified this same-day manual mark as being in old
        /// units. A replacement price or a later quote uses the new units.
        prior_price: Option<i64>,
    },
}

impl From<ShareChange> for Kind {
    fn from(change: ShareChange) -> Self {
        Self::Shares {
            change,
            prior_price: None,
        }
    }
}

impl Kind {
    pub fn changes_shares(self) -> bool {
        matches!(self, Self::Shares { .. })
    }

    pub fn removes_shares(self) -> bool {
        matches!(
            self,
            Self::Shares {
                change: ShareChange::Consolidation,
                ..
            }
        )
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Buy => "buy",
            Self::Sell => "sell",
            Self::Dividend => "dividend",
            Self::Shares { change, .. } => match change {
                ShareChange::Split => "split",
                ShareChange::Consolidation => "consolidation",
                ShareChange::Bonus => "bonus",
            },
        }
    }

    /// Acquisition cost or net proceeds in native minor units, after fees.
    /// Share trades round the gross to a minor unit before applying the fee.
    pub fn settlement(
        self,
        quantity: i64,
        price: i64,
        amount: Minor,
        fee: Minor,
    ) -> Result<Minor, Error> {
        if fee < 0 {
            return Err(Error::Invalid);
        }
        if let Self::Shares { prior_price, .. } = self {
            return (quantity > 0
                && price == 0
                && amount == 0
                && fee == 0
                && prior_price.is_none_or(|p| p > 0))
            .then_some(0)
            .ok_or(Error::Invalid);
        }
        if self == Self::Dividend {
            return (quantity == 0 && price == 0 && amount > fee)
                .then(|| amount - fee)
                .ok_or(Error::Invalid);
        }
        if quantity <= 0 || price <= 0 || amount != 0 || (self == Self::Opening && fee != 0) {
            return Err(Error::Invalid);
        }
        let gross = gross(quantity, price)?;
        if self == Self::Sell {
            gross
                .checked_sub(fee)
                .filter(|v| *v >= 0)
                .ok_or(Error::Invalid)
        } else {
            gross
                .checked_add(fee)
                .filter(|v| *v > 0)
                .ok_or(Error::Overflow)
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    pub id: String,
    pub security: String,
    pub at: DateTime,
    pub kind: Kind,
    /// Millionths of a share. For a split, consolidation or bonus this is
    /// the absolute number of shares added or removed, not an acquisition.
    /// Unit prices are in millionths of the security currency.
    pub quantity: i64,
    pub price: i64,
    /// Dividend cash in native minor units (zero for other kinds).
    pub amount: Minor,
    pub fee: Minor,
    pub cash: Option<Account>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    pub security: String,
    pub day: Date,
    pub price: i64,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Book {
    pub securities: Vec<Security>,
    pub trades: Vec<Trade>,
    pub quotes: Vec<Quote>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Position {
    pub quantity: i64,
    /// Effective time of the sale that closed the current position, until the next purchase.
    pub closed_at: Option<DateTime>,
    pub cost: Minor,
    pub realized: Minor,
    pub dividends: Minor,
    pub value: Option<Minor>,
    pub quote: Option<Quote>,
    /// Equivalent shares in the last observation’s units, until a new price arrives.
    pub quote_quantity: Option<i64>,
}
impl Position {
    /// Unit readout only. Total value uses the original quotation and the
    /// equivalent quantity, without rounding the adjusted price first.
    pub fn valuation_price(&self) -> Option<i64> {
        let price = self.quote.as_ref()?.price;
        match self.quote_quantity {
            Some(n) if self.quantity > 0 => {
                rounded(i128::from(price) * i128::from(n), i128::from(self.quantity)).ok()
            }
            _ => Some(price),
        }
    }
    pub fn unrealized(&self) -> Option<Minor> {
        self.value.and_then(|v| v.checked_sub(self.cost))
    }
    pub fn average(&self) -> Option<i64> {
        if self.quantity == 0 {
            None
        } else {
            rounded(
                i128::from(self.cost) * i128::from(SCALE) * i128::from(SCALE),
                i128::from(self.quantity) * 100,
            )
            .ok()
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid security, trade, price or quantity")]
    Invalid,
    #[error("the sale exceeds the position at that time")]
    Oversell,
    #[error("cash account is required")]
    Cash,
    #[error("the security or trade no longer exists")]
    Missing,
    #[error("this security already exists")]
    Duplicate,
    #[error("the amount is outside the supported range")]
    Overflow,
    #[error(transparent)]
    Sql(#[from] navi_storage::sqlite::Error),
    #[error(transparent)]
    Ledger(#[from] crate::repository::Error),
}

/// Positive fixed-point input, up to six places. Never parse through f64.
pub fn parse_units(input: &str) -> Option<i64> {
    let text = input.trim();
    let (whole, decimal) = text.split_once('.').unwrap_or((text, ""));
    if (whole.is_empty() && decimal.is_empty())
        || decimal.len() > 6
        || !whole
            .chars()
            .chain(decimal.chars())
            .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let whole = if whole.is_empty() {
        0
    } else {
        whole.parse::<i64>().ok()?
    };
    let fraction = if decimal.is_empty() {
        0
    } else {
        decimal.parse::<i64>().ok()? * 10_i64.pow(6 - decimal.len() as u32)
    };
    whole.checked_mul(SCALE)?.checked_add(fraction)
}
pub fn format_units(value: i64) -> String {
    let fraction = format!("{:06}", value.unsigned_abs() % SCALE as u64);
    let fraction = fraction.trim_end_matches('0');
    format!(
        "{}{}{}",
        if value < 0 { "-" } else { "" },
        value.unsigned_abs() / SCALE as u64,
        if fraction.is_empty() {
            String::new()
        } else {
            format!(".{fraction}")
        }
    )
}
fn rounded(value: i128, divisor: i128) -> Result<i64, Error> {
    i64::try_from((value + divisor / 2) / divisor).map_err(|_| Error::Overflow)
}
pub fn gross(quantity: i64, price: i64) -> Result<Minor, Error> {
    if quantity < 0 || price < 0 {
        return Err(Error::Invalid);
    }
    rounded(
        i128::from(quantity) * i128::from(price),
        i128::from(SCALE) * i128::from(SCALE) / 100,
    )
}

/// Replays in civil-time/id order. Backdated edits must leave every historical
/// sale covered. Fees enter buy cost or reduce sale/dividend proceeds.
pub fn replay(
    security: &Security,
    trades: &[Trade],
    day: Date,
) -> Result<(Position, Vec<Transaction>), Error> {
    let mut ordered: Vec<_> = trades
        .iter()
        .filter(|t| t.security == security.id && t.at.date() <= day)
        .collect();
    ordered.sort_by(|a, b| replay_order(a, b));
    let mut position = Position::default();
    let mut entries = Vec::new();
    for (index, t) in ordered.into_iter().enumerate() {
        let (next, entry) = apply(security, &position, index == 0, t)?;
        position = next;
        entries.extend(entry);
    }
    Ok((position, entries))
}
fn replay_order(a: &Trade, b: &Trade) -> std::cmp::Ordering {
    a.at.cmp(&b.at).then(a.id.cmp(&b.id))
}
/// A change in the number of units does not generate a cash or income entry.
fn apply(
    security: &Security,
    position: &Position,
    first: bool,
    t: &Trade,
) -> Result<(Position, Option<Transaction>), Error> {
    let mut p = position.clone();
    if t.id.is_empty() {
        return Err(Error::Invalid);
    }
    let settlement = t.kind.settlement(t.quantity, t.price, t.amount, t.fee)?;
    let mut postings = Vec::new();
    let mut post = |a: Account, amount: i64| {
        if amount != 0 {
            postings.push(Posting { account: a, amount });
        }
    };
    match t.kind {
        Kind::Opening | Kind::Buy => {
            if t.kind == Kind::Opening && (p.quantity != 0 || !first || t.cash.is_some()) {
                return Err(Error::Invalid);
            }
            let from = if t.kind == Kind::Opening {
                defaults::opening().in_currency(security.currency())
            } else {
                cash(t, security.currency())?
            };
            post(security.account.clone(), settlement);
            post(from, -settlement);
            p.quantity = p.quantity.checked_add(t.quantity).ok_or(Error::Overflow)?;
            p.closed_at = None;
            p.cost = p.cost.checked_add(settlement).ok_or(Error::Overflow)?;
        }
        Kind::Sell => {
            if t.quantity > p.quantity {
                return Err(Error::Oversell);
            }
            let released = if t.quantity == p.quantity {
                p.cost
            } else {
                rounded(
                    i128::from(p.cost) * i128::from(t.quantity),
                    i128::from(p.quantity),
                )?
            };
            let gain = settlement.checked_sub(released).ok_or(Error::Overflow)?;
            post(cash(t, security.currency())?, settlement);
            post(security.account.clone(), -released);
            post(
                defaults::other_income().in_currency(security.currency()),
                -gain,
            );
            p.quantity -= t.quantity;
            if p.quantity == 0 {
                p.closed_at = Some(t.at);
            }
            p.cost -= released;
            p.realized = p.realized.checked_add(gain).ok_or(Error::Overflow)?;
        }
        Kind::Shares { .. } => {
            if p.quantity == 0 || t.cash.is_some() {
                return Err(Error::Invalid);
            }
            p.quantity = if t.kind.removes_shares() {
                p.quantity
                    .checked_sub(t.quantity)
                    .filter(|n| *n > 0)
                    .ok_or(Error::Invalid)?
            } else {
                p.quantity.checked_add(t.quantity).ok_or(Error::Overflow)?
            };
            return Ok((p, None));
        }
        Kind::Dividend => {
            if p.quantity == 0 {
                return Err(Error::Invalid);
            }
            post(cash(t, security.currency())?, settlement);
            post(
                defaults::other_income().in_currency(security.currency()),
                -settlement,
            );
            p.dividends = p.dividends.checked_add(settlement).ok_or(Error::Overflow)?;
        }
    }
    let entry = Transaction {
        expense_type: Default::default(),
        category_corrected: false,
        original_at: None,
        time_unknown: false,
        id: format!("trade:{}", t.id),
        at: t.at,
        payee: security.name.clone(),
        note: String::new(),
        source: Source::Investment {
            trade_id: t.id.clone(),
        },
        postings,
    };
    entry.validate().map_err(crate::repository::Error::from)?;
    Ok((p, Some(entry)))
}
/// Market value of a quantity, unknown until a held security has a price.
fn worth(quantity: i64, price: Option<i64>) -> Result<Option<Minor>, Error> {
    if quantity == 0 {
        return Ok(Some(0));
    }
    price.map(|price| gross(quantity, price)).transpose()
}

/// One security moving forward in time. Each trade and price is read once, so
/// a day costs only what changed since the previous one.
pub(crate) struct Running<'a> {
    security: &'a Security,
    trades: Vec<&'a Trade>,
    quotes: Vec<&'a Quote>,
    applied: usize,
    priced: usize,
    position: Position,
    // Shares in the old quotation's units per current units. Never rewrite
    // a manual or provider quotation to make a corporate action look like a trade.
    basis: Option<(i64, i64)>,
}
impl<'a> Running<'a> {
    fn new(security: &'a Security, mut trades: Vec<&'a Trade>, mut quotes: Vec<&'a Quote>) -> Self {
        trades.sort_by(|a, b| replay_order(a, b));
        quotes.sort_by_key(|q| q.day);
        Self {
            security,
            trades,
            quotes,
            applied: 0,
            priced: 0,
            position: Position::default(),
            basis: None,
        }
    }
    fn price_through(&mut self, day: Date) {
        while let Some(quote) = self.quotes.get(self.priced).filter(|q| q.day <= day) {
            self.position.quote = Some((*quote).clone());
            self.basis = None;
            self.priced += 1;
        }
    }
    fn equivalent(&self) -> Result<i64, Error> {
        let q = self.position.quantity;
        self.basis.map_or(Ok(q), |(old, new)| {
            rounded(i128::from(q) * i128::from(old), i128::from(new))
        })
    }
    pub(crate) fn position(&self) -> &Position {
        &self.position
    }
    /// Value and cost at the end of `day`. Days must not go backwards.
    pub(crate) fn on(&mut self, day: Date) -> Result<(Option<Minor>, Minor), Error> {
        while let Some(&t) = self.trades.get(self.applied).filter(|t| t.at.date() <= day) {
            // Exchange closes are in post-action units. A same-day manual
            // observation can predate the adjustment; match its exact value.
            self.price_through(t.at.date());
            let next = apply(self.security, &self.position, self.applied == 0, t)?.0;
            if let Kind::Shares { prior_price, .. } = t.kind
                && let Some(q) = &self.position.quote
                && (q.day < t.at.date() || prior_price == Some(q.price))
            {
                self.basis = Some((self.equivalent()?, next.quantity));
            }
            self.position = next;
            self.applied += 1;
        }
        self.price_through(day);
        let quantity = self.equivalent()?;
        let p = &mut self.position;
        p.quote_quantity = (self.basis.is_some() && p.quantity > 0).then_some(quantity);
        p.value = worth(quantity, p.quote.as_ref().map(|q| q.price))?;
        Ok((p.value, p.cost))
    }
}

fn cash(t: &Trade, currency: Currency) -> Result<Account, Error> {
    t.cash
        .as_ref()
        .filter(|a| a.is_settlement_cash(currency))
        .cloned()
        .ok_or(Error::Cash)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValuedOverview {
    pub snapshot: assets::Snapshot,
    pub missing: Vec<Currency>,
}

impl Book {
    /// Looks up a security by case-insensitive trimmed display name.
    pub fn find_by_name(&self, name: &str) -> Option<&Security> {
        let key = Security::name_key(name);
        if key.is_empty() {
            return None;
        }
        self.securities
            .iter()
            .find(|s| Security::name_key(&s.name) == key)
    }

    pub fn validate_values(&self) -> Result<(), Error> {
        for mut holding in self.running() {
            let days: BTreeSet<_> = holding
                .trades
                .iter()
                .map(|t| t.at.date())
                .chain(holding.quotes.iter().map(|q| q.day))
                .collect();
            for day in days {
                holding.on(day)?;
            }
        }
        Ok(())
    }
    /// Every security before its first trade, in the book's order.
    fn running(&self) -> Vec<Running<'_>> {
        let mut trades = HashMap::<&str, Vec<&Trade>>::new();
        for trade in &self.trades {
            trades.entry(&trade.security).or_default().push(trade);
        }
        let mut quotes = HashMap::<&str, Vec<&Quote>>::new();
        for quote in &self.quotes {
            quotes.entry(&quote.security).or_default().push(quote);
        }
        self.securities
            .iter()
            .map(|security| {
                Running::new(
                    security,
                    trades.remove(security.id.as_str()).unwrap_or_default(),
                    quotes.remove(security.id.as_str()).unwrap_or_default(),
                )
            })
            .collect()
    }
    /// One observed price per date, with the same date-tie precedence as `position`.
    pub fn dated_prices(&self, security: &Security, through: Date) -> BTreeMap<Date, i64> {
        let mut prices = BTreeMap::new();
        for quote in self
            .quotes
            .iter()
            .filter(|q| q.security == security.id && q.day <= through)
        {
            prices.insert(quote.day, quote.price);
        }
        prices
    }

    pub(crate) fn series<'a>(&'a self, security: &'a Security) -> Running<'a> {
        Running::new(
            security,
            self.trades
                .iter()
                .filter(|t| t.security == security.id)
                .collect(),
            self.quotes
                .iter()
                .filter(|q| q.security == security.id)
                .collect(),
        )
    }
    pub fn position(&self, security: &Security, day: Date) -> Result<Position, Error> {
        let mut running = self.series(security);
        running.on(day)?;
        Ok(running.position)
    }
    /// Daily valuations start at the first journal entry, using only information
    /// available on each day. A failure on one day preserves the other dates.
    pub fn valuation_range(
        &self,
        entries: &[Transaction],
        rates: &[crate::currency::FxRate],
        first: Date,
        last: Date,
    ) -> Vec<(Date, Result<ValuedOverview, Error>)> {
        self.valuation_range_until(entries, Reporting::cny(rates), first, last, || false)
            .expect("uninterrupted valuation")
    }

    /// An abandoned historical projection yields no partial series. The caller
    /// supplies cancellation independently of any UI or async runtime.
    pub fn valuation_range_until(
        &self,
        entries: &[Transaction],
        report: Reporting<'_>,
        first: Date,
        last: Date,
        cancelled: impl Fn() -> bool,
    ) -> Option<Vec<(Date, Result<ValuedOverview, Error>)>> {
        if cancelled() {
            return None;
        }
        let Some(start) = entries
            .iter()
            .map(|entry| entry.at.date())
            .min()
            .map(|day| day.max(first))
            .filter(|day| *day <= last)
        else {
            return Some(vec![]);
        };
        let mut balances = crate::journal::BalanceTotals::default();
        #[derive(Default)]
        struct Changes<'a> {
            entries: Vec<&'a Transaction>,
            rates: Vec<&'a FxRate>,
        }
        let mut changes = BTreeMap::<Date, Changes>::new();
        for entry in entries {
            if cancelled() {
                return None;
            }
            let day = entry.at.date();
            if day < start {
                balances.add(entry);
            } else if day <= last {
                changes.entry(day).or_default().entries.push(entry);
            }
        }
        for trade in &self.trades {
            if cancelled() {
                return None;
            }
            let day = trade.at.date();
            if (start..=last).contains(&day) {
                changes.entry(day).or_default();
            }
        }
        for quote in self.quotes.iter().filter(|q| q.day <= last) {
            if cancelled() {
                return None;
            }
            changes.entry(quote.day.max(start)).or_default();
        }
        for rate in report.rates.iter().filter(|r| r.day <= last && r.rate > 0) {
            if cancelled() {
                return None;
            }
            changes
                .entry(rate.day.max(start))
                .or_default()
                .rates
                .push(rate);
        }
        // Only the opening bucket spans multiple dates. A stable sort keeps the
        // input's last rate on same-day ties, as in rate_in().
        if let Some(opening) = changes.get_mut(&start) {
            opening.rates.sort_by_key(|r| r.day);
        }
        let mut holdings = self.running();
        let mut fx: Vec<FxRate> = vec![];
        let mut previous: Option<ValuedOverview> = None;
        std::iter::successors(Some(start), |day| day.tomorrow().ok())
            .take_while(|day| *day <= last)
            .map(|day| {
                if cancelled() {
                    return None;
                }
                if let Some(changes) = changes.remove(&day) {
                    for entry in changes.entries {
                        balances.add(entry);
                    }
                    for rate in changes.rates {
                        fx.retain(|old| old.currency != rate.currency);
                        fx.push(rate.clone());
                    }
                    previous = None;
                }
                let value = match &previous {
                    Some(value) => Ok(value.clone()),
                    None => holdings
                        .iter_mut()
                        .map(|holding| Ok((holding.security, holding.on(day)?)))
                        .collect::<Result<Vec<_>, _>>()
                        .and_then(|marks| {
                            native_totals(balances.balances(), marks)?.convert(
                                day,
                                Reporting {
                                    unit: report.unit,
                                    rates: &fx,
                                },
                            )
                        })
                        .inspect(|value| previous = Some(value.clone())),
                };
                Some((day, value))
            })
            .collect()
    }

    /// Convert native account balances and security marks using only rates known
    /// by the valuation day. Missing rates exclude that currency explicitly.
    pub fn overview_with_rates(
        &self,
        entries: &[Transaction],
        day: Date,
        rates: &[crate::currency::FxRate],
    ) -> Result<ValuedOverview, Error> {
        self.overview_in(entries, day, Reporting::cny(rates))
    }

    pub fn overview_in(
        &self,
        entries: &[Transaction],
        day: Date,
        report: Reporting<'_>,
    ) -> Result<ValuedOverview, Error> {
        let balances = crate::journal::balances(entries.iter().filter(|t| t.at.date() <= day));
        let marks = self
            .securities
            .iter()
            .map(|security| {
                let p = self.position(security, day)?;
                Ok((security, (p.value, p.cost)))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        native_totals(balances, marks)?.convert(day, report)
    }
}

pub(crate) struct NativeTotals(BTreeMap<Currency, (i128, i128)>);

pub(crate) fn native_totals(
    mut balances: BTreeMap<Account, Minor>,
    marks: Vec<(&Security, (Option<Minor>, Minor))>,
) -> Result<NativeTotals, Error> {
    for (security, (value, cost)) in marks {
        if let Some(value) = value {
            let balance = balances.entry(security.account.clone()).or_default();
            *balance = balance
                .checked_add(value.checked_sub(cost).ok_or(Error::Overflow)?)
                .ok_or(Error::Overflow)?;
        }
    }
    let mut totals = BTreeMap::<Currency, (i128, i128)>::new();
    for (account, value) in balances {
        let total = totals.entry(account.currency()).or_default();
        match account.kind() {
            AccountKind::Assets => total.0 += i128::from(value),
            AccountKind::Liabilities => total.1 -= i128::from(value),
            _ => {}
        }
    }
    totals.retain(|_, amounts| *amounts != (0, 0));
    Ok(NativeTotals(totals))
}

impl NativeTotals {
    pub(crate) fn uses(&self, currency: Currency) -> bool {
        self.0.contains_key(&currency)
    }

    pub(crate) fn convert(
        &self,
        day: Date,
        report: Reporting<'_>,
    ) -> Result<ValuedOverview, Error> {
        let (mut assets, mut debt) = (0_i128, 0_i128);
        let mut missing = Vec::new();
        for (&currency, &(a, d)) in &self.0 {
            let rate = match report.rate(currency, day) {
                Ok(rate) => rate,
                Err(code) => {
                    if !missing.contains(&code) {
                        missing.push(code);
                    }
                    continue;
                }
            };
            let convert = |v| {
                rate.convert(i64::try_from(v).map_err(|_| Error::Overflow)?)
                    .map_err(|_| Error::Overflow)
            };
            assets += i128::from(convert(a)?);
            debt += i128::from(convert(d)?);
        }
        Ok(ValuedOverview {
            snapshot: assets::Snapshot {
                assets: i64::try_from(assets).map_err(|_| Error::Overflow)?,
                debt: i64::try_from(debt).map_err(|_| Error::Overflow)?,
                net: i64::try_from(assets - debt).map_err(|_| Error::Overflow)?,
            },
            missing,
        })
    }
}
