//! Native portfolio query projection. Headline and historical values use the
//! same domain valuation as Assets; pagination affects only the displayed rows.
use std::{collections::BTreeMap, sync::Arc};

use crate::{
    extension_host::queries::query_runtime::Cancellation,
    features::finance::{
        catalog, ledger as finance, market,
        market::{PriceSource, PriceSources, QuoteRefresh},
        portfolio::{
            allocation::{
                Allocation, AllocationItem, AllocationSlice, AssetIdentity, SliceKey, TypeBucket,
            },
            current, holding,
            window::Window,
        },
    },
    infrastructure::clock,
};
use jiff::civil::Date;
use navi_extensions::{
    HoldingBinding, MAX_PORTFOLIO_WATCHLIST, Page, PageRequest, PortfolioAccount,
    PortfolioAllocationMember, PortfolioAllocationResult, PortfolioAllocationSlice,
    PortfolioAllocationSummary, PortfolioClose, PortfolioComparison, PortfolioDimension,
    PortfolioGain, PortfolioHistoryPoint, PortfolioHistoryResult, PortfolioHolding,
    PortfolioQuoteRefresh, PortfolioResult, PortfolioSubtotal,
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    assets,
    currency::{self, Currency, FxRate},
    holdings::{Book, Position, Security},
    journal::{self, Transaction},
    repository::BalanceCheck,
};
use nsh_core::prelude::network;

/// The current foreground request state is useful even when no new price
/// arrived. Offline readers keep their saved values without a retry prompt.
pub(in crate::extension_host) fn quote_refresh() -> PortfolioQuoteRefresh {
    if !network().online() {
        return PortfolioQuoteRefresh::Idle;
    }
    match market::quote_refresh() {
        QuoteRefresh::Idle | QuoteRefresh::Ready => PortfolioQuoteRefresh::Idle,
        QuoteRefresh::Loading => PortfolioQuoteRefresh::Loading,
        QuoteRefresh::Failed => PortfolioQuoteRefresh::Failed,
    }
}

pub(super) fn count(length: usize) -> Result<u32, String> {
    u32::try_from(length).map_err(|_| "portfolio row count is too large".to_owned())
}

/// Echo the exact requested page, including empty pages beyond the end.
pub(super) fn page<T, U>(
    request: &PageRequest,
    rows: Vec<T>,
    project: impl FnMut(T) -> U,
) -> Result<Page<U>, String> {
    request.check()?;
    let total = count(rows.len())?;
    let items = rows
        .into_iter()
        .skip(request.offset as usize)
        .take(usize::from(request.limit))
        .map(project)
        .collect();
    Ok(Page {
        offset: request.offset,
        limit: request.limit,
        total,
        items,
    })
}

pub(super) fn account_available(account: &Account) -> bool {
    let entries = finance::transactions_snapshot();
    let today = clock::today().0;
    let Ok(balances) =
        journal::own_balances_checked(entries.iter().filter(|entry| entry.at.date() <= today))
    else {
        return false;
    };
    finance::accounts_snapshot().contains(account)
        && current::displayed_account(account, &finance::archived_accounts(), &balances)
}

fn fx(rates: &[FxRate], currency: Currency, day: Date) -> (Option<String>, Option<String>) {
    match currency::rate_in(rates, currency, day) {
        Some(rate) => (Some(rate.day.to_string()), Some(rate.source)),
        None => (None, None),
    }
}

pub(super) fn account_row(
    account: &Account,
    archived: bool,
    purpose: Option<AccountPurpose>,
    balance: Option<i64>,
    checked_day: Option<Date>,
    rates: &[FxRate],
    day: Date,
) -> PortfolioAccount {
    let (fx_day, fx_source) = fx(rates, account.currency(), day);
    PortfolioAccount {
        id: account.as_str().to_owned(),
        name: account.name().to_owned(),
        currency: account.currency().to_string(),
        balance_minor: balance.map(|balance| balance.to_string()),
        kind: if account.kind() == AccountKind::Liabilities {
            "liability"
        } else {
            "asset"
        }
        .into(),
        purpose: purpose.map(|purpose| {
            match purpose {
                AccountPurpose::Cash => "cash",
                AccountPurpose::Bank => "bank",
                AccountPurpose::Wallet => "wallet",
                AccountPurpose::Brokerage => "brokerage",
                AccountPurpose::Credit => "credit",
                AccountPurpose::Loan => "loan",
            }
            .into()
        }),
        archived,
        checked_day: checked_day.map(|day| day.to_string()),
        fx_day,
        fx_source,
    }
}

pub(super) fn quote_source(source: &PriceSource) -> String {
    match source {
        PriceSource::Manual => "manual".into(),
        PriceSource::Close(provider) => provider.clone(),
        PriceSource::Sampled { .. } => "tencent".into(),
    }
}

