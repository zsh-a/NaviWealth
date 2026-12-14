//! Native valuation maintenance: immutable observations and their actual
//! provenance. Querying reads only local snapshots and bounded archive pages;
//! every refresh or editor is an explicit native owner action.
use super::portfolio::{period_window, sample_indices};
use crate::{
    features::finance::{
        history, ledger as finance, market,
        market::RateStatus,
        portfolio::{current, window::rate_backfill_start},
    },
    infrastructure::clock,
};
use jiff::{Timestamp, civil::Date};
use navi_extensions::{
    HistoricalRateGap, HistoricalRatesResult, HoldingPeriod, Page, PageRequest, RouteParam, Scope,
    ValuationAction, ValuationAffected, ValuationBar, ValuationChange, ValuationChangesResult,
    ValuationCloseGroup, ValuationCloseKey, ValuationCloseVersionsResult, ValuationClosesResult,
    ValuationRateCurrent, ValuationRatePoint, ValuationRateStatus, ValuationRatesResult,
    historical_rate_params,
};
use navi_finance::{
    currency::{self, Currency, FxRate},
    history::{ArchivePage, CloseKey, DailyBar, Instrument, PriceChange},
};
use navi_health::meal::Day;

fn foreign(value: &str) -> Result<Currency, String> {
    match value {
        "USD" => Ok(Currency::USD),
        "HKD" => Ok(Currency::HKD),
        _ => Err("Invalid exchange rate currency.".into()),
    }
}
fn rate_point(rate: &FxRate) -> ValuationRatePoint {
    ValuationRatePoint {
        day: rate.day.to_string(),
        rate_scaled: rate.rate.to_string(),
        source: rate.source.clone(),
    }
}
pub(super) fn status(value: Option<RateStatus>) -> Result<Option<ValuationRateStatus>, String> {
    value
        .map(|value| {
            let (state, failed_at) = match value {
                RateStatus::Loading => ("loading", None),
                RateStatus::Ready => ("ready", None),
                RateStatus::Empty => ("empty", None),
                RateStatus::Failed(at) => (
                    "failed",
                    Some(
                        Timestamp::from_millisecond(at)
                            .map_err(|e| e.to_string())?
                            .to_string(),
                    ),
                ),
            };
            Ok(ValuationRateStatus {
                state: state.into(),
                failed_at,
            })
        })
        .transpose()
}
fn affected(
    c: Currency,
    request: &PageRequest,
    day: Date,
) -> Result<Option<Page<ValuationAffected>>, String> {
    request.check()?;
    let Ok(valuation) = current::compute(
        &finance::transactions_snapshot(),
        &finance::holdings_snapshot(),
        &finance::rates_snapshot(),
        &finance::checks_snapshot(),
        day,
    ) else {
        return Ok(None);
    };
    let rows = valuation
        .excluded
        .get(&c)
        .map(|group| {
            [
                ("cash", &group.cash),
                ("debt", &group.debt),
                ("holding", &group.holdings),
            ]
            .into_iter()
            .flat_map(|(kind, names)| names.iter().map(move |name| (kind, name)))
            .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    super::portfolio::page(request, rows, |(kind, name)| ValuationAffected {
        kind: kind.into(),
        name: name.clone(),
    })
    .map(Some)
}

pub(super) fn rates(
    currency: &str,
    period: HoldingPeriod,
    rates_page: &PageRequest,
    affected_page: &PageRequest,
) -> Result<ValuationRatesResult, String> {
    let c = foreign(currency)?;
    let day = clock::today().0;
    let saved = finance::rates_snapshot();
    let entries = finance::transactions_snapshot();
    let mut rows = saved
        .iter()
        .filter(|rate| rate.currency == c && rate.day <= day)
        .collect::<Vec<_>>();
    rows.sort_by_key(|rate| rate.day);
    let from = period_window(period).start(day, rows.first().map_or(day, |rate| rate.day));
    rows.retain(|rate| rate.day >= from);
    let trend = sample_indices(rows.len())
        .into_iter()
        .map(|index| rate_point(rows[index]))
        .collect();
    let rates = super::portfolio::page(rates_page, rows.into_iter().rev().collect(), rate_point)?;
    let current = [Currency::USD, Currency::HKD]
        .into_iter()
        .map(|currency| {
            Ok(ValuationRateCurrent {
                currency: currency.to_string(),
                rate: currency::rate_in(&saved, currency, day)
                    .as_ref()
                    .map(rate_point),
                status: status(market::rate_status(currency, None))?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let historical = rate_backfill_start(c, period_window(period), day, &entries, &saved)
        .zip(day.yesterday().ok())
        .filter(|(from, to)| from <= to)
        .and_then(|period| market::rate_status(c, Some(period)));
    Ok(ValuationRatesResult {
        day: day.to_string(),
        currency: currency.into(),
        period,
        from: from.to_string(),
        to: day.to_string(),
        current,
        history_status: status(historical)?,
        rates,
        trend,
        affected: affected(c, affected_page, day)?,
    })
}

fn historical_scope(scope: &Scope) -> Option<(Currency, Day, Day)> {
    let Scope::Feature { params, .. } = scope else {
        return None;
    };
    let (currency, from, to) = historical_rate_params(params, clock::today().0)?;
    Some((foreign(currency).ok()?, Day(from), Day(to)))
}

pub(super) fn historical(
    scope: &Scope,
    request: &PageRequest,
) -> Result<HistoricalRatesResult, String> {
    let (currency, from, to) = historical_scope(scope).ok_or("Invalid historical rate scope.")?;
    let saved = finance::rates_snapshot();
    let data = currency::historical_rates(&saved, currency, from.0, to.0, clock::today().0)
        .map_err(|error| error.to_string())?;
    Ok(HistoricalRatesResult {
        currency: currency.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        opening: data.opening.map(rate_point),
        missing: data.missing.map(|(from, to)| HistoricalRateGap {
            from: from.to_string(),
            to: to.to_string(),
        }),
        rates: super::portfolio::page(request, data.rates, rate_point)?,
        next: data.next.map(rate_point),
        status: status(history::gap_status(currency, from.0, to.0))?,
    })
}

fn validate_security(security: Option<&str>) -> Result<(), String> {
    if security.is_some_and(|id| {
        !finance::holdings_snapshot()
            .securities
            .iter()
            .any(|s| s.id == id)
    }) {
        return Err("This holding is unavailable.".into());
    }
    Ok(())
}
fn archive_page<T, U>(
    request: &PageRequest,
    data: ArchivePage<T>,
    project: impl FnMut(T) -> U,
) -> Page<U> {
    Page {
        offset: request.offset,
        limit: request.limit,
        total: data.total,
        items: data.items.into_iter().map(project).collect(),
    }
}
fn close_key(key: CloseKey) -> ValuationCloseKey {
    ValuationCloseKey {
        market: key.market,
        symbol: key.symbol,
        currency: key.currency,
        day: key.day.to_string(),
    }
}
pub(super) fn bar(row: DailyBar) -> ValuationBar {
    ValuationBar {
        provider: row.provider,
        open_scaled: row.open.to_string(),
        high_scaled: row.high.to_string(),
        low_scaled: row.low.to_string(),
        close_scaled: row.close.to_string(),
        volume: row.volume.map(|value| value.to_string()),
        fetched_at: row.fetched_at.to_string(),
    }
}

pub(super) fn closes(
    security: Option<&str>,
    request: &PageRequest,
) -> Result<ValuationClosesResult, String> {
    request.check()?;
    validate_security(security)?;
    let data = history::close_groups(security, request.offset, u32::from(request.limit))?;
    Ok(ValuationClosesResult {
        security: security.map(str::to_owned),
        page: archive_page(request, data, |group| ValuationCloseGroup {
            key: close_key(group.latest.key()),
            latest: bar(group.latest),
            version_count: group.version_count,
        }),
    })
}
pub(super) fn versions(
    security: Option<&str>,
    group: &ValuationCloseKey,
    request: &PageRequest,
) -> Result<ValuationCloseVersionsResult, String> {
    request.check()?;
    group.check()?;
    validate_security(security)?;
    let key = CloseKey {
        market: group.market.clone(),
        symbol: group.symbol.clone(),
        currency: group.currency.clone(),
        day: group.day.parse::<Date>().map_err(|e| e.to_string())?,
    };
    let data = history::close_versions(security, &key, request.offset, u32::from(request.limit))?;
    Ok(ValuationCloseVersionsResult {
        security: security.map(str::to_owned),
        group: group.clone(),
        page: archive_page(request, data, bar),
    })
}
fn change(row: PriceChange) -> ValuationChange {
    let (kind, name, currency) = match row.instrument {
        Instrument::ExchangeRate(currency) => (
            "rate",
            format!("{currency} → CNY"),
            Some(currency.to_string()),
        ),
        Instrument::Security { name, currency } => {
            ("security", name, currency.map(|c| c.to_string()))
        }
    };
    ValuationChange {
        id: row.id.to_string(),
        kind: kind.into(),
        security: row.security,
        name,
        currency,
        day: row.day.to_string(),
        received_at: row.received_at.to_string(),
        value_scaled: row.value.to_string(),
        source: row.source,
        symbol: row.symbol,
        previous_binding: row.previous_binding,
        baseline: row.baseline,
    }
}
pub(super) fn changes(
    security: Option<&str>,
    request: &PageRequest,
) -> Result<ValuationChangesResult, String> {
    request.check()?;
    validate_security(security)?;
    let data = history::changes_page(security, request.offset, u32::from(request.limit))?;
    Ok(ValuationChangesResult {
        security: security.map(str::to_owned),
        page: archive_page(request, data, change),
    })
}

fn require_global_scope(scope: &Scope) -> Result<(), String> {
    let Scope::Feature { params, .. } = scope else {
        return Err("Valuation action requires its selected page.".into());
    };
    let text = |key| match params.get(key) {
        Some(RouteParam::Text(value)) => Ok(value.as_str()),
        _ => Err("Invalid valuation scope."),
    };
    let security = text("security")?;
    let currency = text("currency")?;
    let security = (!security.is_empty()).then(|| security.to_owned());
    validate_security(security.as_deref())?;
    if security.is_some() {
        return Err("A holding archive cannot change exchange rates.".into());
    }
    if !currency.is_empty() {
        foreign(currency)?;
    }
    Ok(())
}

pub(super) fn action(scope: &Scope, target: &ValuationAction) -> Result<(), String> {
    if let Some((currency, from, to)) = historical_scope(scope) {
        return historical_action(currency, from, to, target);
    }
    if matches!(
        target,
        ValuationAction::EditPrice { .. }
            | ValuationAction::BindListing {}
            | ValuationAction::RefreshPrices {}
            | ValuationAction::ChartMode { .. }
    ) {
        let Scope::Feature { params, .. } = scope else {
            return Err("Select a security.".into());
        };
        let Some(RouteParam::Text(id)) = params.get("security") else {
            return Err("Select a security.".into());
        };
        validate_security(Some(id))?;
        let day = match target {
            ValuationAction::BindListing {} => {
                return super::holding_detail::action(
                    id,
                    &navi_extensions::HoldingAction::BindListing {},
                );
            }
            ValuationAction::RefreshPrices {} => {
                if !market::live_enabled() {
                    return Err("Market updates are disabled.".into());
                }
                return super::holding_detail::action(
                    id,
                    &navi_extensions::HoldingAction::RefreshPrices {
                        period: HoldingPeriod::All,
                    },
                );
            }
            ValuationAction::ChartMode { mode } => return super::prices::remember(*mode),
            ValuationAction::EditPrice { day } => day,
            _ => unreachable!(),
        };
        let day = day.parse::<Day>().map_err(|e| e.to_string())?;
        if day > clock::today() {
            return Err("Select a past or current date.".into());
        }
        crate::shell::presentation::present(crate::shell::presentation::Task::Holding {
            id: id.clone(),
            task: crate::shell::nav::HoldingTask::UpdatePrice { day },
        });
        return Ok(());
    }
    require_global_scope(scope)?;
    match target {
        ValuationAction::EditRate { currency, day } => {
            let currency = foreign(currency)?;
            let date = day.parse::<Date>().map_err(|e| e.to_string())?;
            if date.to_string() != *day || date > clock::today().0 {
                return Err("Choose a valid rate date.".into());
            }
            crate::shell::presentation::present(crate::shell::presentation::Task::FxRate {
                currency,
                day: Day(date),
                range: None,
            });
        }
        ValuationAction::RetryRate { currency } => {
            let currency = foreign(currency)?;
            if matches!(
                market::rate_status(currency, None),
                Some(RateStatus::Loading)
            ) {
                return Err("Exchange rate update is already running.".into());
            }
            market::retry_fx(currency);
        }
        ValuationAction::RefreshRates { currency, period } => {
            let currency = foreign(currency)?;
            let today = clock::today().0;
            let from = rate_backfill_start(
                currency,
                period_window(*period),
                today,
                &finance::transactions_snapshot(),
                &finance::rates_snapshot(),
            )
            .ok_or("This period has no historical refresh.")?;
            history::request_range(history::HistoryScope::Rate(currency), from, today);
        }
        ValuationAction::EditPrice { .. }
        | ValuationAction::BindListing {}
        | ValuationAction::RefreshPrices {}
        | ValuationAction::ChartMode { .. }
        | ValuationAction::EditHistoricalRate { .. }
        | ValuationAction::RetryHistoricalRate {} => {
            return Err("A historical rate action requires its selected period.".into());
        }
    }
    Ok(())
}

fn historical_action(
    currency: Currency,
    from: Day,
    to: Day,
    target: &ValuationAction,
) -> Result<(), String> {
    match target {
        ValuationAction::EditHistoricalRate { day } => {
            let date = day.parse::<Day>().map_err(|e| e.to_string())?;
            if date.to_string() != *day || !(from..=to).contains(&date) {
                return Err("Choose a date in the selected period.".into());
            }
            crate::shell::presentation::present(crate::shell::presentation::Task::FxRate {
                currency,
                day: date,
                range: Some((from, to)),
            });
        }
        ValuationAction::RetryHistoricalRate {} => {
            if matches!(
                history::gap_status(currency, from.0, to.0),
                Some(RateStatus::Loading)
            ) {
                return Err("Exchange rate update is already running.".into());
            }
            history::request_gap(currency, from.0, to.0);
        }
        _ => return Err("This action is not available in a historical rate period.".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_finance::{
        account::Account,
        catalog::SecurityBinding,
        holdings::{self, Kind, Quote, Security, Trade},
        journal::{self, Entry, Source},
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    fn freshness() -> impl PartialEq {
        (history::revision(), market::rate_requests_snapshot())
    }

    #[component]
    fn HistoricalProbe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        finance::load().unwrap();
        let today = clock::today();
        let at = |back| today.plus_days(back);
        let rates = [-12, -10, -8, -6, -4, -2].map(|day| FxRate {
            currency: Currency::USD,
            day: at(day).0,
            rate: 7_000_000 + i64::from(day),
            source: "manual".into(),
        });
        finance::store_rates(&rates).unwrap();
        finance::store_rates(&[FxRate {
            currency: Currency::HKD,
            day: at(-30).0,
            rate: 900_000,
            source: "manual".into(),
        }])
        .unwrap();
        market::reload_prices().unwrap();
        let scope = |currency: &str, from: Day, to: Day| navi_extensions::Scope::Feature {
            route: "historical-rate".into(),
            params: [
                ("currency".into(), RouteParam::Text(currency.into())),
                ("from".into(), RouteParam::Text(from.to_string())),
                ("to".into(), RouteParam::Text(to.to_string())),
            ]
            .into(),
        };
        let first = PageRequest {
            offset: 0,
            limit: 2,
        };
        let tail = PageRequest {
            offset: 2,
            limit: 2,
        };
        let read = |from, to, page: &PageRequest| {
            let result = historical(&scope("USD", at(from), at(to)), page).unwrap();
            result.check(&today.to_string()).unwrap();
            result
        };
        let empty = read(-15, -13, &first);
        assert!(empty.opening.is_none() && empty.rates.items.is_empty());
        assert_eq!(empty.next.unwrap().day, at(-12).to_string());
        assert_eq!(
            empty.missing.unwrap(),
            HistoricalRateGap {
                from: at(-15).to_string(),
                to: at(-13).to_string()
            }
        );
        let leading = read(-14, -6, &first);
        assert_eq!(leading.rates.total, 4);
        assert_eq!(leading.rates.items[0].day, at(-6).to_string());
        assert_eq!(leading.missing.unwrap().to, at(-13).to_string());
        assert!(leading.opening.is_none() && leading.next.is_none());
        let older = read(-14, -6, &tail);
        assert_eq!(older.rates.items[1].day, at(-12).to_string());
        let carried = read(-9, -5, &first);
        assert_eq!(carried.opening.unwrap().day, at(-10).to_string());
        assert!(carried.missing.is_none() && carried.next.is_none());
        assert_eq!(read(-8, -6, &first).opening, None);

        // Current observations and another currency's status cannot leak
        // into this historical query. A request ending today tracks the
        // actual provider range, which excludes today's unfinished date.
        let fetch_range = (at(-13).0, at(-1).0);
        market::set_rate_status(Currency::USD, None, RateStatus::Failed(clock::now_ms()));
        market::set_rate_status(Currency::HKD, Some(fetch_range), RateStatus::Loading);
        assert!(read(-3, 0, &first).status.is_none());
        market::set_rate_status(Currency::USD, Some(fetch_range), RateStatus::Ready);
        let freshness_before = freshness();
        let current = read(-3, 0, &first);
        assert_eq!(current.status.unwrap().state, "ready");
        assert_eq!(current.opening.unwrap().day, at(-4).to_string());
        assert!(
            freshness_before == freshness(),
            "queries do not start requests"
        );
        assert!(historical(&scope("USD", at(-1), at(1)), &first).is_err());
        assert!(historical(&scope("CNY", at(-1), today), &first).is_err());
        assert!(
            action(
                &scope("USD", at(-3), today),
                &ValuationAction::EditHistoricalRate {
                    day: at(-4).to_string()
                }
            )
            .is_err()
        );
        text("Historical projection checked")
    }

    #[test]
    fn historical_query_has_exact_pages_provenance_and_normalized_request_status() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<HistoricalProbe>())).unwrap();
        app.wait_for("Historical projection checked").unwrap();
    }

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        finance::load().unwrap();
        let today = clock::today().0;
        let bank = Account::parse("资产/USD:Dollar bank").unwrap();
        let debt = Account::parse("负债/USD:Dollar debt").unwrap();
        for (account, id, minor) in [(&bank, "bank", 1000), (&debt, "debt", -200)] {
            finance::create_account(account.clone()).unwrap();
            finance::save(
                journal::opening(
                    Entry {
                        id: id.into(),
                        at: today.at(9, 0, 0, 0),
                        payee: String::new(),
                        note: String::new(),
                        source: Source::Manual,
                    },
                    account,
                    minor,
                )
                .unwrap(),
            )
            .unwrap();
        }
        let security = Security::new_in("foreign-fund", "Dollar holding", Currency::USD).unwrap();
        let trade = Trade {
            id: "opening".into(),
            security: security.id.clone(),
            at: today.at(10, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 10 * holdings::SCALE,
            price: 2 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        };
        finance::add_trade(Some(&security), &trade).unwrap();
        let page = PageRequest {
            offset: 0,
            limit: 2,
        };
        let old = freshness();
        let failed = clock::now_ms();
        market::set_rate_status(Currency::USD, None, RateStatus::Failed(failed));
        assert!(old != freshness());
        let missing = rates("USD", HoldingPeriod::Month, &page, &page).unwrap();
        missing.check(&today.to_string()).unwrap();
        assert!(missing.current.iter().all(|row| row.rate.is_none()));
        let usd = missing
            .current
            .iter()
            .find(|row| row.currency == "USD")
            .unwrap();
        assert_eq!(usd.status.as_ref().unwrap().state, "failed");
        assert_eq!(
            usd.status.as_ref().unwrap().failed_at.as_deref(),
            Some(
                Timestamp::from_millisecond(failed)
                    .unwrap()
                    .to_string()
                    .as_str()
            )
        );
        assert!(missing.rates.items.is_empty());
        let affected = missing.affected.unwrap();
        assert_eq!(affected.total, 3);
        assert_eq!(
            affected
                .items
                .iter()
                .map(|row| row.kind.as_str())
                .collect::<Vec<_>>(),
            ["cash", "debt"]
        );
        let tail = rates(
            "USD",
            HoldingPeriod::Month,
            &page,
            &PageRequest {
                offset: 2,
                limit: 2,
            },
        )
        .unwrap()
        .affected
        .unwrap();
        assert_eq!(tail.items[0].name, "Dollar holding");
        let saved = (0..100)
            .map(|back| FxRate {
                currency: Currency::HKD,
                day: today.checked_sub(jiff::Span::new().days(back)).unwrap(),
                rate: 900_000 + back,
                source: "manual".into(),
            })
            .collect::<Vec<_>>();
        let before_commit = freshness();
        finance::store_rates(&saved).unwrap();
        assert!(before_commit != freshness());
        market::reload_prices().unwrap();
        let hkd = rates("HKD", HoldingPeriod::All, &page, &page).unwrap();
        hkd.check(&today.to_string()).unwrap();
        assert_eq!(hkd.rates.total, 100);
        assert_eq!(hkd.trend.len(), 90);
        assert_eq!(
            hkd.trend.first().unwrap().day,
            saved.last().unwrap().day.to_string()
        );
        assert_eq!(hkd.trend.last().unwrap(), &hkd.rates.items[0]);
        let status_from = today.checked_sub(jiff::Span::new().days(89)).unwrap();
        market::set_rate_status(
            Currency::HKD,
            Some((status_from, today.yesterday().unwrap())),
            RateStatus::Loading,
        );
        let quarter = rates("HKD", HoldingPeriod::Quarter, &page, &page).unwrap();
        assert_eq!(quarter.history_status.unwrap().state, "loading");
        finance::store_rates(&[FxRate {
            currency: Currency::USD,
            day: today,
            rate: 7_000_000,
            source: "manual".into(),
        }])
        .unwrap();
        market::reload_prices().unwrap();
        let known = rates("USD", HoldingPeriod::Month, &page, &page).unwrap();
        known.check(&today.to_string()).unwrap();
        assert_eq!(known.affected.unwrap().total, 0);
        assert_eq!(known.rates.items[0].rate_scaled, "7000000");
        let binding = SecurityBinding {
            security: security.id.clone(),
            market: "us_stock".into(),
            symbol: "AAPL".into(),
            currency: "USD".into(),
        };
        crate::features::finance::catalog::bind(&binding).unwrap();
        let bar_day = today.checked_sub(jiff::Span::new().days(10)).unwrap();
        let fetched: Timestamp = format!("{today}T00:00:00.001Z").parse().unwrap();
        let row = DailyBar {
            market: binding.market.clone(),
            symbol: "AAPL.US".into(),
            currency: "USD".into(),
            provider: "tencent".into(),
            day: bar_day,
            open: 3_000_000,
            high: 4_000_000,
            low: 2_500_000,
            close: 3_500_000,
            volume: Some(123),
            fetched_at: fetched,
        };
        crate::infrastructure::database::with(|db| {
            navi_finance::history::save_bars(db, &binding, &[row], fetched)
        })
        .unwrap()
        .unwrap();
        market::reload_prices().unwrap();
        let closes = closes(Some(&security.id), &page).unwrap();
        closes.check().unwrap();
        assert_eq!(closes.page.total, 1);
        let group = &closes.page.items[0];
        assert_eq!(group.key.symbol, "AAPL.US");
        assert_eq!(group.latest.volume.as_deref(), Some("123"));
        let versions = versions(Some(&security.id), &group.key, &page).unwrap();
        versions.check().unwrap();
        assert_eq!(versions.page.items, std::slice::from_ref(&group.latest));
        finance::set_quote(&Quote {
            security: security.id.clone(),
            day: today,
            price: 4_000_000,
        })
        .unwrap();
        let audit = changes(Some(&security.id), &page).unwrap();
        audit.check().unwrap();
        assert_eq!(audit.page.total, 1);
        assert_eq!(audit.page.items[0].name, "Dollar holding");
        assert_eq!(audit.page.items[0].source.as_deref(), Some("manual"));
        let global = changes(None, &page).unwrap();
        global.check().unwrap();
        assert_eq!(global.page.total, 102);
        assert_eq!(global.page.items[1].kind, "rate");
        text("Valuation projection checked")
    }

    #[test]
    fn valuation_reads_saved_rates_status_affected_objects_and_exact_archive_pages() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Valuation projection checked").unwrap();
    }
}
