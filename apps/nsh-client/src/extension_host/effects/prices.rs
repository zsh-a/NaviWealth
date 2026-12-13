//! The chart has a bounded wire size, not a bounded search range. Resolve dates,
//! neighbours and extremes against the owner's full local series before sampling.
use super::portfolio::{count, page, period_window, sample_indices};
use crate::{
    features::finance::ledger,
    infrastructure::{clock, database},
};
use jiff::civil::Date;
use navi_extensions::{
    HoldingPeriod, PageRequest, PriceBucket, PriceMode, PricePeriod, RecentPrice,
    ValuationInstrument, ValuationSample, ValuationSecuritiesResult, ValuationSeriesResult,
};
use navi_finance::{
    catalog::{self, SecurityBinding},
    history,
    holdings::{Quote, Security},
    market,
};
use nsh_core::storage::Storage;
use std::collections::{BTreeMap, BTreeSet};

fn instrument(s: &Security, binding: Option<&SecurityBinding>) -> ValuationInstrument {
    ValuationInstrument {
        id: s.id.clone(),
        name: s.name.clone(),
        currency: s.currency().to_string(),
        market: binding.map(|b| b.market.clone()),
        symbol: binding.and_then(market::canonical_binding),
        recent: vec![],
    }
}

pub(super) async fn securities(request: PageRequest) -> Result<ValuationSecuritiesResult, String> {
    let book = ledger::holdings_snapshot();
    let today = clock::today().0;
    database::read(move |c| {
        let bindings = catalog::bindings(c).map_err(|e| e.to_string())?;
        let page = page(&request, book.securities.iter().collect(), |s| {
            let mut item = instrument(s, bindings.iter().find(|b| b.security == s.id));
            let prices = book.dated_prices(s, today);
            if let Some((&last, _)) = prices.last_key_value() {
                let first = period_window(HoldingPeriod::Month).start(last, last);
                item.recent = prices
                    .range(first..)
                    .map(|(day, price)| RecentPrice {
                        day: day.to_string(),
                        price_scaled: price.to_string(),
                    })
                    .collect();
            }
            item
        })?;
        Ok(ValuationSecuritiesResult { page })
    })
    .await
}

const MODE_KEY: &str = "finance.price-chart.mode";

pub(super) fn remember(mode: PriceMode) -> Result<(), String> {
    Storage::set_item(
        MODE_KEY,
        serde_json::to_string(&mode).map_err(|e| e.to_string())?,
    )
    .map_err(|_| "Could not save chart preference.".to_owned())?;
    crate::features::finance::history::invalidate();
    Ok(())
}

/// Reserve the endpoints and exact cursor. Each interior bucket contributes
/// its low and high, avoiding the lost spikes of uniform decimation.
pub(super) fn indices(values: &[(Date, i64)], selected: usize) -> Vec<usize> {
    let n = values.len();
    if n <= 90 {
        return (0..n).collect();
    }
    let mut keep = BTreeSet::from([0, selected, n - 1]);
    for b in 0..43 {
        let range = 1 + b * (n - 2) / 43..1 + (b + 1) * (n - 2) / 43;
        let lo = range.clone().min_by_key(|&i| values[i].1).unwrap();
        let hi = range.max_by_key(|&i| values[i].1).unwrap();
        keep.extend([lo, hi]);
    }
    for i in sample_indices(n) {
        if keep.len() == 90 {
            break;
        }
        keep.insert(i);
    }
    keep.into_iter().collect()
}

