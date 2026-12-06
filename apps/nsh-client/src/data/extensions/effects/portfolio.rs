//! Native portfolio query projection. Headline and historical values use the
//! same domain valuation as Assets; pagination affects only the displayed rows.
use std::collections::BTreeMap;

use crate::data::{
    clock, finance,
    market::{PriceSource, PriceSources},
};
use jiff::civil::Date;
use navi_extensions::{
    Page, PageRequest, PortfolioAccount, PortfolioHistoryPoint, PortfolioHistoryResult,
    PortfolioHolding, PortfolioResult,
};
use navi_finance::{
    account::{Account, AccountKind},
    assets,
    currency::{self, Currency, FxRate},
    holdings::Book,
    journal::{self, Transaction},
};

fn count(length: usize) -> Result<u32, String> {
    u32::try_from(length).map_err(|_| "portfolio row count is too large".to_owned())
}

/// Echo the exact requested page, including empty pages beyond the end.
fn page<T, U>(
    request: &PageRequest,
    rows: Vec<T>,
    project: impl FnMut(T) -> U,
) -> Result<Page<U>, String> {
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

/// Main Assets includes all active own cash accounts and archived accounts
/// only while they have a nonzero balance. Closed accounts and securities
/// have separate native history pages.
fn displayed_account(
    account: &Account,
    archived: &[Account],
    balances: &BTreeMap<Account, i64>,
) -> bool {
    account.is_cash()
        && (!archived.contains(account)
            || balances.get(account).is_some_and(|balance| *balance != 0))
}

pub(super) fn account_available(account: &Account) -> bool {
    let entries = finance::transactions_snapshot();
    let today = clock::today().0;
    let balances = journal::balances(entries.iter().filter(|entry| entry.at.date() <= today));
    finance::accounts_snapshot().contains(account)
        && displayed_account(account, &finance::archived_accounts(), &balances)
}

fn fx(rates: &[FxRate], currency: Currency, day: Date) -> (Option<String>, Option<String>) {
    match currency::rate_in(rates, currency, day) {
        Some(rate) => (Some(rate.day.to_string()), Some(rate.source)),
        None => (None, None),
    }
}

pub(super) fn current(
    accounts_request: &PageRequest,
    holdings_request: &PageRequest,
) -> Result<PortfolioResult, String> {
    let day = clock::today().0;
    let entries = finance::transactions_snapshot();
    let book = finance::holdings_snapshot();
    let rates = finance::rates_snapshot();
    let accounts = finance::accounts_snapshot();
    let archived = finance::archived_accounts();
    let checks = finance::checks_snapshot();
    let overview = book
        .overview_with_rates(&entries, day, &rates)
        .map_err(|error| error.to_string())?;
    let balances = journal::balances(entries.iter().filter(|entry| entry.at.date() <= day));
    let checked_days = checks.iter().filter(|check| check.day <= day).fold(
        BTreeMap::<&Account, Date>::new(),
        |mut days, check| {
            days.entry(&check.account)
                .and_modify(|day| *day = (*day).max(check.day))
                .or_insert(check.day);
            days
        },
    );
    let mut displayed = accounts
        .iter()
        .filter(|account| displayed_account(account, &archived, &balances))
        .collect::<Vec<_>>();
    // Identity ordering, rather than values that change with marks, makes
    // paging deterministic over the exact current snapshot.
    displayed.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    let accounts = page(accounts_request, displayed, |account| {
        let checked_day = checked_days.get(account).map(ToString::to_string);
        let balance_minor = balances
            .get(account)
            .copied()
            .or_else(|| checked_day.as_ref().map(|_| 0))
            .map(|balance| assets::displayed(account, balance).to_string());
        let (fx_day, fx_source) = fx(&rates, account.currency(), day);
        PortfolioAccount {
            id: account.as_str().to_owned(),
            name: account.name().to_owned(),
            currency: account.currency().to_string(),
            balance_minor,
            kind: if account.kind() == AccountKind::Liabilities {
                "liability"
            } else {
                "asset"
            }
            .into(),
            archived: archived.contains(account),
            checked_day,
            fx_day,
            fx_source,
        }
    })?;

    let mut positions = Vec::new();
    let mut closed = 0usize;
    for security in &book.securities {
        let position = book
            .position(security, day)
            .map_err(|error| error.to_string())?;
        if position.quantity != 0 {
            positions.push((security, position));
        } else if position.closed_at.is_some() {
            closed += 1;
        }
    }
    positions.sort_unstable_by(|(a, _), (b, _)| a.id.cmp(&b.id));
    // The existing native quote resolver identifies manual marks, historical
    // close providers and persisted Tencent samples. Resolve only page rows.
    let sources = PriceSources::current();
    let holdings = page(holdings_request, positions, |(security, position)| {
        let quote = position.quote.as_ref();
        let quote_source = quote
            .and_then(|q| sources.source(q))
            .map(|source| match source {
                PriceSource::Manual => "manual".into(),
                PriceSource::Close(provider) => provider,
                PriceSource::Sampled { .. } => "tencent".into(),
            });
        let (fx_day, fx_source) = fx(&rates, security.currency(), day);
        PortfolioHolding {
            id: security.id.clone(),
            name: security.name.clone(),
            currency: security.currency().to_string(),
            quantity_scaled: position.quantity.to_string(),
            cost_minor: position.cost.to_string(),
            value_minor: position.value.unwrap_or(position.cost).to_string(),
            quote_day: quote.map(|q| q.day.to_string()),
            price_scaled: quote.map(|q| q.price.to_string()),
            quote_source,
            basis: if position.value.is_some() {
                "quote"
            } else {
                "cost"
            }
            .into(),
            fx_day,
            fx_source,
        }
    })?;
    Ok(PortfolioResult {
        day: day.to_string(),
        currency: "CNY".into(),
        net_minor: overview.snapshot.net.to_string(),
        assets_minor: overview.snapshot.assets.to_string(),
        debt_minor: overview.snapshot.debt.to_string(),
        missing_currencies: overview.missing.iter().map(ToString::to_string).collect(),
        accounts,
        holdings,
        archived_account_count: count(archived.len())?,
        closed_holding_count: count(closed)?,
    })
}

pub(super) fn history(from: &str, to: &str) -> Result<PortfolioHistoryResult, String> {
    let first = from
        .parse::<Date>()
        .map_err(|_| "invalid portfolio history start")?;
    let last = to
        .parse::<Date>()
        .map_err(|_| "invalid portfolio history end")?;
    Ok(estimated_history(
        &finance::holdings_snapshot(),
        &finance::transactions_snapshot(),
        &finance::rates_snapshot(),
        first,
        last,
    ))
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
) -> PortfolioHistoryResult {
    let mut values = book
        .valuation_range(entries, rates, from, to)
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
    PortfolioHistoryResult {
        from: from.to_string(),
        to: to.to_string(),
        currency: "CNY".into(),
        basis: "estimated".into(),
        points,
    }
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
        crate::data::db::open().unwrap();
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
        crate::data::market::reload_prices().unwrap();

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
        let all = current(&request, &request).unwrap();
        all.check(&today.to_string()).unwrap();
        assert_eq!(all.accounts.total, 6);
        assert_eq!(all.holdings.total, 2);
        assert_eq!(all.archived_account_count, 2);
        assert_eq!(all.closed_holding_count, 1);
        assert_eq!(all.missing_currencies, ["USD"]);
        let record = |account: &Account| {
            all.accounts
                .items
                .iter()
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
        assert_eq!(all.holdings.items[0].id, cost.id);
        assert_eq!(all.holdings.items[0].basis, "cost");
        assert_eq!(all.holdings.items[0].value_minor, "2000");
        assert_eq!(all.holdings.items[0].quote_day, None);
        assert_eq!(all.holdings.items[0].quote_source, None);
        assert_eq!(all.holdings.items[1].id, quoted.id);
        assert_eq!(all.holdings.items[1].basis, "quote");
        assert_eq!(all.holdings.items[1].value_minor, "4000");
        assert_eq!(
            all.holdings.items[1].quote_source.as_deref(),
            Some("manual")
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
        assert!(account_ids.windows(2).all(|pair| pair[0] < pair[1]));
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
        let mut app = Headless::start(EngineConfig::new(Root::of::<PortfolioProbe>())).unwrap();
        app.wait_for("Native portfolio projection checked").unwrap();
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
        let history = estimated_history(&Book::default(), &entries, &rates, from, to);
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
        let empty = estimated_history(&Book::default(), &[], &[], from, to);
        assert!(
            empty
                .points
                .iter()
                .all(|point| point.status == "unavailable" && point.net_minor.is_none())
        );
    }
}
