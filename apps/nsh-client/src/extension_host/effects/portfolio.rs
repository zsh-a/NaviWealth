//! Native portfolio query projection. Headline and historical values use the
//! same domain valuation as Assets; pagination affects only the displayed rows.
mod directory;
pub(super) use directory::directory;
use std::{collections::BTreeMap, sync::Arc};

use crate::{
    extension_host::queries::query_runtime::Cancellation,
    features::finance::{
        catalog, ledger as finance, market,
        market::{PriceSource, PriceSources, QuoteRefresh},
        portfolio::{
            allocation::{Allocation, AllocationSlice},
            current, holding,
            window::Window,
        },
    },
    infrastructure::clock,
};
use jiff::civil::Date;
use navi_extensions::{
    HoldingBinding, MAX_PORTFOLIO_WATCHLIST, Page, PageRequest, PortfolioAccount,
    PortfolioAllocationSlice, PortfolioAllocationSummary, PortfolioClose, PortfolioComparison,
    PortfolioGain, PortfolioHistoryPoint, PortfolioHistoryResult, PortfolioHolding,
    PortfolioQuoteRefresh, PortfolioResult, PortfolioSubtotal,
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    assets,
    currency::{self, Currency, FxRate, Reporting},
    holdings::{Book, Position, Security},
    journal::{self, Transaction},
    performance::{PositionReturn, position_return},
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

pub(super) fn archive_page<T, U>(
    request: &PageRequest,
    data: navi_finance::history::ArchivePage<T>,
    project: impl FnMut(T) -> U,
) -> Page<U> {
    Page {
        offset: request.offset,
        limit: request.limit,
        total: data.total,
        items: data.items.into_iter().map(project).collect(),
    }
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
        card_plan: None,
        archived,
        checked_day: checked_day.map(|day| day.to_string()),
        fx_day,
        fx_source,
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
        metrics: None,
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
        quote_source: source.as_ref().map(PriceSource::provider),
        basis: if quoted { "quote" } else { "cost" }.into(),
        fx_day,
        fx_source,
        recent: vec![],
    }
}