pub(super) async fn series(
    id: &str,
    period: PricePeriod,
    cursor: Option<&str>,
    span: u32,
    legacy: Option<bool>,
    mode: Option<PriceMode>,
) -> Result<ValuationSeriesResult, String> {
    let book = ledger::holdings_snapshot();
    let today = clock::today().0;
    let refresh = super::valuation::status(crate::features::finance::history::price_status(id))?;
    let requested = match legacy {
        Some(false) => PriceMode::Line,
        Some(true) => PriceMode::Day,
        None => mode
            .or_else(|| Storage::get_item(MODE_KEY).and_then(|s| serde_json::from_str(&s).ok()))
            .unwrap_or(PriceMode::Line),
    };
    let id = id.to_owned();
    let cursor = cursor
        .map(str::parse::<Date>)
        .transpose()
        .map_err(|e| e.to_string())?;
    database::read(move |c| {
        let security = book
            .securities
            .iter()
            .find(|s| s.id == id)
            .ok_or("This holding is unavailable.")?;
        let binding = catalog::bindings(c)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|b| b.security == id);
        let instrument = instrument(security, binding.as_ref());
        let prices = book.dated_prices(security, today);
        let from = period.start(today).unwrap_or(Date::MIN);
        let raw = if let Some(b) = binding.as_ref() {
            history::chart_closes(c, b, if legacy.is_some() { from } else { Date::MIN }, today)
                .map_err(|e| e.to_string())?
        } else {
            vec![]
        };
        let mode = if raw.is_empty() && legacy.is_none() {
            PriceMode::Line
        } else {
            requested
        };
        let candles = mode != PriceMode::Line;
        let period = if candles && legacy.is_none() {
            PricePeriod::All
        } else {
            period
        };
        use history::chart::Interval;
        let interval = match mode {
            PriceMode::Week => Interval::Week,
            PriceMode::Month => Interval::Month,
            _ => Interval::Day,
        };
        let bars: BTreeMap<_, _> = history::chart::candles(&raw, interval)
            .map(|bar| (bar.last, bar))
            .collect();
        let values: Vec<_> = if candles {
            bars.iter().map(|(&d, g)| (d, g.close)).collect()
        } else {
            prices.range(from..).map(|(&d, &p)| (d, p)).collect()
        };
        let total = values.len();
        let focus = cursor.map_or(total.saturating_sub(1), |target| {
            values
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| {
                    if bars
                        .get(&v.0)
                        .is_some_and(|b| b.first <= target && target <= v.0)
                    {
                        0
                    } else {
                        v.0.duration_since(target).as_secs().unsigned_abs()
                    }
                })
                .map_or(0, |(i, _)| i)
        });
        let width = if span == 0 {
            total
        } else {
            (span as usize).min(total)
        };
        let width = if candles {
            let max = if span == 0 && legacy.is_none() {
                match mode {
                    PriceMode::Week => 52,
                    PriceMode::Day => 55,
                    _ => 60,
                }
            } else {
                60
            };
            width.min(max)
        } else {
            width
        };
        let start = focus.saturating_sub(width / 2).min(total - width);
        let visible = &values[start..start + width];
        let mut points = vec![];
        for i in indices(visible, focus - start) {
            let (day, price) = visible[i];
            let group = bars.get(&day);
            let manual = !candles
                && history::has_manual_price(
                    c,
                    &Quote {
                        day,
                        price,
                        security: id.clone(),
                    },
                )
                .map_err(|e| e.to_string())?;
            let source = if manual {
                Some("manual".into())
            } else if let Some(g) = group.filter(|g| g.close == price) {
                Some(g.provider.unwrap_or("mixed").into())
            } else if let Some(b) = binding.as_ref() {
                history::sampled_provider(c, b, day, price).map_err(|e| e.to_string())?
            } else {
                None
            };
            let index = start + i;
            points.push(ValuationSample {
                day: day.to_string(),
                price_scaled: price.to_string(),
                source,
                previous: index.checked_sub(1).map(|j| values[j].0.to_string()),
                next: values.get(index + 1).map(|v| v.0.to_string()),
                bar: group.map(|c| navi_extensions::ValuationBar {
                    provider: c.provider.unwrap_or("mixed").into(),
                    open_scaled: c.open.to_string(),
                    high_scaled: c.high.to_string(),
                    low_scaled: c.low.to_string(),
                    close_scaled: c.close.to_string(),
                    volume: c.volume.map(|v| v.to_string()),
                    fetched_at: c.fetched_at.to_string(),
                }),
                bucket: group.filter(|g| g.versions == 0).map(|c| PriceBucket {
                    first: c.first.to_string(),
                    sessions: c.sessions,
                    partial: c.partial,
                }),
                versions: group.map_or(0, |g| g.versions),
            });
        }
        let result = ValuationSeriesResult {
            instrument,
            period,
            mode,
            refresh,
            has_bars: !bars.is_empty(),
            candles,
            count: count(width)?,
            total: count(total)?,
            selected: values.get(focus).map(|v| v.0.to_string()),
            points,
        };
        result.check(&today.to_string())?;
        Ok(result)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_series_keeps_extrema_and_exact_cursor() {
        let mut values = vec![(Date::MIN, 10); 1000];
        values[1].1 = 1;
        values[2].1 = 99;
        values[301].1 = 70;
        values[302].1 = 3;
        let kept = indices(&values, 3);
        assert_eq!(kept.len(), 90);
        assert!(kept.windows(2).all(|p| p[0] < p[1]));
        for i in [0, 1, 2, 3, 301, 302, 999] {
            assert!(kept.contains(&i));
        }
    }
}