pub(super) fn holding_row(
    security: &Security,
    position: &Position,
    sources: &PriceSources,
    rates: &[FxRate],
    day: Date,
) -> PortfolioHolding {
    let quote = position.quote.as_ref();
    let source = quote.and_then(|quote| sources.source(quote));
    let quoted = position.quantity > 0 && position.value.is_some() && quote.is_some();
    let (fx_day, fx_source) = fx(rates, security.currency(), day);
    PortfolioHolding {
        id: security.id.clone(),
        name: security.name.clone(),
        currency: security.currency().to_string(),
        quantity_scaled: position.quantity.to_string(),
        cost_minor: position.cost.to_string(),
        value_minor: position.value.unwrap_or(position.cost).to_string(),
        unrealized_minor: if quoted {
            position.unrealized().map(|value| value.to_string())
        } else {
            None
        },
        unrealized_tenths: holding::unrealized_tenths(position).map(|value| value.to_string()),
        binding: sources.binding(&security.id).map(|binding| HoldingBinding {
            market: binding.market.clone(),
            symbol: binding.symbol.clone(),
            currency: binding.currency.clone(),
        }),
        quote_day: quote.map(|q| q.day.to_string()),
        price_scaled: quote.map(|q| q.price.to_string()),
        previous_close: quote
            .and_then(|quote| sources.previous_close(quote, source.as_ref()))
            .map(|(day, price)| PortfolioClose {
                day: day.to_string(),
                price_scaled: price.to_string(),
            }),
        quote_source: source.as_ref().map(quote_source),
        basis: if quoted { "quote" } else { "cost" }.into(),
        fx_day,
        fx_source,
        recent: vec![],
    }
}

/// The last 30 days of saved prices, ending at the latest one.
fn recent_prices(book: &Book, security: &Security, today: Date) -> Vec<PortfolioClose> {
    let prices = book.dated_prices(security, today);
    let Some((&last, _)) = prices.last_key_value() else {
        return vec![];
    };
    prices
        .range(Window::Month.start(last, last)..)
        .map(|(day, price)| PortfolioClose {
            day: day.to_string(),
            price_scaled: price.to_string(),
        })
        .collect()
}

pub(super) fn period_window(period: navi_extensions::HoldingPeriod) -> Window {
    match period {
        navi_extensions::HoldingPeriod::Week => Window::Week,
        navi_extensions::HoldingPeriod::Month => Window::Month,
        navi_extensions::HoldingPeriod::Quarter => Window::Quarter,
        navi_extensions::HoldingPeriod::YearToDate => Window::YearToDate,
        navi_extensions::HoldingPeriod::Year => Window::Year,
        navi_extensions::HoldingPeriod::All => Window::All,
    }
}

/// Deterministic uniform sampling over observation indices, retaining the
/// first and last actual observations. A sparse range stays sparse.
pub(super) fn sample_indices(length: usize) -> Vec<usize> {
    if length <= 90 {
        (0..length).collect()
    } else {
        (0..90)
            .map(|index| ((index as u128 * (length - 1) as u128) / 89) as usize)
            .collect()
    }
}

fn subtotal(group: &current::GroupSubtotal) -> PortfolioSubtotal {
    PortfolioSubtotal {
        minor: group.has_included.then(|| group.cny_total.to_string()),
        missing_currencies: group
            .excluded_currencies
            .iter()
            .map(ToString::to_string)
            .collect(),
    }
}

/// Aggregate only actual quote-backed gains with known valuation FX. Convert
/// the complete native-currency subtotal once, using the same money arithmetic
/// as the native valuation and reporting unavailable holdings independently.
fn gain(
    positions: &[(Security, Position)],
    rates: &[FxRate],
    day: Date,
) -> Result<PortfolioGain, String> {
    let mut by_currency = BTreeMap::<Currency, i128>::new();
    let mut unavailable = 0;
    for (security, position) in positions {
        let currency = security.currency();
        if let Some(value) = position
            .unrealized()
            .filter(|_| currency::rate_in(rates, currency, day).is_some())
        {
            *by_currency.entry(currency).or_default() += i128::from(value);
        } else {
            unavailable += 1;
        }
    }
    let mut total = 0_i128;
    for (currency, minor) in &by_currency {
        let rate = currency::rate_in(rates, *currency, day).ok_or("missing gain FX")?;
        let minor =
            i64::try_from(*minor).map_err(|_| "portfolio gain exceeds native money range")?;
        total += i128::from(
            currency::convert_to_cny(minor, rate.rate).map_err(|error| error.to_string())?,
        );
    }
    let total = i64::try_from(total).map_err(|_| "portfolio gain exceeds native money range")?;
    Ok(PortfolioGain {
        minor: (!by_currency.is_empty()).then(|| total.to_string()),
        unavailable_count: count(unavailable)?,
    })
}

/// Preserve the exact endpoints chosen by the overview: never substitute
/// a partial FX total or invent a balance before the first complete day.
fn comparison(
    entries: &[Transaction],
    book: &Book,
    rates: &[FxRate],
    day: Date,
) -> Option<PortfolioComparison> {
    let from = day.checked_sub(jiff::Span::new().days(30)).ok()?;
    let points = book.valuation_range(entries, rates, from, day);
    let complete = |value: &Result<navi_finance::holdings::ValuedOverview, _>| {
        value
            .as_ref()
            .ok()
            .filter(|value| value.missing.is_empty())
            .map(|value| value.snapshot.net)
    };
    let (last, last_value) = points.last()?;
    let end = complete(last_value)?;
    let (first, start) = points
        .iter()
        .find_map(|(date, value)| complete(value).map(|value| (*date, value)))?;
    let change = end.checked_sub(start)?;
    if first == *last || (first != from && change == 0) {
        return None;
    }
    Some(PortfolioComparison {
        from: first.to_string(),
        to: last.to_string(),
        start_minor: start.to_string(),
        end_minor: end.to_string(),
        change_minor: change.to_string(),
    })
}

