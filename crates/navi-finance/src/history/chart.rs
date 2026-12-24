//! Read-only calendar candles derived from the latest local revision per session.
use super::{CloseGroup, DailyBar};
use crate::{
    catalog::SecurityBinding,
    market::{self, MarketQuote},
};
use jiff::{Timestamp, civil::Date};
use std::collections::BTreeMap;

/// A sampled mark can supply a line point but never invent an OHLC range.
/// A finalized close supersedes both projections for the same session.
pub fn timeline(
    binding: &SecurityBinding,
    through: Date,
    mut bars: Vec<CloseGroup>,
    marks: &[MarketQuote],
    live: Option<DailyBar>,
) -> (BTreeMap<Date, i64>, Vec<CloseGroup>) {
    let symbol = market::canonical_binding(binding);
    let mut prices = BTreeMap::new();
    for q in marks.iter().filter(|q| {
        q.security == binding.security
            && Some(&q.symbol) == symbol.as_ref()
            && q.currency == binding.currency
            && !q.previous_close_only
            && q.day() <= through
    }) {
        prices.insert(q.day(), q.price);
    }
    if let Some(bar) = live
        && bar.market == binding.market
        && Some(&bar.symbol) == symbol.as_ref()
        && bar.currency == binding.currency
        && bar.provider == "tencent:live"
        && prices.last_key_value() == Some((&bar.day, &bar.close))
        && bars.last().is_none_or(|row| row.latest.day < bar.day)
    {
        bars.push(CloseGroup {
            latest: bar,
            version_count: 0,
        });
    }
    prices.extend(bars.iter().map(|row| (row.latest.day, row.latest.close)));
    (prices, bars)
}

#[derive(Clone, Copy)]
pub enum Interval {
    Day,
    Week,
    Month,
}

pub struct Candle<'a> {
    pub first: Date,
    pub last: Date,
    pub sessions: u32,
    pub versions: u32,
    pub partial: bool,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: Option<i64>,
    pub provider: Option<&'a str>,
    pub fetched_at: Timestamp,
}

impl Interval {
    fn start(self, day: Date) -> Date {
        match self {
            Self::Day => day,
            Self::Week => {
                day.saturating_sub(jiff::Span::new().days(day.weekday().to_monday_zero_offset()))
            }
            Self::Month => day.first_of_month(),
        }
    }
}

/// Input is chart_closes for a single binding, sorted oldest to newest.
/// Without an exchange holiday calendar a missing weekday is a *possible* gap.
pub fn candles(rows: &[CloseGroup], interval: Interval) -> impl Iterator<Item = Candle<'_>> {
    rows.chunk_by(move |a, b| interval.start(a.latest.day) == interval.start(b.latest.day))
        .map(move |group| {
            let first = &group[0].latest;
            let last = &group[group.len() - 1].latest;
            let start = interval.start(first.day);
            let end = match interval {
                Interval::Day => start,
                Interval::Week => start.saturating_add(jiff::Span::new().days(6)),
                Interval::Month => start.last_of_month(),
            };
            let mut result = Candle {
                first: first.day,
                last: last.day,
                sessions: group.len() as u32,
                versions: if matches!(interval, Interval::Day) {
                    group[0].version_count
                } else {
                    0
                },
                open: first.open,
                close: last.close,
                high: first.high,
                low: first.low,
                provider: Some(&first.provider),
                fetched_at: first.fetched_at,
                volume: Some(0),
                partial: false,
            };
            let mut weekdays = 0;
            for row in group {
                let bar = &row.latest;
                result.high = result.high.max(bar.high);
                result.low = result.low.min(bar.low);
                result.fetched_at = result.fetched_at.max(bar.fetched_at);
                if bar.provider != first.provider {
                    result.provider = None;
                }
                result.volume = result
                    .volume
                    .zip(bar.volume)
                    .and_then(|(a, b)| a.checked_add(b));
                if bar.day.weekday().to_monday_zero_offset() < 5 {
                    weekdays += 1;
                }
            }
            if last.provider == "tencent:live" {
                result.provider = Some(&last.provider);
                result.partial = true;
            }
            let mut day = start;
            loop {
                if day.weekday().to_monday_zero_offset() < 5 {
                    weekdays -= 1;
                }
                if day == end {
                    break;
                }
                day = day.tomorrow().expect("date precedes interval end");
            }
            result.partial |= weekdays < 0;
            result
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::DailyBar;
    fn row(date: &str, price: i64, volume: Option<i64>) -> CloseGroup {
        CloseGroup {
            version_count: 3,
            latest: DailyBar {
                market: "cn_a".into(),
                symbol: "510300.SH".into(),
                currency: "CNY".into(),
                provider: "tencent:raw".into(),
                day: date.parse().unwrap(),
                open: price,
                high: price + 8,
                low: price - 4,
                close: price + 2,
                volume,
                fetched_at: Timestamp::UNIX_EPOCH,
            },
        }
    }
    #[test]
    fn weeks_cross_years_but_months_do_not() {
        let rows = [
            row("2024-12-30", 20, Some(3)),
            row("2024-12-31", 30, Some(4)),
            row("2025-01-01", 11, Some(5)),
            row("2025-01-02", 15, Some(9)),
            row("2025-01-03", 22, Some(1)),
            row("2025-01-07", 18, None),
        ];
        let weeks: Vec<_> = candles(&rows, Interval::Week).collect();
        let w = &weeks[0];
        assert_eq!(weeks.len(), 2);
        assert_eq!(
            (w.open, w.high, w.low, w.close, w.volume),
            (20, 38, 7, 24, Some(22))
        );
        assert!(!w.partial);
        assert!(weeks[1].partial);
        let months: Vec<_> = candles(&rows, Interval::Month).collect();
        assert_eq!(months.len(), 2);
        assert_eq!(months[0].volume, Some(7));
        assert_eq!(months[1].volume, None);
        assert_eq!(months[1].sessions, 4);
    }
}
