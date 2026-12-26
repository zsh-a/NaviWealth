//! One live native security identity, including closed positions. Price windows
//! contain only saved observations, never interpolated values or query-triggered
//! network work. Trade pages remain independent of the chart's date window.
use super::portfolio::period_window;
use std::{collections::BTreeMap, sync::Arc};

use crate::{
    features::finance::{
        history, ledger as finance,
        market::{PriceSource, PriceSources},
        portfolio::holding as detail_data,
    },
    infrastructure::clock,
    shell::nav::HoldingTask,
};
use jiff::civil::Date;
use navi_extensions::{
    HoldingAction, HoldingDetailResult, HoldingMark, HoldingPeriod, HoldingPricePoint,
    HoldingQuoteObservation, HoldingTrade, MAX_HOLDING_MARKS, Page, PageRequest, RecordTrade,
};
use navi_finance::{
    currency::{Currency, FxRate, Reporting},
    holdings::{Book, Kind, Position, Quote, Security},
};

fn resolve<'a>(book: &'a Book, id: &str) -> Result<&'a Security, String> {
    book.securities
        .iter()
        .find(|security| security.id == id)
        .ok_or_else(|| "This holding is no longer available.".into())
}

fn price_point(quote: &Quote, source: Option<&PriceSource>) -> HoldingPricePoint {
    HoldingPricePoint {
        day: quote.day.to_string(),
        price_scaled: quote.price.to_string(),
        source: source.map(PriceSource::provider),
    }
}

fn trade_row(trade: &navi_finance::holdings::Trade) -> Result<HoldingTrade, String> {
    let settlement = trade
        .kind
        .settlement(trade.quantity, trade.price, trade.amount, trade.fee)
        .map_err(|error| error.to_string())?;
    let settlement = if trade.kind == Kind::Buy {
        -settlement
    } else {
        settlement
    };
    Ok(HoldingTrade {
        id: trade.id.clone(),
        day: trade.at.date().to_string(),
        time: format!(
            "{:02}:{:02}:{:02}",
            trade.at.hour(),
            trade.at.minute(),
            trade.at.second()
        ),
        kind: trade.kind.code().into(),
        quantity_scaled: trade.quantity.to_string(),
        price_scaled: trade.price.to_string(),
        amount_minor: trade.amount.to_string(),
        fee_minor: trade.fee.to_string(),
        settlement_minor: settlement.to_string(),
        cash_account: trade.cash.as_ref().map(ToString::to_string),
    })
}

struct HoldingInputs {
    unit: Currency,
    day: Date,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
}

impl HoldingInputs {
    fn capture(unit: Currency) -> Self {
        Self {
            unit,
            day: clock::today().0,
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
        }
    }
}

struct PreparedHolding {
    metrics: navi_extensions::PortfolioMetrics,
    day: Date,
    rates: Arc<Vec<FxRate>>,
    security: Security,
    position: Position,
    from: Date,
    marks: Vec<HoldingMark>,
    trend: Vec<Quote>,
    prices: Page<Quote>,
    trades: Page<HoldingTrade>,
}

fn prepare(
    data: HoldingInputs,
    id: &str,
    period: HoldingPeriod,
    trade_page: &PageRequest,
    price_page: &PageRequest,
) -> Result<PreparedHolding, String> {
    let HoldingInputs {
        day,
        book,
        rates,
        unit,
    } = data;
    let security = resolve(&book, id)?;
    let position = book
        .position(security, day)
        .map_err(|err| err.to_string())?;
    let dated = book.dated_prices(security, day);
    let from =
        period_window(period).start(day, dated.first_key_value().map_or(day, |(&day, _)| day));
    let points = dated
        .range(from..=day)
        .map(|(&day, &price)| Quote {
            security: id.into(),
            day,
            price,
        })
        .collect::<Vec<_>>();
    // Quotations do not require provenance until the selected page/90-point
    // chart is known. Keep SQLite work bounded on the native owner thread.
    let prices = super::portfolio::page(price_page, points.iter().rev().collect(), Clone::clone)?;
    let values: Vec<_> = points.iter().map(|q| (q.day, q.price)).collect();
    let trend: Vec<_> = super::prices::indices(&values, 0)
        .into_iter()
        .map(|index| points[index].clone())
        .collect();
    let ordered = detail_data::trades(&book, id, day);
    let mut marks: Vec<HoldingMark> = Vec::new();
    for trade in &ordered {
        let mark = HoldingMark {
            day: trade.at.date().to_string(),
            kind: trade.kind.code().into(),
        };
        if marks
            .iter()
            .rev()
            .take_while(|m| m.day == mark.day)
            .any(|m| *m == mark)
        {
            continue;
        }
        if marks.len() == MAX_HOLDING_MARKS {
            break;
        }
        marks.push(mark);
    }
    let trades = super::portfolio::page(trade_page, ordered, trade_row)?;
    let trades = Page {
        offset: trades.offset,
        limit: trades.limit,
        total: trades.total,
        items: trades.items.into_iter().collect::<Result<Vec<_>, _>>()?,
    };
    let returns = navi_finance::performance::position_return(
        &book,
        security,
        &position,
        day,
        Reporting {
            unit,
            rates: &rates,
        },
    );
    Ok(PreparedHolding {
        metrics: super::portfolio::metrics(unit, &position, returns, None),
        day,
        rates,
        security: security.clone(),
        position,
        from,
        trend,
        marks,
        prices,
        trades,
    })
}