pub(super) fn comparison_days() -> Option<(navi_health::meal::Day, navi_health::meal::Day)> {
    let value = comparison(
        &finance::transactions_snapshot(),
        &finance::holdings_snapshot(),
        &finance::rates_snapshot(),
        clock::today().0,
    )?;
    Some((value.from.parse().ok()?, value.to.parse().ok()?))
}

pub(super) fn missing_rate(currency: Currency) -> bool {
    finance::holdings_snapshot()
        .overview_with_rates(
            &finance::transactions_snapshot(),
            clock::today().0,
            &finance::rates_snapshot(),
        )
        .is_ok_and(|value| value.missing.contains(&currency))
}

#[derive(Clone)]
struct CurrentInputs {
    day: Date,
    entries: Arc<Vec<Transaction>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
    checks: Arc<Vec<BalanceCheck>>,
    accounts: Arc<Vec<Account>>,
    archived: Arc<Vec<Account>>,
    purposes: Arc<BTreeMap<Account, AccountPurpose>>,
}

impl PartialEq for CurrentInputs {
    fn eq(&self, other: &Self) -> bool {
        self.day == other.day
            && Arc::ptr_eq(&self.entries, &other.entries)
            && Arc::ptr_eq(&self.book, &other.book)
            && Arc::ptr_eq(&self.rates, &other.rates)
            && Arc::ptr_eq(&self.checks, &other.checks)
            && Arc::ptr_eq(&self.accounts, &other.accounts)
            && Arc::ptr_eq(&self.archived, &other.archived)
            && Arc::ptr_eq(&self.purposes, &other.purposes)
    }
}

type CurrentCache = crate::extension_host::queries::query_runtime::DerivedCache<
    CurrentInputs,
    (current::Overview, Option<PortfolioComparison>),
>;

impl CurrentInputs {
    fn capture() -> Self {
        Self {
            day: clock::today().0,
            entries: finance::transactions_snapshot(),
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
            checks: finance::checks_snapshot(),
            accounts: finance::accounts_snapshot(),
            archived: finance::archived_accounts(),
            purposes: finance::purposes_snapshot(),
        }
    }
}

fn prepare_current(
    entries: &[Transaction],
    book: &Book,
    rates: &[FxRate],
    checks: &[BalanceCheck],
    day: Date,
) -> Result<(current::Overview, Option<PortfolioComparison>), String> {
    let overview = current::compute(entries, book, rates, checks, day)?;
    let comparison = overview
        .has_values
        .then(|| comparison(entries, book, rates, day))
        .flatten();
    Ok((overview, comparison))
}

#[cfg(test)]
pub(in crate::extension_host) fn current(
    accounts_request: &PageRequest,
    holdings_request: &PageRequest,
    debts_request: &PageRequest,
) -> Result<PortfolioResult, String> {
    let data = CurrentInputs::capture();
    let (overview, comparison) = prepare_current(
        &data.entries,
        &data.book,
        &data.rates,
        &data.checks,
        data.day,
    )?;
    project_current(
        &data,
        &overview,
        comparison,
        accounts_request,
        holdings_request,
        debts_request,
    )
}

/// Native pages request one immutable valuation; the complete account and
/// holdings calculations run off the UI thread. The final small page still
/// resolves current price provenance via the native SQLite owner.
pub(super) async fn native_current(
    accounts_request: &PageRequest,
    holdings_request: &PageRequest,
    debts_request: &PageRequest,
) -> Result<PortfolioResult, String> {
    let data = CurrentInputs::capture();
    let worker_data = data.clone();
    let cache = nsh_core::prelude::global::<CurrentCache>().get_untracked();
    let prepared = nsh_core::prelude::blocking(move || {
        cache.resolve(worker_data.clone(), || {
            prepare_current(
                &worker_data.entries,
                &worker_data.book,
                &worker_data.rates,
                &worker_data.checks,
                worker_data.day,
            )
        })
    })
    .await
    .map_err(|error| error.to_string())??;
    project_current(
        &data,
        &prepared.0,
        prepared.1.clone(),
        accounts_request,
        holdings_request,
        debts_request,
    )
}

