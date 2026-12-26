//! Securities only. A purchase contributes cash at the start of its day;
//! proceeds and dividends leave at the close. No fallback to book cost.
use crate::{
    currency::{FxRate, Reporting},
    holdings::{Book, Kind, Position, Security},
};
use jiff::civil::Date;
use std::collections::BTreeMap;

const ONE: i128 = 1_000_000_000_000;
/// Display name, exact value and stable security identity.
pub type SecurityMetric = (String, String, String);
pub type DailyProfit = (String, String, Vec<SecurityMetric>);

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Performance {
    pub net_flow_minor: String,
    pub profit_minor: String,
    pub twr_tenths: String,
    pub drawdown_tenths: String,
    pub xirr_tenths: Option<String>,
    /// Ranked by absolute reporting-currency impact, including closed positions.
    pub contributors: Vec<SecurityMetric>,
    /// Period-end market values, not cost. Weights use the full closing value.
    pub closing_minor: String,
    pub largest: Vec<SecurityMetric>,
    #[serde(skip)]
    pub daily: Vec<DailyProfit>,
    pub comparisons: Vec<SecurityMetric>,
    /// Columns: date, portfolio TWR and each benchmark in comparisons order.
    #[serde(skip)]
    pub series: Vec<(String, Vec<String>)>,
}

/// Converted gains for one security. Cash settlements are already net of fees.
/// The FX term reconciles lifetime gain to the native gain at today's rate;
/// a missing historical rate never substitutes today's rate.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PositionReturn {
    pub value: Option<i64>,
    pub unrealized: Option<i64>,
    pub daily: Option<i64>,
    pub lifetime: Option<i64>,
    pub exchange: Option<i64>,
    pub fees_native: Option<i64>,
}

pub fn position_return(
    book: &Book,
    security: &Security,
    position: &Position,
    day: Date,
    report: Reporting<'_>,
) -> PositionReturn {
    let currency = security.currency();
    let convert = |amount: i64, at: Date| {
        if amount == 0 {
            return Some(0);
        }
        report.rate(currency, at).ok()?.convert(amount).ok()
    };
    let closing = position.value.and_then(|v| convert(v, day)).map(i128::from);
    let mut lifetime = closing;
    let mut daily = closing;
    let mut fees = 0_i128;
    let mut updated = position
        .quote
        .as_ref()
        .is_some_and(|quote| quote.day == day)
        || (currency != report.unit
            && report.rates.iter().any(|fx| {
                fx.day == day && (fx.currency == currency || fx.currency == report.unit)
            }));
    for trade in book
        .trades
        .iter()
        .filter(|t| t.security == security.id && t.at.date() <= day)
    {
        if trade.kind.changes_shares() {
            updated |= trade.at.date() == day;
            continue;
        }
        fees += i128::from(trade.fee);
        let flow = trade
            .kind
            .settlement(trade.quantity, trade.price, trade.amount, trade.fee)
            .ok()
            .and_then(|value| convert(value, trade.at.date()))
            .map(|amount| {
                if matches!(trade.kind, Kind::Opening | Kind::Buy) {
                    -i128::from(amount)
                } else {
                    i128::from(amount)
                }
            });
        lifetime = lifetime.zip(flow).map(|(total, amount)| total + amount);
        if trade.at.date() == day {
            updated = true;
            daily = daily.zip(flow).map(|(total, amount)| total + amount);
        }
    }
    let daily = daily.filter(|_| updated).and_then(|net| {
        let prior = day.yesterday().ok()?;
        let start = book.position(security, prior).ok()?.value?;
        i64::try_from(net - i128::from(convert(start, prior)?)).ok()
    });
    let lifetime = lifetime.and_then(|v| i64::try_from(v).ok());
    let exchange = lifetime.and_then(|profit| {
        let native = i128::from(position.unrealized()?)
            + i128::from(position.realized)
            + i128::from(position.dividends);
        profit.checked_sub(convert(i64::try_from(native).ok()?, day)?)
    });
    PositionReturn {
        value: convert(position.value.unwrap_or(position.cost), day),
        unrealized: position.unrealized().and_then(|v| convert(v, day)),
        daily,
        lifetime,
        exchange,
        fees_native: i64::try_from(fees).ok(),
    }
}