#[cfg(test)]
pub(super) fn query(
    id: &str,
    period: HoldingPeriod,
    trades: &PageRequest,
    prices: &PageRequest,
) -> Result<HoldingDetailResult, String> {
    project(
        prepare(
            HoldingInputs::capture(Currency::CNY),
            id,
            period,
            trades,
            prices,
        )?,
        period,
    )
}

pub(super) async fn native_query(
    id: &str,
    period: HoldingPeriod,
    trades: &PageRequest,
    prices: &PageRequest,
    unit: Currency,
) -> Result<HoldingDetailResult, String> {
    let data = HoldingInputs::capture(unit);
    let (id, trades, prices) = (id.to_owned(), *trades, *prices);
    let prepared =
        nsh_core::prelude::blocking(move || prepare(data, &id, period, &trades, &prices))
            .await
            .map_err(|error| error.to_string())??;
    project(prepared, period)
}

fn project(
    prepared: PreparedHolding,
    period: HoldingPeriod,
) -> Result<HoldingDetailResult, String> {
    let PreparedHolding {
        metrics,
        day,
        rates,
        security,
        position,
        from,
        trend,
        marks,
        prices,
        trades,
    } = prepared;
    let sources = PriceSources::current();
    let source = position
        .quote
        .as_ref()
        .and_then(|quote| sources.source(quote));
    let quote_observation = position.quote.as_ref().map(|quote| {
        let (observed_at, previous_close) = match &source {
            Some(PriceSource::Sampled {
                observed_at,
                previous_close,
            }) => (Some(observed_at.to_string()), *previous_close),
            _ => (None, false),
        };
        HoldingQuoteObservation {
            observed_at,
            previous_close,
            earlier: sources.is_earlier(quote, security.currency()),
        }
    });
    let mut resolved = BTreeMap::<Date, HoldingPricePoint>::new();
    let mut project = |quote: &Quote| {
        resolved
            .entry(quote.day)
            .or_insert_with(|| price_point(quote, sources.source(quote).as_ref()))
            .clone()
    };
    let prices = Page {
        offset: prices.offset,
        limit: prices.limit,
        total: prices.total,
        items: prices.items.iter().map(&mut project).collect(),
    };
    let trend = trend.iter().map(&mut project).collect();
    Ok(HoldingDetailResult {
        day: day.to_string(),
        holding: navi_extensions::PortfolioHolding {
            metrics: Some(metrics),
            ..super::portfolio::holding_row(&security, &position, &sources, &rates, day)
        },
        average_price_scaled: position.average().map(|value| value.to_string()),
        realized_minor: position.realized.to_string(),
        dividends_minor: position.dividends.to_string(),
        closed_at: position.closed_at.map(|date| date.to_string()),
        realized_total_minor: detail_data::realized_total(&position).to_string(),
        quote_observation,
        period,
        from: from.to_string(),
        to: day.to_string(),
        prices,
        marks,
        trend,
        trades,
    })
}