pub(super) fn metrics(
    unit: Currency,
    position: &Position,
    profit: PositionReturn,
    total: Option<i128>,
) -> navi_extensions::PortfolioMetrics {
    let amount = |v: Option<i64>| v.map(|minor| minor.to_string());
    let weight_tenths = total.filter(|&t| t > 0).and_then(|total| {
        let weighted = i128::from(profit.value?) * 1000;
        u16::try_from((weighted + total / 2) / total).ok()
    });
    navi_extensions::PortfolioMetrics {
        quote_quantity_scaled: amount(position.quote_quantity),
        adjusted_price_scaled: amount(
            position
                .quote_quantity
                .and_then(|_| position.valuation_price()),
        ),
        currency: unit.to_string(),
        value_minor: amount(profit.value),
        gain_minor: amount(profit.unrealized),
        daily_minor: amount(profit.daily),
        lifetime_minor: amount(profit.lifetime),
        exchange_minor: amount(profit.exchange),
        fees_minor: amount(profit.fees_native),
        average_scaled: amount(position.average()),
        dividends_minor: position.dividends.to_string(),
        weight_tenths,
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
        minor: group.has_included.then(|| group.total_minor.to_string()),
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
    report: Reporting<'_>,
    day: Date,
) -> Result<PortfolioGain, String> {
    let mut by_currency = BTreeMap::<Currency, i128>::new();
    let mut unavailable = 0;
    for (security, position) in positions {
        let currency = security.currency();
        if let Some(value) = position
            .unrealized()
            .filter(|_| report.rate(currency, day).is_ok())
        {
            *by_currency.entry(currency).or_default() += i128::from(value);
        } else {
            unavailable += 1;
        }
    }
    let mut total = 0_i128;
    for (currency, minor) in &by_currency {
        let rate = report.rate(*currency, day).map_err(|_| "missing gain FX")?;
        let minor =
            i64::try_from(*minor).map_err(|_| "portfolio gain exceeds native money range")?;
        total += i128::from(rate.convert(minor).map_err(|error| error.to_string())?);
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
    report: Reporting<'_>,
    day: Date,
) -> Option<PortfolioComparison> {
    let from = day.checked_sub(jiff::Span::new().days(30)).ok()?;
    let points = book.valuation_range_until(entries, report, from, day, || false)?;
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
        Reporting::cny(&finance::rates_snapshot()),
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
    unit: Currency,
    day: Date,
    entries: Arc<Vec<Transaction>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
    checks: Arc<Vec<BalanceCheck>>,
    accounts: Arc<Vec<Account>>,
    archived: Arc<Vec<Account>>,
    purposes: Arc<BTreeMap<Account, AccountPurpose>>,
    plans: Arc<navi_finance::plans::Plans>,
}

impl PartialEq for CurrentInputs {
    fn eq(&self, other: &Self) -> bool {
        self.day == other.day
            && self.unit == other.unit
            && Arc::ptr_eq(&self.entries, &other.entries)
            && Arc::ptr_eq(&self.book, &other.book)
            && Arc::ptr_eq(&self.rates, &other.rates)
            && Arc::ptr_eq(&self.checks, &other.checks)
            && Arc::ptr_eq(&self.accounts, &other.accounts)
            && Arc::ptr_eq(&self.archived, &other.archived)
            && Arc::ptr_eq(&self.purposes, &other.purposes)
            && Arc::ptr_eq(&self.plans, &other.plans)
    }
}

struct PreparedPortfolio {
    overview: current::Overview,
    liquidity: Option<navi_finance::plans::Liquidity>,
    checked: BTreeMap<Account, Date>,
    stale_rates: BTreeMap<Currency, Date>,
    comparison: Option<PortfolioComparison>,
    // In the exact order of overview.positions.open; independent of paging and sorting.
    returns: Vec<PositionReturn>,
    total: Option<i128>,
}

type CurrentCache =
    crate::extension_host::queries::query_runtime::DerivedCache<CurrentInputs, PreparedPortfolio>;

impl CurrentInputs {
    fn reporting(&self) -> Reporting<'_> {
        Reporting {
            unit: self.unit,
            rates: &self.rates,
        }
    }
    fn capture(unit: Currency) -> Self {
        Self {
            unit,
            day: clock::today().0,
            entries: finance::transactions_snapshot(),
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
            checks: finance::checks_snapshot(),
            accounts: finance::accounts_snapshot(),
            archived: finance::archived_accounts(),
            purposes: finance::purposes_snapshot(),
            plans: finance::plans_snapshot(),
        }
    }
}

fn prepare_current(data: &CurrentInputs) -> Result<PreparedPortfolio, String> {
    let report = data.reporting();
    let overview = current::compute_in(&data.entries, &data.book, report, &data.checks, data.day)?;
    let comparison = overview
        .has_values
        .then(|| comparison(&data.entries, &data.book, report, data.day))
        .flatten();
    let returns: Vec<_> = overview
        .positions
        .open
        .iter()
        .map(|(security, position)| {
            position_return(&data.book, security, position, data.day, report)
        })
        .collect();
    let total = returns.iter().map(|p| p.value.map(i128::from)).sum();
    let checked = navi_finance::assets::balance_dates(&data.entries, &data.checks, data.day)
        .into_iter()
        .map(|(account, day)| (account.clone(), day))
        .collect();
    let liquidity = navi_finance::plans::liquidity(
        &data.plans,
        &data.entries,
        &data.checks,
        &data.archived,
        data.day,
        report,
    );
    let mut stale_rates = BTreeMap::new();
    let held = overview
        .balances
        .iter()
        .filter(|(a, n)| a.is_cash() && **n != 0)
        .map(|(a, _)| a.currency())
        .chain(overview.positions.open.iter().map(|(s, _)| s.currency()));
    let units = held
        .filter(|c| *c != data.unit)
        .flat_map(|c| [c, data.unit])
        .collect::<std::collections::BTreeSet<_>>();
    for code in units {
        if code != Currency::CNY
            && let Some(r) = currency::rate_in(&data.rates, code, data.day)
            && data
                .day
                .since(r.day)
                .is_ok_and(|age| i64::from(age.get_days()) > crate::features::metrics::FRESH_DAYS)
        {
            stale_rates.insert(code, r.day);
        }
    }
    Ok(PreparedPortfolio {
        stale_rates,
        overview,
        liquidity,
        checked,
        comparison,
        returns,
        total,
    })
}

#[cfg(test)]
pub(in crate::extension_host) fn current(
    accounts_request: &PageRequest,
    holdings_request: &PageRequest,
    debts_request: &PageRequest,
) -> Result<PortfolioResult, String> {
    let data = CurrentInputs::capture(Currency::CNY);
    let prepared = prepare_current(&data)?;
    project_current(
        &data,
        &prepared,
        accounts_request,
        holdings_request,
        debts_request,
        None,
    )
}

/// Native pages request one immutable valuation; the complete account and
/// holdings calculations run off the UI thread. The final small page still
/// resolves current price provenance via the native SQLite owner.
pub(super) async fn native_current(
    accounts_request: &PageRequest,
    holdings_request: &PageRequest,
    debts_request: &PageRequest,
    order: Option<navi_extensions::HoldingOrder>,
    unit: Currency,
) -> Result<PortfolioResult, String> {
    let data = CurrentInputs::capture(unit);
    let prepared = resolve(&data).await?;
    project_current(
        &data,
        &prepared,
        accounts_request,
        holdings_request,
        debts_request,
        order,
    )
}

async fn resolve(data: &CurrentInputs) -> Result<Arc<PreparedPortfolio>, String> {
    let worker_data = data.clone();
    let cache = nsh_core::prelude::global::<CurrentCache>().get_untracked();
    nsh_core::prelude::blocking(move || {
        cache.resolve(worker_data.clone(), || prepare_current(&worker_data))
    })
    .await
    .map_err(|error| error.to_string())?
}

impl CurrentInputs {
    fn allocation(
        &self,
        prepared: &PreparedPortfolio,
        sources: &PriceSources,
        investments: bool,
    ) -> Result<Allocation, String> {
        let empty = BTreeMap::new();
        Allocation::from_values(
            if investments {
                &empty
            } else {
                &prepared.overview.balances
            },
            &prepared.overview.positions.open,
            self.reporting(),
            &self.purposes,
            self.day,
            |id| sources.binding(id),
        )
    }
}

fn project_current(
    data: &CurrentInputs,
    prepared: &PreparedPortfolio,
    accounts_request: &PageRequest,
    holdings_request: &PageRequest,
    debts_request: &PageRequest,
    order: Option<navi_extensions::HoldingOrder>,
) -> Result<PortfolioResult, String> {
    let overview = &prepared.overview;
    let day = data.day;
    let report = data.reporting();
    let rates = &data.rates;
    let accounts = &data.accounts;
    let archived = &data.archived;
    let sources = PriceSources::current();
    let allocation = project_allocation(&data.allocation(prepared, &sources, false)?)?;
    let checked_days = &prepared.checked;
    let account_row = |account: &Account| {
        let checked_day = checked_days.get(account).copied();
        let balance = overview
            .balances
            .get(account)
            .copied()
            .or_else(|| checked_day.map(|_| 0))
            .map(|balance| assets::displayed(account, balance));
        let mut row = account_row(
            account,
            archived.contains(account),
            data.purposes.get(account).copied(),
            balance,
            checked_day,
            rates,
            day,
        );
        if data
            .plans
            .get(account)
            .is_some_and(|p| matches!(p.terms, navi_finance::plans::Terms::Card { .. }))
        {
            row.card_plan = Some(true);
        }
        row
    };
    let ranked =
        |kind| current::ranked_accounts(kind, accounts, archived, &overview.balances, report, day);
    let account_page = page(accounts_request, ranked(AccountKind::Assets), &account_row)?;
    let debts = page(debts_request, ranked(AccountKind::Liabilities), account_row)?;
    // Resolve real mark provenance only for the requested rows.
    let mut positions: Vec<_> = overview
        .positions
        .open
        .iter()
        .zip(&prepared.returns)
        .collect();
    if let Some(order) = order {
        use navi_extensions::HoldingMetric;
        positions.sort_by_cached_key(|((security, position), profit)| {
            let converted = |minor: i64| {
                report
                    .rate(security.currency(), day)
                    .ok()?
                    .convert(minor)
                    .ok()
            };
            let metric = match order.field {
                HoldingMetric::Value | HoldingMetric::Weight => profit.value.map(i128::from),
                HoldingMetric::Gain => profit.unrealized.map(i128::from),
                HoldingMetric::Return => holding::unrealized_tenths(position),
                HoldingMetric::Daily => profit.daily.map(i128::from),
                HoldingMetric::Price => position
                    .valuation_price()
                    .and_then(converted)
                    .map(i128::from),
                HoldingMetric::Quantity => Some(i128::from(position.quantity)),
                HoldingMetric::UnitCost => position.average().and_then(converted).map(i128::from),
                HoldingMetric::Cost => converted(position.cost).map(i128::from),
                HoldingMetric::Dividends => converted(position.dividends).map(i128::from),
                HoldingMetric::Lifetime => profit.lifetime.map(i128::from),
            };
            // Reverse only known values so missing metrics stay last in both directions.
            (
                metric.is_none(),
                metric.map(|value| if order.ascending { value } else { -value }),
            )
        });
    }
    let holdings = page(
        holdings_request,
        positions,
        |((security, position), profit)| PortfolioHolding {
            metrics: Some(metrics(data.unit, position, *profit, prepared.total)),
            ..holding_row(security, position, &sources, rates, day)
        },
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
        stale_rates: prepared
            .stale_rates
            .keys()
            .map(ToString::to_string)
            .collect(),
        liquidity: prepared.liquidity.as_ref().map(|p| {
            let single = |kind| {
                let mut items = p.items.iter().filter(|item| item.account.kind() == kind);
                let one = items.next()?;
                items.next().is_none().then_some(one)
            };
            let reserve = single(AccountKind::Assets);
            let repayment = single(AccountKind::Liabilities);
            let single_repayment = repayment.and_then(|item| {
                Some(navi_extensions::RepaymentSummary {
                    name: item.account.name().to_owned(),
                    day: item.due?.to_string(),
                })
            });
            navi_extensions::PortfolioLiquidity {
                has_breakdown: p.items.len()
                    > usize::from(reserve.is_some()) + usize::from(single_repayment.is_some()),
                single_reserve: reserve.map(|item| item.account.name().to_owned()),
                single_repayment,
                cash_minor: p.cash.map(|v| v.to_string()),
                reserved_minor: p.reserved.map(|v| v.to_string()),
                upcoming_minor: p.upcoming.map(|v| v.to_string()),
                available_minor: p.available.map(|v| v.to_string()),
            }
        }),
        display_rates: [Currency::USD, Currency::HKD]
            .into_iter()
            .filter_map(|currency| {
                let rate = currency::rate_in(rates, currency, day)?;
                Some((
                    currency.code().into(),
                    navi_extensions::ValuationRatePoint {
                        day: rate.day.to_string(),
                        rate_scaled: rate.rate.to_string(),
                        source: rate.source,
                    },
                ))
            })
            .collect(),
        day: day.to_string(),
        currency: data.unit.to_string(),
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
        unchecked_count: count(
            overview
                .balances
                .keys()
                .filter(|account| {
                    current::displayed_account(account, archived, &overview.balances)
                        && !checked_days.contains_key(*account)
                })
                .count(),
        )?,
        cost_count: count(
            overview
                .positions
                .open
                .iter()
                .filter(|(_, p)| p.value.is_none())
                .count(),
        )?,
        earlier_count: count(
            overview
                .positions
                .open
                .iter()
                .filter(|(s, p)| {
                    p.quote
                        .as_ref()
                        .is_some_and(|q| sources.is_earlier(q, s.currency()))
                })
                .count(),
        )?,
        allocation,
        unrealized: gain(&overview.positions.open, report, day)?,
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
        comparison: prepared.comparison.clone(),
    })
}