fn project_current(
    data: &CurrentInputs,
    overview: &current::Overview,
    comparison: Option<PortfolioComparison>,
    accounts_request: &PageRequest,
    holdings_request: &PageRequest,
    debts_request: &PageRequest,
) -> Result<PortfolioResult, String> {
    let day = data.day;
    let rates = &data.rates;
    let accounts = &data.accounts;
    let archived = &data.archived;
    let checks = &data.checks;
    let allocation = project_allocation(&Allocation::from_values(
        &overview.balances,
        &overview.positions.open,
        rates,
        &data.purposes,
        day,
    )?)?;
    let checked_days = current::balance_dates(&data.entries, checks, day);
    let account_row = |account: &Account| {
        let checked_day = checked_days.get(account).copied();
        let balance = overview
            .balances
            .get(account)
            .copied()
            .or_else(|| checked_day.map(|_| 0))
            .map(|balance| assets::displayed(account, balance));
        account_row(
            account,
            archived.contains(account),
            data.purposes.get(account).copied(),
            balance,
            checked_day,
            rates,
            day,
        )
    };
    let ranked =
        |kind| current::ranked_accounts(kind, accounts, archived, &overview.balances, rates, day);
    let account_page = page(accounts_request, ranked(AccountKind::Assets), &account_row)?;
    let debts = page(debts_request, ranked(AccountKind::Liabilities), account_row)?;
    // Resolve real mark provenance only for the requested rows.
    let sources = PriceSources::current();
    let holdings = page(
        holdings_request,
        overview.positions.open.iter().collect(),
        |(security, position)| holding_row(security, position, &sources, rates, day),
    )?;
    let watchlist = catalog::watched()
        .iter()
        .filter_map(|id| data.book.securities.iter().find(|s| s.id == *id))
        .filter_map(|security| Some((security, data.book.position(security, day).ok()?)))
        .filter(|(_, position)| position.quantity == 0)
        .take(MAX_PORTFOLIO_WATCHLIST)
        .map(|(security, position)| PortfolioHolding {
            recent: recent_prices(&data.book, security, day),
            ..holding_row(security, &position, &sources, rates, day)
        })
        .collect();
    Ok(PortfolioResult {
        day: day.to_string(),
        currency: "CNY".into(),
        net_minor: overview.net.net.to_string(),
        assets_minor: overview.net.assets.to_string(),
        debt_minor: overview.net.debt.to_string(),
        missing_currencies: overview.excluded.keys().map(ToString::to_string).collect(),
        accounts: account_page,
        debts,
        holdings,
        watchlist,
        cash_subtotal: subtotal(&overview.cash_subtotal),
        holdings_subtotal: subtotal(&overview.holdings_subtotal),
        debt_subtotal: subtotal(&overview.debt_subtotal),
        has_values: overview.has_values,
        allocation,
        unrealized: gain(&overview.positions.open, rates, day)?,
        archived_account_count: count(
            archived
                .iter()
                .filter(|account| {
                    !current::displayed_account(account, archived, &overview.balances)
                })
                .count(),
        )?,
        closed_holding_count: count(overview.positions.closed_count)?,
        quote_refresh: quote_refresh(),
        comparison,
    })
}

fn slice_key(key: SliceKey) -> &'static str {
    match key {
        SliceKey::Type(TypeBucket::Holdings) => "holdings",
        SliceKey::Type(TypeBucket::Bank) => "bank",
        SliceKey::Type(TypeBucket::Wallet) => "wallet",
        SliceKey::Type(TypeBucket::Cash) => "cash",
        SliceKey::Type(TypeBucket::Brokerage) => "brokerage",
        SliceKey::Type(TypeBucket::UnclassifiedCash) => "unclassified-cash",
        SliceKey::Currency(currency) => currency.code(),
    }
}

fn project_slices(slices: &[AllocationSlice]) -> Result<Vec<PortfolioAllocationSlice>, String> {
    slices
        .iter()
        .map(|slice| {
            Ok(PortfolioAllocationSlice {
                key: slice_key(slice.key).into(),
                minor: slice.cny_amount.to_string(),
                share_tenths: slice.share_tenths,
                member_count: count(slice.items.len())?,
            })
        })
        .collect()
}

fn project_allocation(allocation: &Allocation) -> Result<PortfolioAllocationSummary, String> {
    Ok(PortfolioAllocationSummary {
        total_minor: allocation.total_cny.to_string(),
        debt_minor: allocation.debt_cny.to_string(),
        excluded_currencies: allocation
            .excluded_currencies
            .iter()
            .map(ToString::to_string)
            .collect(),
        negative_asset_accounts: count(allocation.negative_asset_accounts)?,
        negative_balances: allocation
            .negative_balances
            .iter()
            .map(|(currency, amount)| (currency.code().into(), amount.to_string()))
            .collect(),
        by_type: project_slices(&allocation.by_type)?,
        by_currency: project_slices(&allocation.by_currency)?,
    })
}

fn project_member(item: &AllocationItem) -> Result<PortfolioAllocationMember, String> {
    let (id, kind, name) = match &item.identity {
        AssetIdentity::Account(account) => (account.as_str(), "account", account.name().to_owned()),
        AssetIdentity::Holding(id) => (id.as_str(), "holding", item.label.clone()),
    };
    Ok(PortfolioAllocationMember {
        id: id.to_owned(),
        kind: kind.into(),
        name,
        currency: item.currency.to_string(),
        native_minor: item.native_amount.to_string(),
        cny_minor: item.cny_amount.to_string(),
        at_cost: item.at_cost,
    })
}

#[cfg(test)]
pub(super) fn allocation(
    dimension: PortfolioDimension,
    key: Option<&str>,
    request: &PageRequest,
) -> Result<PortfolioAllocationResult, String> {
    let day = clock::today().0;
    let allocation = Allocation::compute()?;
    project_allocation_page(day, allocation, dimension, key, request)
}