pub(crate) fn action(id: &str, action: &HoldingAction) -> Result<(), String> {
    let day = clock::today().0;
    let book = finance::holdings_snapshot();
    let security = resolve(&book, id)?;
    let task = |task| {
        crate::shell::presentation::present(crate::shell::presentation::Task::Holding {
            id: id.to_owned(),
            task,
        })
    };
    match action {
        HoldingAction::Record { kind } => crate::shell::actions::Open::Trade(
            security.id.clone(),
            match kind {
                RecordTrade::Buy => Kind::Buy,
                RecordTrade::Sell => Kind::Sell,
            },
        )
        .present(),
        HoldingAction::ShareChange {} => {
            if !book.position(security, day).is_ok_and(|p| p.quantity > 0) {
                return Err("No held shares to adjust".into());
            }
            crate::shell::actions::Open::Trade(
                security.id.clone(),
                navi_finance::holdings::ShareChange::Split.into(),
            )
            .present();
        }
        HoldingAction::Alert {} => crate::features::reminders::ui::holding(security),
        HoldingAction::Journal {} => crate::features::finance::ui::investments::journal(id),
        HoldingAction::EditHolding {} => task(HoldingTask::EditHolding),
        HoldingAction::UpdatePrice { day: chosen } => {
            let chosen = chosen.parse().map_err(|_| "Choose a valid price date.")?;
            if chosen > clock::today() {
                return Err("Select a past or current date.".into());
            }
            task(HoldingTask::UpdatePrice { day: chosen });
        }
        HoldingAction::BindListing {} => task(HoldingTask::BindListing),
        HoldingAction::ChartMode { mode } => super::prices::remember(*mode)?,
        HoldingAction::OpenTrade {
            id: trade,
            day: expected_day,
        } => {
            if !book.trades.iter().any(|row| {
                row.security == id
                    && row.id == *trade
                    && row.at.date() <= day
                    && row.at.date().to_string() == *expected_day
            }) {
                return Err("This trade is no longer part of the holding.".into());
            }
            task(HoldingTask::OpenTrade {
                trade: trade.clone(),
            });
        }
        HoldingAction::RefreshPrices { period } => {
            if !crate::features::finance::catalog::bindings()
                .iter()
                .any(|binding| binding.security == id)
            {
                return Err("Link a market listing first.".into());
            }
            let from = detail_data::backfill_start(&book, id, period_window(*period), day)
                .ok_or("This period has no historical refresh.")?;
            history::request_range(history::HistoryScope::Security(id.to_owned()), from, day);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::finance::portfolio::window::Window;
    use navi_finance::{
        account::Account,
        holdings::{self, Trade},
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        finance::load().unwrap();
        let day = clock::today().0;
        let first = day.checked_sub(jiff::Span::new().days(110)).unwrap();
        let cash = Account::parse("资产:Broker cash").unwrap();
        finance::create_account(cash.clone()).unwrap();
        let security = Security::new("priced", "Quoted holding").unwrap();
        let closed = Security::new("closed", "Closed, no quote").unwrap();
        let at_cost = Security::new("at-cost", "No quote").unwrap();
        let opening = |sec: &Security| Trade {
            id: format!("{}-opening", sec.id),
            security: sec.id.clone(),
            at: first.at(9, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 10 * holdings::SCALE,
            price: 2 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        };
        for sec in [&security, &closed, &at_cost] {
            finance::add_trade(Some(sec), &opening(sec)).unwrap();
        }
        let sell = Trade {
            id: "partial-sale".into(),
            security: security.id.clone(),
            at: day.yesterday().unwrap().at(12, 30, 15, 0),
            kind: Kind::Sell,
            quantity: 4 * holdings::SCALE,
            price: 3 * holdings::SCALE,
            amount: 0,
            fee: 100,
            cash: Some(cash.clone()),
        };
        finance::add_trade(None, &sell).unwrap();
        let dividend = Trade {
            id: "dividend".into(),
            security: security.id.clone(),
            at: day.at(10, 0, 0, 0),
            kind: Kind::Dividend,
            quantity: 0,
            price: 0,
            amount: 400,
            fee: 10,
            cash: Some(cash.clone()),
        };
        finance::add_trade(None, &dividend).unwrap();
        let close = Trade {
            id: "close".into(),
            security: closed.id.clone(),
            quantity: 10 * holdings::SCALE,
            fee: 0,
            ..sell.clone()
        };
        finance::add_trade(None, &close).unwrap();
        for back in 0..100 {
            finance::set_quote(&Quote {
                security: security.id.clone(),
                day: day.checked_sub(jiff::Span::new().days(back)).unwrap(),
                price: 4 * holdings::SCALE + back * 1000,
            })
            .unwrap();
        }
        let page = PageRequest {
            offset: 0,
            limit: 2,
        };
        let detail = query(&security.id, HoldingPeriod::All, &page, &page).unwrap();
        detail.check(&day.to_string()).unwrap();
        assert_eq!(
            detail.holding.quantity_scaled,
            (6 * holdings::SCALE).to_string()
        );
        assert_eq!(detail.holding.cost_minor, "1200");
        assert_eq!(detail.holding.value_minor, "2400");
        assert_eq!(detail.realized_minor, "300");
        assert_eq!(detail.dividends_minor, "390");
        assert_eq!(detail.realized_total_minor, "690");
        assert_eq!(detail.holding.unrealized_tenths.as_deref(), Some("1000"));
        assert_eq!(detail.holding.quote_source.as_deref(), Some("manual"));
        assert!(
            detail
                .quote_observation
                .as_ref()
                .unwrap()
                .observed_at
                .is_none()
        );
        assert_eq!(detail.prices.total, 100);
        assert_eq!(detail.prices.items[0].day, day.to_string());
        assert_eq!(detail.trend.len(), 90);
        assert_eq!(
            detail.trend.first().unwrap().day,
            day.checked_sub(jiff::Span::new().days(99))
                .unwrap()
                .to_string()
        );
        assert_eq!(detail.trend.last().unwrap(), &detail.prices.items[0]);
        assert_eq!(detail.trades.total, 3);
        assert_eq!(detail.trades.items[0].kind, "dividend");
        assert_eq!(
            detail
                .marks
                .iter()
                .map(|mark| mark.kind.as_str())
                .collect::<Vec<_>>(),
            ["dividend", "sell", "opening"]
        );
        assert_eq!(detail.trades.items[0].amount_minor, "400");
        assert_eq!(detail.trades.items[0].settlement_minor, "390");
        assert_eq!(detail.trades.items[1].settlement_minor, "1100");
        assert_eq!(
            detail.trades.items[0].cash_account.as_deref(),
            Some(cash.as_str())
        );
        assert_eq!(detail.trades.items[1].time, "12:30:15");
        let subset = query(
            &security.id,
            HoldingPeriod::Week,
            &PageRequest {
                offset: 2,
                limit: 1,
            },
            &PageRequest {
                offset: 6,
                limit: 1,
            },
        )
        .unwrap();
        subset.check(&day.to_string()).unwrap();
        assert_eq!(subset.prices.total, 8);
        assert_eq!(subset.trend.len(), 8);
        assert_eq!(subset.trades.total, 3);
        assert_eq!(subset.trades.items[0].kind, "opening");
        assert_eq!(subset.trades.items[0].settlement_minor, "2000");
        let done = query(&closed.id, HoldingPeriod::Month, &page, &page).unwrap();
        done.check(&day.to_string()).unwrap();
        assert_eq!(done.holding.quantity_scaled, "0");
        assert_eq!(done.holding.value_minor, "0");
        assert_eq!(done.holding.basis, "cost");
        assert!(done.holding.unrealized_minor.is_none());
        assert!(done.closed_at.is_some());
        assert!(done.quote_observation.is_none());
        let tomorrow = clock::today().plus_days(1).to_string();
        for (id, day) in [(&*closed.id, &*tomorrow), ("missing", "2026-01-02")] {
            let target = HoldingAction::UpdatePrice { day: day.into() };
            assert!(action(id, &target).is_err());
        }
        let unknown = query(&at_cost.id, HoldingPeriod::All, &page, &page).unwrap();
        unknown.check(&day.to_string()).unwrap();
        assert_eq!(unknown.holding.basis, "cost");
        assert_eq!(unknown.holding.cost_minor, unknown.holding.value_minor);
        assert!(unknown.trend.is_empty());
        assert_eq!(unknown.from, day.to_string());
        assert!(
            action(
                &at_cost.id,
                &HoldingAction::RefreshPrices {
                    period: HoldingPeriod::Quarter
                }
            )
            .is_err()
        );
        assert!(
            action(
                &closed.id,
                &HoldingAction::OpenTrade {
                    id: sell.id,
                    day: sell.at.date().to_string()
                }
            )
            .is_err()
        );
        text("Holding projection checked")
    }

    #[test]
    fn live_holding_projection_keeps_native_returns_quotes_and_independent_pages() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Holding projection checked").unwrap();
    }

    #[test]
    fn sampling_retains_exact_endpoints_and_native_windows() {
        let data = vec![(Date::MIN, 1); 1000];
        let indices = super::super::prices::indices(&data, 0);
        assert_eq!(indices.len(), 90);
        assert_eq!(indices.first(), Some(&0));
        assert_eq!(indices.last(), Some(&999));
        assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(super::super::prices::indices(&[], 0).is_empty());
        let day = jiff::civil::date(2026, 12, 6);
        assert_eq!(
            period_window(HoldingPeriod::YearToDate).start(day, day),
            jiff::civil::date(2025, 12, 31)
        );
        assert!(
            detail_data::backfill_start(&Book::default(), "missing", Window::Week, day).is_none()
        );
        let position = holdings::Position {
            quantity: 1,
            cost: 1,
            value: Some(i64::MAX),
            realized: i64::MAX,
            dividends: i64::MAX,
            ..Default::default()
        };
        assert_eq!(
            detail_data::realized_total(&position),
            i128::from(i64::MAX) * 2
        );
        assert_eq!(
            detail_data::unrealized_tenths(&position),
            Some(i128::from(i64::MAX - 1) * 1000)
        );
    }
}