fn project_slices(slices: &[AllocationSlice]) -> Result<Vec<PortfolioAllocationSlice>, String> {
    slices
        .iter()
        .map(|slice| {
            Ok(PortfolioAllocationSlice {
                key: slice.key.id().into(),
                minor: slice.amount_minor.to_string(),
                share_tenths: slice.share_tenths,
                member_count: count(slice.members)?,
            })
        })
        .collect()
}

fn project_allocation(allocation: &Allocation) -> Result<PortfolioAllocationSummary, String> {
    Ok(PortfolioAllocationSummary {
        total_minor: allocation.total_minor.to_string(),
        debt_minor: allocation.debt_minor.to_string(),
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
        by_market: project_slices(&allocation.by_market)?,
        by_member: project_slices(&allocation.by_member)?,
        by_type: project_slices(&allocation.by_type)?,
        by_currency: project_slices(&allocation.by_currency)?,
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
        Reporting::cny(&finance::rates_snapshot()),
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
    unit: Currency,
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
        estimated_history(
            &book,
            &entries,
            Reporting {
                unit,
                rates: &rates,
            },
            first,
            last,
            &cancellation,
        )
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
    report: Reporting<'_>,
    from: Date,
    to: Date,
    cancellation: &Cancellation,
) -> Result<PortfolioHistoryResult, String> {
    let mut values = book
        .valuation_range_until(entries, report, from, to, || cancellation.is_cancelled())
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
        currency: report.unit.to_string(),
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

        // Both positions count once, the unquoted one at its cost.
        let held = all
            .allocation
            .by_type
            .iter()
            .find(|slice| slice.key == "holdings")
            .unwrap();
        assert_eq!(held.member_count, 2);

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
                checked.as_str(),
                unused.as_str(),
                usd.as_str()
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
        assert_eq!(all.unchecked_count, 0);
        assert_eq!(all.cost_count, 1);
        // An unanchored movement outside the displayed page still qualifies
        // the headline. Unused accounts and confirmed zero are not movements.
        finance::save(
            journal::spend(
                Entry {
                    id: "unanchored".into(),
                    at: today.at(14, 0, 0, 0),
                    payee: String::new(),
                    note: String::new(),
                    source: Source::Manual,
                },
                &unused,
                &navi_finance::account::defaults::other_expense(),
                90,
            )
            .unwrap(),
        )
        .unwrap();
        let first = PageRequest {
            offset: 0,
            limit: 1,
        };
        let head = current(&first, &first, &first).unwrap();
        assert!(head.accounts.items[0].checked_day.is_some());
        assert_eq!(head.unchecked_count, 1);
        assert_eq!(head.cost_count, 1);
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
        assert!(navi_finance::assets::checked_days(std::slice::from_ref(&future), day).is_empty());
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
            Reporting::cny(&rates),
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
            Reporting::cny(&[]),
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