pub(super) async fn native_allocation(
    dimension: PortfolioDimension,
    key: Option<&str>,
    request: &PageRequest,
) -> Result<PortfolioAllocationResult, String> {
    let data = CurrentInputs::capture();
    let key = key.map(str::to_owned);
    let request = *request;
    nsh_core::prelude::blocking(move || {
        let balances = journal::own_balances_checked(
            data.entries
                .iter()
                .filter(|entry| entry.at.date() <= data.day),
        )
        .map_err(|_| "allocation account balance exceeds native money range")?;
        let positions = current::ranked_holdings(&data.book, &data.rates, data.day)?;
        let allocation = Allocation::from_values(
            &balances,
            &positions.open,
            &data.rates,
            &data.purposes,
            data.day,
        )?;
        project_allocation_page(data.day, allocation, dimension, key.as_deref(), &request)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn project_allocation_page(
    day: Date,
    allocation: Allocation,
    dimension: PortfolioDimension,
    key: Option<&str>,
    request: &PageRequest,
) -> Result<PortfolioAllocationResult, String> {
    let members = if let Some(key) = key {
        let slices = match dimension {
            PortfolioDimension::Type => &allocation.by_type,
            PortfolioDimension::Currency => &allocation.by_currency,
        };
        let rows = slices
            .iter()
            .find(|slice| slice_key(slice.key) == key)
            .map(|slice| slice.items.iter().collect())
            .unwrap_or_default();
        let page = page(request, rows, project_member)?;
        Some(Page {
            offset: page.offset,
            limit: page.limit,
            total: page.total,
            items: page.items.into_iter().collect::<Result<Vec<_>, _>>()?,
        })
    } else {
        None
    };
    Ok(PortfolioAllocationResult {
        day: day.to_string(),
        allocation: project_allocation(&allocation)?,
        dimension,
        key: key.map(str::to_owned),
        members,
    })
}

#[cfg(test)]
pub(in crate::extension_host) fn history(
    from: &str,
    to: &str,
) -> Result<PortfolioHistoryResult, String> {
    let first = from
        .parse::<Date>()
        .map_err(|_| "invalid portfolio history start")?;
    let last = to
        .parse::<Date>()
        .map_err(|_| "invalid portfolio history end")?;
    estimated_history(
        &finance::holdings_snapshot(),
        &finance::transactions_snapshot(),
        &finance::rates_snapshot(),
        first,
        last,
        &Cancellation::default(),
    )
}

/// Native TSX can keep the current chart mounted while a newly selected
/// date window is valued on the runtime's blocking worker.
pub(super) async fn native_history(
    from: &str,
    to: &str,
    cancellation: Cancellation,
) -> Result<PortfolioHistoryResult, String> {
    let first = from
        .parse::<Date>()
        .map_err(|_| "invalid portfolio history start")?;
    let last = to
        .parse::<Date>()
        .map_err(|_| "invalid portfolio history end")?;
    let book = finance::holdings_snapshot();
    let entries = finance::transactions_snapshot();
    let rates = finance::rates_snapshot();
    nsh_core::prelude::blocking(move || {
        estimated_history(&book, &entries, &rates, first, last, &cancellation)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Domain history starts at the first journal entry. Fill preceding dates
/// with gaps to echo the complete requested window; never value missing FX
/// using a partial sum or turn unavailable history into a fabricated zero.
fn estimated_history(
    book: &Book,
    entries: &[Transaction],
    rates: &[FxRate],
    from: Date,
    to: Date,
    cancellation: &Cancellation,
) -> Result<PortfolioHistoryResult, String> {
    let mut values = book
        .valuation_range_until(entries, rates, from, to, || cancellation.is_cancelled())
        .ok_or("query cancelled")?
        .into_iter()
        .peekable();
    let points = std::iter::successors(Some(from), |day| day.tomorrow().ok())
        .take_while(|day| *day <= to)
        .map(|day| {
            let valuation = values
                .next_if(|(value_day, _)| *value_day == day)
                .map(|(_, value)| value);
            let (net_minor, missing_currencies, status) = match valuation {
                Some(Ok(value)) if value.missing.is_empty() => {
                    (Some(value.snapshot.net.to_string()), Vec::new(), "complete")
                }
                Some(Ok(value)) => (
                    None,
                    value.missing.iter().map(ToString::to_string).collect(),
                    "missing-fx",
                ),
                _ => (None, Vec::new(), "unavailable"),
            };
            PortfolioHistoryPoint {
                day: day.to_string(),
                net_minor,
                missing_currencies,
                status: status.into(),
            }
        })
        .collect();
    cancellation.check()?;
    Ok(PortfolioHistoryResult {
        from: from.to_string(),
        to: to.to_string(),
        currency: "CNY".into(),
        basis: "estimated".into(),
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_finance::{
        holdings::{self, Kind, Quote, Security, Trade},
        journal::{Entry, Source},
        repository::BalanceCheck,
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    fn opening(account: &Account, day: Date, id: &str, balance: i64) -> Transaction {
        journal::opening(
            Entry {
                id: id.into(),
                at: day.at(9, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: Source::Manual,
            },
            account,
            balance,
        )
        .unwrap()
    }

    #[component]
    fn PortfolioProbe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        finance::load().unwrap();
        let today = clock::today().0;
        let yesterday = today.yesterday().unwrap();
        let cash = Account::parse("资产:Cash for positions").unwrap();
        let unused = Account::parse("资产:Unused").unwrap();
        let checked = Account::parse("资产:Checked zero").unwrap();
        let archived_debt = Account::parse("负债:Archived debt").unwrap();
        let archived_empty = Account::parse("资产:Archived empty").unwrap();
        let usd = Account::parse("资产/USD:Missing rate").unwrap();
        let hkd = Account::parse("资产/HKD:Known rate").unwrap();
        for account in [
            &cash,
            &unused,
            &checked,
            &archived_debt,
            &archived_empty,
            &usd,
            &hkd,
        ] {
            finance::create_account(account.clone()).unwrap();
        }
        for (account, id, balance) in [
            (&cash, "cash-open", 12345),
            (&archived_debt, "debt-open", -5000),
            (&usd, "usd-open", 1000),
            (&hkd, "hkd-open", 2000),
        ] {
            finance::save(opening(account, yesterday, id, balance)).unwrap();
        }
        finance::confirm_opening(BalanceCheck {
            id: "checked-zero".into(),
            account: checked.clone(),
            day: yesterday,
            actual: 0,
            checked_at: today.at(12, 0, 0, 0),
        })
        .unwrap();
        finance::set_account_archived(&archived_debt, true).unwrap();
        finance::set_account_archived(&archived_empty, true).unwrap();
        finance::store_rates(&[FxRate {
            currency: Currency::HKD,
            day: yesterday,
            rate: 800_000,
            source: "manual".into(),
        }])
        .unwrap();
        crate::features::finance::market::reload_prices().unwrap();

        let cost = Security::new("a-cost", "At cost").unwrap();
        let closed = Security::new("b-closed", "Closed").unwrap();
        let quoted = Security::new("z-quoted", "Quoted").unwrap();
        let trade = |security: &Security, id: &str, kind, price, cash| Trade {
            id: id.into(),
            security: security.id.clone(),
            at: today.at(10, 0, 0, 0),
            kind,
            quantity: 10 * holdings::SCALE,
            price: price * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash,
        };
        for security in [&cost, &closed, &quoted] {
            finance::add_trade(
                Some(security),
                &trade(
                    security,
                    &format!("{}-open", security.id),
                    Kind::Opening,
                    2,
                    None,
                ),
            )
            .unwrap();
        }
        let mut sale = trade(&closed, "closed-sale", Kind::Sell, 3, Some(cash.clone()));
        sale.at = today.at(11, 0, 0, 0);
        finance::add_trade(None, &sale).unwrap();
        finance::set_quote(&Quote {
            security: quoted.id.clone(),
            day: today,
            price: 4 * holdings::SCALE,
        })
        .unwrap();

        let request = PageRequest {
            offset: 0,
            limit: 16,
        };
        let all = current(&request, &request, &request).unwrap();
        all.check(&today.to_string()).unwrap();
        assert_eq!(all.quote_refresh, PortfolioQuoteRefresh::Idle);
        for (state, expected) in [
            (QuoteRefresh::Loading, PortfolioQuoteRefresh::Loading),
            (QuoteRefresh::Failed, PortfolioQuoteRefresh::Failed),
            (QuoteRefresh::Ready, PortfolioQuoteRefresh::Idle),
        ] {
            market::set_quote_refresh(state);
            let refreshed = current(&request, &request, &request).unwrap();
            assert_eq!(
                refreshed,
                PortfolioResult {
                    quote_refresh: expected,
                    ..all.clone()
                }
            );
        }
        assert_eq!(all.accounts.total, 5);
        assert_eq!(all.debts.total, 1);
        assert_eq!(all.holdings.total, 2);
        // The debt still counts, so it stays in the account list.
        assert_eq!(all.archived_account_count, 1);
        assert_eq!(all.closed_holding_count, 1);
        assert_eq!(all.missing_currencies, ["USD"]);
        let record = |account: &Account| {
            all.accounts
                .items
                .iter()
                .chain(&all.debts.items)
                .find(|row| row.id == account.as_str())
                .unwrap()
        };
        assert_eq!(record(&unused).balance_minor, None);
        assert_eq!(record(&unused).checked_day, None);
        assert_eq!(record(&checked).balance_minor.as_deref(), Some("0"));
        assert_eq!(
            record(&checked).checked_day.as_deref(),
            Some(yesterday.to_string().as_str())
        );
        assert!(record(&archived_debt).archived);
        assert_eq!(
            record(&archived_debt).balance_minor.as_deref(),
            Some("5000")
        );
        assert_eq!(record(&archived_debt).kind, "liability");
        assert_eq!(
            record(&cash).fx_day.as_deref(),
            Some(today.to_string().as_str())
        );
        assert_eq!(record(&cash).fx_source.as_deref(), Some("base"));
        assert_eq!(record(&usd).fx_day, None);
        assert_eq!(record(&usd).fx_source, None);
        assert_eq!(
            record(&hkd).fx_day.as_deref(),
            Some(yesterday.to_string().as_str())
        );
        assert_eq!(record(&hkd).fx_source.as_deref(), Some("manual"));
        assert!(account_available(&archived_debt));
        assert!(!account_available(&archived_empty));
        assert!(account_available(&unused));
        let cost_row = &all.holdings.items[1];
        let quote_row = &all.holdings.items[0];
        assert_eq!(cost_row.id, cost.id);
        assert_eq!(cost_row.basis, "cost");
        assert_eq!(cost_row.value_minor, "2000");
        assert_eq!(cost_row.quote_day, None);
        assert_eq!(cost_row.quote_source, None);
        assert_eq!(cost_row.unrealized_minor, None);
        assert_eq!(quote_row.id, quoted.id);
        assert_eq!(quote_row.basis, "quote");
        assert_eq!(quote_row.value_minor, "4000");
        assert_eq!(quote_row.quote_source.as_deref(), Some("manual"));
        assert_eq!(quote_row.unrealized_minor.as_deref(), Some("2000"));
        assert_eq!(all.unrealized.minor.as_deref(), Some("2000"));
        assert_eq!(all.unrealized.unavailable_count, 1);
        assert!(all.has_values);
        assert_eq!(all.cash_subtotal.minor.as_deref(), Some("16945"));
        assert_eq!(all.cash_subtotal.missing_currencies, ["USD"]);
        assert_eq!(all.holdings_subtotal.minor.as_deref(), Some("6000"));
        assert_eq!(all.debt_subtotal.minor.as_deref(), Some("5000"));
        assert_eq!(all.allocation.total_minor, "22945");
        for slices in [&all.allocation.by_type, &all.allocation.by_currency] {
            assert_eq!(
                slices.iter().map(|slice| slice.share_tenths).sum::<u16>(),
                1000
            );
        }
        assert!(all.watchlist.is_empty());
        assert_eq!(quote_row.previous_close, None);

        // Two provider closes on adjacent sessions give a daily change; an
        // owner's price for the same day removes it.
        let weekday_before = |day: Date| {
            std::iter::successors(day.yesterday().ok(), |day| day.yesterday().ok())
                .find(|day| day.weekday().to_monday_zero_offset() < 5)
                .unwrap()
        };
        let session = weekday_before(clock::market_days().for_currency(Currency::CNY));
        let prior = weekday_before(session);
        let watched = Security::new("w-watched", "Watched").unwrap();
        let binding = navi_finance::catalog::SecurityBinding {
            security: watched.id.clone(),
            market: "cn_a".into(),
            symbol: "510300".into(),
            currency: "CNY".into(),
        };
        let bar = |day, close| navi_finance::history::DailyBar {
            market: binding.market.clone(),
            symbol: "510300.SH".into(),
            currency: "CNY".into(),
            provider: "tencent:raw".into(),
            day,
            open: close,
            high: close,
            low: close,
            close,
            volume: None,
            fetched_at: jiff::Timestamp::now(),
        };
        crate::infrastructure::database::with(|c| {
            let tx = c.unchecked_transaction().unwrap();
            holdings::store::insert_security(&tx, &watched).unwrap();
            navi_finance::catalog::bind(&tx, &binding).unwrap();
            tx.commit().unwrap();
            for id in [&watched.id, &quoted.id] {
                c.execute(
                    "INSERT INTO watchlist(security,rank) VALUES(?1,(SELECT count(*) FROM watchlist))",
                    [id],
                )
                .unwrap();
            }
            let rows = [bar(prior, 4_000_000), bar(session, 4_100_000)];
            navi_finance::history::save_bars(c, &binding, &rows, jiff::Timestamp::now()).unwrap();
        })
        .unwrap();
        catalog::watchlist_changed();
        finance::load().unwrap();
        market::reload_prices().unwrap();
        let watching = current(&request, &request, &request).unwrap();
        watching.check(&today.to_string()).unwrap();
        // The held security keeps its holding row only.
        let [row] = &watching.watchlist[..] else {
            panic!("one watched security without a position")
        };
        assert_eq!(row.id, watched.id);
        assert_eq!(row.price_scaled.as_deref(), Some("4100000"));
        assert_eq!(
            row.previous_close,
            Some(PortfolioClose {
                day: prior.to_string(),
                price_scaled: "4000000".into(),
            })
        );
        finance::set_quote(&Quote {
            security: watched.id.clone(),
            day: session,
            price: 4_200_000,
        })
        .unwrap();
        market::reload_prices().unwrap();
        let manual = current(&request, &request, &request).unwrap();
        assert_eq!(manual.watchlist[0].quote_source.as_deref(), Some("manual"));
        assert_eq!(manual.watchlist[0].previous_close, None);

        let one = PageRequest {
            offset: 0,
            limit: 1,
        };
        let distribution = allocation(PortfolioDimension::Type, Some("holdings"), &one).unwrap();
        distribution.check(&today.to_string()).unwrap();
        assert_eq!(distribution.allocation, all.allocation);
        let member_page = distribution.members.unwrap();
        assert_eq!(member_page.total, 2);
        assert_eq!(member_page.items[0].id, quoted.id);
        assert!(!member_page.items[0].at_cost);
        assert_eq!(member_page.items[0].cny_minor, "4000");
        let second = allocation(
            PortfolioDimension::Type,
            Some("holdings"),
            &PageRequest {
                offset: 1,
                limit: 1,
            },
        )
        .unwrap();
        let fallback = &second.members.unwrap().items[0];
        assert_eq!(fallback.id, cost.id);
        assert!(fallback.at_cost);
        let empty = allocation(PortfolioDimension::Type, Some("bank"), &one).unwrap();
        empty.check(&today.to_string()).unwrap();
        assert_eq!(empty.members.unwrap().total, 0);
        assert!(
            allocation(PortfolioDimension::Currency, None, &one)
                .unwrap()
                .members
                .is_none()
        );

        let expected = finance::holdings_snapshot()
            .overview_with_rates(
                &finance::transactions_snapshot(),
                today,
                &finance::rates_snapshot(),
            )
            .unwrap();
        assert_eq!(all.net_minor, expected.snapshot.net.to_string());
        assert_eq!(all.assets_minor, expected.snapshot.assets.to_string());
        assert_eq!(all.debt_minor, expected.snapshot.debt.to_string());
        let account_ids: Vec<_> = all
            .accounts
            .items
            .iter()
            .map(|row| row.id.clone())
            .collect();
        assert_eq!(
            account_ids,
            [
                cash.as_str(),
                hkd.as_str(),
                usd.as_str(),
                checked.as_str(),
                unused.as_str()
            ]
        );
        for (offset, id) in account_ids.iter().enumerate() {
            let subset = current(
                &PageRequest {
                    offset: offset as u32,
                    limit: 1,
                },
                &PageRequest {
                    offset: 99,
                    limit: 1,
                },
                &request,
            )
            .unwrap();
            assert_eq!(subset.net_minor, all.net_minor);
            assert_eq!(subset.accounts.total, all.accounts.total);
            assert_eq!(&subset.accounts.items[0].id, id);
            assert_eq!(subset.holdings.total, all.holdings.total);
            assert!(subset.holdings.items.is_empty());
        }
        let wire = serde_json::to_value(&all).unwrap();
        let unused_wire = wire["accounts"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == unused.as_str())
            .unwrap();
        assert_eq!(
            unused_wire.get("balance_minor"),
            Some(&serde_json::Value::Null)
        );
        assert_eq!(
            unused_wire.get("checked_day"),
            Some(&serde_json::Value::Null)
        );
        text("Native portfolio projection checked")
    }

    #[test]
    fn current_portfolio_pages_preserve_exact_domain_totals_and_observation_provenance() {
        let mut config = EngineConfig::new(Root::of::<PortfolioProbe>());
        config.environment.network =
            nsh_core::platform::Network::new(nsh_core::platform::NetworkKind::Wifi);
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Native portfolio projection checked").unwrap();
    }

    #[test]
    fn current_native_observations_distinguish_missing_zero_and_unrepresentable_amounts() {
        use jiff::civil::date;
        let day = date(2026, 12, 6);
        let account = Account::parse("资产/USD:Cash").unwrap();
        let future = BalanceCheck {
            id: "future".into(),
            account: account.clone(),
            day: day.tomorrow().unwrap(),
            actual: 0,
            checked_at: day.at(12, 0, 0, 0),
        };
        let empty = current::compute(
            &[],
            &Book::default(),
            &[],
            std::slice::from_ref(&future),
            day,
        )
        .unwrap();
        assert!(!empty.has_values);
        assert_eq!(subtotal(&empty.cash_subtotal).minor, None);
        assert!(current::checked_days(std::slice::from_ref(&future), day).is_empty());
        let check = BalanceCheck { day, ..future };
        let zero = current::compute(&[], &Book::default(), &[], &[check], day).unwrap();
        assert!(zero.has_values);
        assert_eq!(subtotal(&zero.cash_subtotal).minor.as_deref(), Some("0"));
        let entry = opening(&account, day, "usd-open", 100);
        let missing = current::compute(&[entry], &Book::default(), &[], &[], day).unwrap();
        assert!(missing.has_values);
        assert_eq!(subtotal(&missing.cash_subtotal).minor, None);
        assert_eq!(subtotal(&missing.cash_subtotal).missing_currencies, ["USD"]);
        let cash = Account::parse("资产:Cash").unwrap();
        let entries = [
            opening(&cash, day, "max", i64::MAX),
            opening(&cash, day, "extra", 1),
        ];
        assert!(current::compute(&entries, &Book::default(), &[], &[], day).is_err());
    }

    #[test]
    fn estimated_history_fills_unavailable_days_and_never_reports_partial_fx_as_net_worth() {
        use jiff::civil::date;
        let from = date(2026, 12, 1);
        let cny = date(2026, 12, 2);
        let usd = date(2026, 12, 3);
        let to = date(2026, 12, 4);
        let entries = [
            opening(
                &Account::parse("资产:Cash").unwrap(),
                cny,
                "cny-open",
                10000,
            ),
            opening(
                &Account::parse("资产/USD:Cash").unwrap(),
                usd,
                "usd-open",
                2000,
            ),
        ];
        let rates = [FxRate {
            currency: Currency::USD,
            day: to,
            rate: 7_000_000,
            source: "manual".into(),
        }];
        let history = estimated_history(
            &Book::default(),
            &entries,
            &rates,
            from,
            to,
            &Cancellation::default(),
        )
        .unwrap();
        history.check().unwrap();
        assert_eq!(history.points.len(), 4);
        assert_eq!(history.points[0].status, "unavailable");
        assert_eq!(history.points[0].net_minor, None);
        assert_eq!(history.points[1].status, "complete");
        assert_eq!(history.points[1].net_minor.as_deref(), Some("10000"));
        assert_eq!(history.points[2].status, "missing-fx");
        assert_eq!(history.points[2].net_minor, None);
        assert_eq!(history.points[2].missing_currencies, ["USD"]);
        assert_eq!(history.points[3].status, "complete");
        assert_eq!(history.points[3].net_minor.as_deref(), Some("24000"));
        let empty = estimated_history(
            &Book::default(),
            &[],
            &[],
            from,
            to,
            &Cancellation::default(),
        )
        .unwrap();
        assert!(
            empty
                .points
                .iter()
                .all(|point| point.status == "unavailable" && point.net_minor.is_none())
        );
    }
}