fn tenths(value: i128) -> Option<String> {
    let scaled = value.checked_mul(1000)?;
    Some(
        i64::try_from((scaled + scaled.signum() * ONE / 2) / ONE)
            .ok()?
            .to_string(),
    )
}
fn compound(mut factor: i128, mut days: i32) -> Option<i128> {
    let mut value = ONE;
    while days > 0 {
        if days % 2 == 1 {
            value = value.checked_mul(factor)? / ONE;
        }
        days /= 2;
        if days > 0 {
            factor = factor.checked_mul(factor)? / ONE;
        }
    }
    Some(value)
}
// Conventional cash flows only: avoid reporting one arbitrary root for
// alternating deposits and withdrawals. Annualize the actual civil-day gaps.
fn xirr(flows: &BTreeMap<Date, i128>, end: Date) -> Option<String> {
    let mut positive = false;
    if *flows.first_key_value()?.1 >= 0 {
        return None;
    }
    let mut powers = vec![];
    for (&day, &amount) in flows {
        if positive && amount < 0 {
            return None;
        }
        positive |= amount > 0;
        powers.push((day.until(end).ok()?.get_days(), amount));
    }
    if !positive {
        return None;
    }
    let balance = |factor| {
        powers.iter().try_fold(0i128, |total, (days, amount)| {
            total.checked_add(amount.checked_mul(compound(factor, *days)?)?)
        })
    };
    let mut low = 0;
    let mut high = ONE;
    while balance(high)? > 0 {
        // A still larger daily factor cannot give a representable annual return.
        compound(high, 365)?;
        high = high.checked_add(ONE / 100)?;
    }
    while high - low > 1 {
        let mid = (low + high) / 2;
        if balance(mid)? > 0 {
            low = mid
        } else {
            high = mid
        }
    }
    tenths(compound(high, 365)? - ONE)
}
pub fn calculate(book: &Book, rates: &[FxRate], start: Date, end: Date) -> Option<Performance> {
    calculate_in(book, Reporting::cny(rates), start, end)
}
pub fn calculate_in(
    book: &Book,
    report: Reporting<'_>,
    start: Date,
    end: Date,
) -> Option<Performance> {
    if end <= start {
        return None;
    }
    let mut days = BTreeMap::<Date, (i128, i128, i128)>::new();
    days.entry(start).or_default();
    days.entry(end).or_default();
    for q in &book.quotes {
        if q.day > start && q.day <= end {
            days.entry(q.day).or_default();
        }
    }
    for rate in report.rates {
        if rate.day > start && rate.day <= end {
            days.entry(rate.day).or_default();
        }
    }
    for t in &book.trades {
        if t.at.date() > start && t.at.date() <= end {
            days.entry(t.at.date()).or_default();
        }
    }
    // Bound the plot, not the return calculation. Always retain both closes.
    let stride = (days.len() - 1).div_ceil(59);
    let mut samples = days
        .keys()
        .enumerate()
        .filter(|(i, d)| i % stride == 0 || **d == end)
        .map(|(_, d)| (*d, Vec::<String>::new()))
        .collect::<BTreeMap<_, _>>();
    samples.get_mut(&start)?.insert(0, "0".into());
    // Only the last 62 days need per-day leaders. Keep the
    // complete interval for the aggregate ranking and the return calculation.
    let earliest = end
        .checked_sub(jiff::Span::new().days(61))
        .unwrap_or(Date::MIN);
    let mut calendar = BTreeMap::<Date, Vec<(&Security, i128)>>::new();
    let mut invested_ids = std::collections::BTreeSet::new();
    let mut contributors = Vec::new();
    let mut largest = Vec::new();
    let ranked = |mut values: Vec<(&Security, i128)>, limit| -> Option<Vec<SecurityMetric>> {
        values.sort_by_key(|(_, value)| std::cmp::Reverse(value.unsigned_abs()));
        values
            .into_iter()
            .take(limit)
            .map(|(s, amount)| {
                Some((
                    s.name.clone(),
                    i64::try_from(amount).ok()?.to_string(),
                    s.id.clone(),
                ))
            })
            .collect()
    };
    for security in &book.securities {
        let mut trades = book
            .trades
            .iter()
            .filter(|t| t.security == security.id && t.at.date() <= end)
            .collect::<Vec<_>>();
        if trades.is_empty() {
            continue;
        }
        trades.sort_by_key(|t| t.at);
        let mut trades = trades.into_iter().peekable();
        let mut series = book.series(security);
        let mut prior = 0;
        let mut impact = 0;
        for (&day, (value, inflow, outflow)) in &mut days {
            let mut net_buy = 0;
            let mut traded = false;
            let convert = |amount| {
                report
                    .rate(security.currency(), day)
                    .ok()?
                    .convert(amount)
                    .ok()
                    .map(i128::from)
            };
            while let Some(t) = trades.next_if(|t| t.at.date() <= day) {
                let buy = matches!(t.kind, Kind::Opening | Kind::Buy);
                if t.kind.changes_shares() {
                    traded = true;
                    continue;
                }
                if day > start {
                    let settlement = convert(
                        t.kind
                            .settlement(t.quantity, t.price, t.amount, t.fee)
                            .ok()?,
                    )?;
                    traded = true;
                    net_buy += if buy { settlement } else { -settlement };
                    if buy {
                        *inflow += settlement;
                    } else {
                        *outflow += settlement;
                    }
                }
            }
            let (native, _) = series.on(day).ok()?;
            let position = series.position();
            let close = if position.quantity > 0 {
                invested_ids.insert(&security.id);
                convert(native?)?
            } else {
                0
            };
            *value += close;
            if day > start {
                let pnl = close - prior - net_buy;
                impact += pnl;
                if day >= earliest
                    && (traded
                        || (position.quantity > 0
                            && (position.quote.as_ref().is_some_and(|q| q.day == day)
                                || (security.currency() != report.unit
                                    && report.rates.iter().any(|fx| {
                                        (fx.currency == security.currency()
                                            || fx.currency == report.unit)
                                            && fx.day == day
                                            && fx.rate > 0
                                    })))))
                {
                    let leaders = calendar.entry(day).or_default();
                    if pnl != 0 {
                        leaders.push((security, pnl));
                    }
                }
            }
            prior = close;
        }
        if impact != 0 {
            contributors.push((security, impact));
        }
        if prior > 0 {
            largest.push((security, prior));
        }
    }
    let opening = days[&start].0;
    let mut flows = BTreeMap::from([(start, -opening)]);
    let (mut previous, mut net) = (opening, 0);
    let (mut index, mut peak, mut drawdown) = (ONE, ONE, 0);
    let mut invested = false;
    let mut daily = Vec::new();
    for (day, (value, bought, paid)) in days.into_iter().skip(1) {
        let base = previous + bought;
        if let Some(leaders) = calendar.remove(&day) {
            daily.push((
                day.to_string(),
                i64::try_from(value + paid - base).ok()?.to_string(),
                ranked(leaders, 3)?,
            ));
        }
        if base > 0 {
            invested = true;
            index = index.checked_mul(value + paid)? / base;
            peak = peak.max(index);
            drawdown = drawdown.max((peak - index).checked_mul(ONE)? / peak);
        }
        if let Some(row) = samples.get_mut(&day) {
            row.insert(0, tenths(index - ONE)?);
        }
        if paid != bought {
            flows.insert(day, paid - bought);
        }
        net += bought - paid;
        previous = value;
    }
    if !invested {
        return None;
    }
    *flows.entry(end).or_default() += previous;
    flows.retain(|_, amount| *amount != 0);
    // Prefer an independent local series. A single position compared with
    // itself adds no information; an identical path needn't be drawn twice.
    let mut candidates = book.securities.iter().collect::<Vec<_>>();
    candidates.sort_by_key(|s| invested_ids.contains(&s.id));
    let mut comparisons = Vec::new();
    for security in candidates {
        if comparisons.len() == 12 {
            break;
        }
        // A raw price benchmark straddling a share change is not comparable.
        if book.trades.iter().any(|t| {
            t.security == security.id
                && t.kind.changes_shares()
                && t.at.date() > start
                && t.at.date() <= end
        }) {
            continue;
        }
        let prices = book.dated_prices(security, end);
        if prices.last_key_value().is_none_or(|(day, _)| *day <= start) {
            continue;
        }
        let price = |day| {
            let p = *prices.range(..=day).next_back()?.1;
            let fx = report.rate(security.currency(), day).ok()?;
            Some(i128::from(fx.convert(p).ok()?))
        };
        let Some(base) = price(start) else {
            continue;
        };
        let Some(values) = samples
            .keys()
            .map(|&day| tenths(price(day)?.checked_mul(ONE)?.checked_div(base)? - ONE))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if invested_ids.len() == 1
            && invested_ids.contains(&security.id)
            && samples
                .values()
                .zip(&values)
                .all(|(row, v)| row.first() == Some(v))
        {
            continue;
        }
        comparisons.push((
            security.name.clone(),
            values.last()?.clone(),
            security.id.clone(),
        ));
        for (row, v) in samples.values_mut().zip(values) {
            row.push(v);
        }
    }
    Some(Performance {
        contributors: ranked(contributors, 12)?,
        closing_minor: i64::try_from(previous).ok()?.to_string(),
        largest: ranked(largest, 3)?,
        daily,
        net_flow_minor: i64::try_from(net).ok()?.to_string(),
        profit_minor: i64::try_from(previous - opening - net).ok()?.to_string(),
        twr_tenths: tenths(index - ONE)?,
        drawdown_tenths: tenths(-drawdown)?,
        xirr_tenths: xirr(&flows, end),
        comparisons,
        series: samples
            .into_iter()
            .map(|(day, values)| (day.to_string(), values))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holdings::{Quote, SCALE, Security, Trade};
    use jiff::civil::date;

    #[test]
    fn daily_impact_includes_fx_and_sale_fees_but_not_withdrawn_principal() {
        use crate::currency::Currency;
        let start = date(2026, 1, 1);
        let end = date(2026, 1, 2);
        let cash = crate::account::Account::parse("资产:Cash").unwrap();
        let mut book = Book {
            securities: vec![
                Security::new("a", "Sold").unwrap(),
                Security::new_in("b", "Held", Currency::USD).unwrap(),
            ],
            trades: vec![],
            quotes: vec![],
        };
        for id in ["a", "b"] {
            book.quotes.push(Quote {
                security: id.into(),
                day: start,
                price: 100 * SCALE,
            });
            book.trades.push(Trade {
                id: id.into(),
                security: id.into(),
                at: start.at(10, 0, 0, 0),
                kind: Kind::Opening,
                quantity: SCALE,
                price: 100 * SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            });
        }
        book.trades.push(Trade {
            id: "sale".into(),
            security: "a".into(),
            at: end.at(10, 0, 0, 0),
            kind: Kind::Sell,
            quantity: SCALE,
            price: 95 * SCALE,
            amount: 0,
            fee: 100,
            cash: Some(cash),
        });
        let rates = [(start, 7_000_000), (end, 7_100_000)].map(|(day, rate)| FxRate {
            currency: Currency::USD,
            day,
            rate,
            source: "manual".into(),
        });
        let p = calculate(&book, &rates, start, end).unwrap();
        let dollar = calculate_in(
            &book,
            Reporting {
                unit: Currency::USD,
                rates: &rates,
            },
            start,
            end,
        )
        .unwrap();
        // Native USD position is flat; CNY 94 proceeds at 7.1 vs 100 at 7.
        assert_eq!(dollar.profit_minor, "-105");
        assert_eq!(
            dollar.daily[0].2,
            [("Sold".into(), "-105".into(), "a".into())]
        );
        let sold = &book.securities[0];
        let held = &book.securities[1];
        let returns = |s: &Security| {
            position_return(
                &book,
                s,
                &book.position(s, end).unwrap(),
                end,
                Reporting::cny(&rates),
            )
        };
        let sale = returns(sold);
        assert_eq!(sale.fees_native, Some(100));
        assert_eq!(sale.daily, Some(-600));
        assert_eq!(sale.lifetime, sale.daily);
        let gain = returns(held);
        assert_eq!(gain.lifetime, Some(1000));
        assert_eq!(gain.exchange, gain.lifetime);
        assert_eq!(gain.daily, gain.lifetime);
        let incomplete = position_return(
            &book,
            held,
            &book.position(held, end).unwrap(),
            end,
            Reporting::cny(&rates[1..]),
        );
        assert_eq!(incomplete.lifetime, None);
        assert_eq!(incomplete.daily, None);
        assert_eq!(p.profit_minor, "400");
        assert_eq!(
            p.contributors,
            [
                ("Held".into(), "1000".into(), "b".into()),
                ("Sold".into(), "-600".into(), "a".into())
            ]
        );
        assert_eq!(p.daily, [(end.to_string(), p.profit_minor, p.contributors)]);
        assert_eq!(p.largest, [("Held".into(), "71000".into(), "b".into())]);
    }

    #[test]
    fn price_gaps_are_not_zero_and_new_money_is_not_a_gain() {
        let start = date(2025, 1, 1);
        let mid = date(2025, 7, 1);
        let end = date(2026, 1, 1);
        assert_eq!(
            xirr(
                &BTreeMap::from([(start, -1), (start.tomorrow().unwrap(), 1_000_000_000)]),
                start.tomorrow().unwrap()
            ),
            None
        );
        let mut book = Book {
            securities: vec![Security::new("a", "Example").unwrap()],
            trades: vec![],
            quotes: vec![],
        };
        for (id, day, price) in [("one", start, 100), ("two", mid, 80)] {
            book.trades.push(Trade {
                id: id.into(),
                security: "a".into(),
                at: day.at(10, 0, 0, 0),
                kind: Kind::Buy,
                quantity: SCALE,
                price: price * SCALE,
                amount: 0,
                fee: 0,
                cash: Some(crate::account::Account::parse("资产:Cash").unwrap()),
            });
        }
        assert_eq!(calculate(&book, &[], start, end), None);
        for (day, price) in [
            (start, 100),
            (mid.yesterday().unwrap(), 80),
            (mid, 80),
            (end, 110),
        ] {
            book.quotes.push(Quote {
                day,
                security: "a".into(),
                price: price * SCALE,
            });
        }
        let p = calculate(&book, &[], start, end).unwrap();
        assert_eq!(
            p.contributors,
            [("Example".into(), "4000".into(), "a".into())]
        );
        assert_eq!(p.closing_minor, "22000");
        assert_eq!(
            p.daily,
            [(
                end.to_string(),
                "6000".into(),
                vec![("Example".into(), "6000".into(), "a".into())]
            )]
        );
        let recent = calculate(&book, &[], mid.yesterday().unwrap(), mid).unwrap();
        assert_eq!(recent.daily, [(mid.to_string(), "0".into(), vec![])]);
        assert_eq!(p.net_flow_minor, "8000");
        assert_eq!(p.profit_minor, "4000");
        assert_eq!(p.twr_tenths, "100");
        assert_eq!(p.drawdown_tenths, "-200");
        assert!(p.comparisons.is_empty());
        assert_eq!(p.series[0].1, ["0"]);
        assert_eq!(p.series.last().unwrap().1, ["100"]);
        assert_eq!(
            xirr(&BTreeMap::from([(start, -100), (end, 110)]), end).as_deref(),
            Some("100")
        );
        assert_eq!(
            xirr(&BTreeMap::from([(start, -100), (mid, 110), (end, -5)]), end),
            None
        );
    }
}
