//! Securities only. A purchase contributes cash at the start of its day;
//! proceeds and dividends leave at the close. No fallback to book cost.
use crate::{
    currency::{self, FxRate},
    holdings::{Book, Kind, gross},
};
use jiff::civil::Date;
use std::collections::BTreeMap;

const ONE: i128 = 1_000_000_000_000;
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Performance {
    pub net_flow_minor: String,
    pub profit_minor: String,
    pub twr_tenths: String,
    pub drawdown_tenths: String,
    pub xirr_tenths: Option<String>,
    pub comparisons: Vec<(String, String)>,
    /// Columns: date, portfolio TWR and each benchmark in comparisons order.
    #[serde(skip)]
    pub series: Vec<(String, Vec<String>)>,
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
    for rate in rates {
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
    let mut comparisons = Vec::new();
    for security in &book.securities {
        if comparisons.len() == 12 {
            break;
        }
        let prices = book.dated_prices(security, end);
        if prices.last_key_value().is_none_or(|(day, _)| *day <= start) {
            continue;
        }
        let price = |day| {
            let p = prices.range(..=day).next_back()?.1;
            let fx = currency::rate_in(rates, security.currency(), day)?.rate;
            Some(i128::from(*p) * i128::from(fx))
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
        comparisons.push((security.name.clone(), values.last()?.clone()));
        for (row, v) in samples.values_mut().zip(values) {
            row.push(v);
        }
    }
    samples.get_mut(&start)?.insert(0, "0".into());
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
        let prices = book.dated_prices(security, end);
        let mut quantity = 0i64;
        for (&day, (value, inflow, outflow)) in &mut days {
            let convert = |amount| {
                currency::convert_to_cny(
                    amount,
                    currency::rate_in(rates, security.currency(), day)?.rate,
                )
                .ok()
                .map(i128::from)
            };
            while let Some(t) = trades.next_if(|t| t.at.date() <= day) {
                let buy = matches!(t.kind, Kind::Opening | Kind::Buy);
                if buy {
                    quantity = quantity.checked_add(t.quantity)?;
                } else if t.kind == Kind::Sell {
                    quantity = quantity.checked_sub(t.quantity)?;
                }
                if day > start {
                    let settlement = convert(
                        t.kind
                            .settlement(t.quantity, t.price, t.amount, t.fee)
                            .ok()?,
                    )?;
                    if buy {
                        *inflow += settlement;
                    } else {
                        *outflow += settlement;
                    }
                }
            }
            if quantity > 0 {
                let price = *prices.range(..=day).next_back()?.1;
                *value += convert(gross(quantity, price).ok()?)?;
            }
        }
    }
    let opening = days[&start].0;
    let mut flows = BTreeMap::from([(start, -opening)]);
    let (mut previous, mut net) = (opening, 0);
    let (mut index, mut peak, mut drawdown) = (ONE, ONE, 0);
    let mut invested = false;
    for (day, (value, bought, paid)) in days.into_iter().skip(1) {
        let base = previous + bought;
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
    Some(Performance {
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
        assert_eq!(p.net_flow_minor, "8000");
        assert_eq!(p.profit_minor, "4000");
        assert_eq!(p.twr_tenths, "100");
        assert_eq!(p.drawdown_tenths, "-200");
        assert_eq!(p.series[0].1, ["0", "0"]);
        assert_eq!(p.series.last().unwrap().1, ["100", "100"]);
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
