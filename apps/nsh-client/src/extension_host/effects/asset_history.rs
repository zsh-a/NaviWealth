//! Estimated history is recalculated by the native ledger. The selected
//! interval, its actual daily observations and the attributable detail are
//! projected without supplying raw transaction/holding data to the script.
use super::portfolio::{page, sample_indices};
use crate::{
    extension_host::queries::query_runtime::Cancellation,
    features::finance::{history, ledger as finance},
    infrastructure::clock,
    shell::{nav, nav::Route},
};
use jiff::civil::Date;
use navi_extensions::{
    AssetHistoryAction, AssetHistoryBreakdownResult, AssetHistoryDetail, AssetHistoryGap,
    AssetHistoryPeriod, AssetHistoryResult, PageRequest, PortfolioHistoryPoint, RecordAction,
    RecordRef, RecordType, ReviewContributions, Scope, asset_history_params,
};
use navi_finance::{
    attribution::{self, Attribution, Outcome, Part},
    currency::{Currency, FxRate},
    holdings::Book,
    journal::Transaction,
};
use navi_health::meal::Day;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone)]
struct Observation {
    day: Date,
    net: Option<i64>,
    missing: Vec<Currency>,
}
impl Observation {
    fn point(&self) -> PortfolioHistoryPoint {
        PortfolioHistoryPoint {
            day: self.day.to_string(),
            net_minor: self.net.map(|n| n.to_string()),
            missing_currencies: self.missing.iter().map(ToString::to_string).collect(),
            status: if self.net.is_some() {
                "complete"
            } else if self.missing.is_empty() {
                "unavailable"
            } else {
                "missing-fx"
            }
            .into(),
        }
    }
}

struct Projection {
    today: Date,
    lang: navi_health::recognition::Lang,
    from: Date,
    to: Date,
    first: Option<Date>,
    observations: Vec<Observation>,
    baseline: Option<usize>,
    cursor: Option<usize>,
    gaps: Vec<AssetHistoryGap>,
    entries: Arc<Vec<Transaction>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
}

fn date(input: &str) -> Result<Date, String> {
    let value: Date = input.parse().map_err(|_| "Invalid date")?;
    if value.to_string() != input {
        return Err("Invalid date".into());
    }
    Ok(value)
}

fn comparison(scope: &Scope, today: Date) -> Result<Option<(Date, Date)>, String> {
    // The overview's preset windows (validated at the contract boundary).
    if matches!(scope, Scope::Page | Scope::Tab { .. }) {
        return Ok(None);
    }
    let Scope::Feature { params, .. } = scope else {
        return Err("Expected asset history feature scope".into());
    };
    if params.is_empty() || navi_extensions::asset_history_cursor(params, today).is_some() {
        return Ok(None);
    }
    asset_history_params(params, today).ok_or_else(|| "Invalid comparison scope".into())
}

fn gaps_for(observations: &[Observation]) -> Vec<AssetHistoryGap> {
    // Each contiguous gap has its own exact recovery range. Multiple missing
    // currencies on one day remain separate, so either one can be resolved.
    let mut days: BTreeMap<Option<Currency>, Vec<Date>> = BTreeMap::new();
    for point in observations.iter().filter(|point| point.net.is_none()) {
        if point.missing.is_empty() {
            days.entry(None).or_default().push(point.day);
        } else {
            for currency in &point.missing {
                days.entry(Some(*currency)).or_default().push(point.day);
            }
        }
    }
    let mut gaps = Vec::new();
    for (currency, values) in days {
        for run in values.chunk_by(|a, b| a.tomorrow().ok().as_ref() == Some(b)) {
            gaps.push(AssetHistoryGap {
                kind: if currency.is_some() {
                    "missing-fx"
                } else {
                    "unavailable"
                }
                .into(),
                currency: currency.map(|c| c.to_string()),
                from: run[0].to_string(),
                to: run[run.len() - 1].to_string(),
            });
        }
    }
    gaps.sort_by_key(|gap| {
        (
            gap.currency.is_none(),
            gap.currency.clone(),
            gap.from.clone(),
        )
    });
    gaps
}

#[derive(Clone)]
struct HistoryInputs {
    today: Date,
    lang: navi_health::recognition::Lang,
    entries: Arc<Vec<Transaction>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
}

impl PartialEq for HistoryInputs {
    fn eq(&self, other: &Self) -> bool {
        self.today == other.today
            && self.lang == other.lang
            && Arc::ptr_eq(&self.entries, &other.entries)
            && Arc::ptr_eq(&self.book, &other.book)
            && Arc::ptr_eq(&self.rates, &other.rates)
    }
}

type HistoryCache = crate::extension_host::queries::query_runtime::DerivedCache<
    (HistoryInputs, Scope, AssetHistoryPeriod),
    Projection,
>;

impl HistoryInputs {
    fn capture() -> Self {
        Self {
            today: clock::today().0,
            lang: crate::i18n::s().lang,
            entries: finance::transactions_snapshot(),
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
        }
    }
}

fn projection(scope: &Scope, period: AssetHistoryPeriod) -> Result<Projection, String> {
    project(
        HistoryInputs::capture(),
        scope,
        period,
        &Cancellation::default(),
    )
}

fn project(
    data: HistoryInputs,
    scope: &Scope,
    period: AssetHistoryPeriod,
    cancellation: &Cancellation,
) -> Result<Projection, String> {
    let HistoryInputs {
        today,
        lang,
        entries,
        book,
        rates,
    } = data;
    let first = entries
        .iter()
        .map(|entry| entry.at.date())
        .min()
        .filter(|day| *day <= today);
    let comparison = comparison(scope, today)?;
    let (from, to) = period
        .bounds(today, first, comparison)
        .ok_or("Invalid asset history period")?;
    // The tab plot uses 365 elapsed days, even across a leap day. The
    // history feature itself continues to use a calendar year.
    let from = if matches!(scope, Scope::Tab { .. }) && period == AssetHistoryPeriod::Year {
        today.saturating_sub(jiff::Span::new().days(365))
    } else {
        from
    };
    let observations: Vec<_> = book
        .valuation_range_until(&entries, &rates, from, to, || cancellation.is_cancelled())
        .ok_or("query cancelled")?
        .into_iter()
        .map(|(day, result)| match result {
            Ok(value) if value.missing.is_empty() => Observation {
                day,
                net: Some(value.snapshot.net),
                missing: Vec::new(),
            },
            Ok(value) => Observation {
                day,
                net: None,
                missing: value.missing,
            },
            Err(_) => Observation {
                day,
                net: None,
                missing: Vec::new(),
            },
        })
        .collect();
    // An exact comparison keeps its start. A preset is measured from its first
    // complete day, as the overview does; earlier gaps stay listed.
    let baseline = if matches!(
        period,
        AssetHistoryPeriod::Comparison | AssetHistoryPeriod::Day
    ) {
        (!observations.is_empty()).then_some(0)
    } else {
        observations.iter().position(|point| point.net.is_some())
    };
    // A full history keeps its complete span and bounded sample. Look up the
    // cursor separately instead of rounding it to a nearby representative day.
    let cursor = match scope {
        Scope::Feature { params, .. } if period == AssetHistoryPeriod::All => {
            navi_extensions::asset_history_cursor(params, today).and_then(|day| {
                observations
                    .binary_search_by_key(&day, |point| point.day)
                    .ok()
            })
        }
        _ => None,
    };
    let gaps = gaps_for(&observations);
    Ok(Projection {
        today,
        lang,
        from,
        to,
        first,
        observations,
        baseline,
        cursor,
        gaps,
        entries,
        book,
        rates,
    })
}

#[cfg(test)]
pub(super) fn history(
    scope: &Scope,
    period: AssetHistoryPeriod,
    points: &PageRequest,
    gaps: &PageRequest,
) -> Result<AssetHistoryResult, String> {
    points.check()?;
    gaps.check()?;
    history_from_projection(&projection(scope, period)?, period, points, gaps)
}

pub(super) async fn native_history(
    scope: &Scope,
    period: AssetHistoryPeriod,
    points: &PageRequest,
    gaps: &PageRequest,
    cancellation: Cancellation,
) -> Result<AssetHistoryResult, String> {
    let data = HistoryInputs::capture();
    let (scope, points, gaps) = (scope.clone(), *points, *gaps);
    let cache = nsh_core::prelude::global::<HistoryCache>().get_untracked();
    nsh_core::prelude::blocking(move || {
        let model = cache.resolve((data.clone(), scope.clone(), period), || {
            project(data, &scope, period, &cancellation)
        })?;
        cancellation.check()?;
        history_from_projection(&model, period, &points, &gaps)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn history_from_projection(
    model: &Projection,
    period: AssetHistoryPeriod,
    points: &PageRequest,
    gaps: &PageRequest,
) -> Result<AssetHistoryResult, String> {
    points.check()?;
    gaps.check()?;
    let baseline = model.baseline.map(|index| &model.observations[index]);
    let latest = model.observations.last();
    let complete: Vec<_> = model
        .observations
        .iter()
        .filter(|point| point.net.is_some())
        .collect();
    let change_minor = baseline
        .and_then(|point| point.net)
        .zip(latest.and_then(|point| point.net))
        .and_then(|(first, last)| last.checked_sub(first))
        .map(|value| value.to_string());
    Ok(AssetHistoryResult {
        day: model.today.to_string(),
        period,
        from: model.from.to_string(),
        to: model.to.to_string(),
        first_record: model.first.map(|day| day.to_string()),
        points: page(
            points,
            model.observations.iter().rev().collect(),
            Observation::point,
        )?,
        trend: sample_indices(complete.len())
            .into_iter()
            .map(|index| complete[index].point())
            .collect(),
        cursor: model.cursor.map(|index| model.observations[index].point()),
        baseline: baseline.map(Observation::point),
        latest: latest.map(Observation::point),
        change_minor,
        complete_days: u32::try_from(complete.len()).map_err(|_| "Too many history days")?,
        gaps: page(gaps, model.gaps.iter().collect(), Clone::clone)?,
    })
}

fn detail_rows(model: &Projection, a: &Attribution) -> Vec<AssetHistoryDetail> {
    let strings = crate::i18n::strings(model.lang);
    let entries: BTreeMap<_, _> = model.entries.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut rows = Vec::with_capacity(a.holdings.len() + a.corrections.len());
    for (id, amount) in &a.holdings {
        let security = model.book.securities.iter().find(|s| s.id == *id);
        rows.push(AssetHistoryDetail {
            kind: "holding".into(),
            id: security.map(|s| s.id.clone()),
            name: security.map_or_else(
                || strings.net_worth_other_investments().to_owned(),
                |s| s.name.clone(),
            ),
            day: None,
            minor: amount.to_string(),
        });
    }
    for correction in &a.corrections {
        let fallback = match correction.part {
            Part::Openings => strings.opening_balance,
            Part::Adjustments => strings.balance_adjustment,
            _ => continue,
        };
        let name = entries
            .get(correction.transaction.as_str())
            .map(|entry| {
                let title = crate::features::records::record_labels::transaction_title_for(
                    entry,
                    &model.book,
                    strings,
                );
                title
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(160)
                    .collect::<String>()
            })
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| fallback.to_owned());
        rows.push(AssetHistoryDetail {
            kind: if correction.part == Part::Openings {
                "opening"
            } else {
                "adjustment"
            }
            .into(),
            id: Some(correction.transaction.clone()),
            name,
            day: Some(correction.day.to_string()),
            minor: correction.amount.to_string(),
        });
    }
    rows
}

struct Breakdown {
    from: Date,
    to: Date,
    status: &'static str,
    missing: Vec<Currency>,
    start: Option<i64>,
    end: Option<i64>,
    change: Option<i64>,
    attribution: Option<Attribution>,
}

fn explain(model: &Projection, end: Date) -> Result<Breakdown, String> {
    let latest = model
        .observations
        .binary_search_by_key(&end, |p| p.day)
        .ok()
        .map(|i| &model.observations[i])
        .ok_or("Choose an actual valuation date")?;
    let first = model
        .baseline
        .map_or(&model.observations[0], |index| &model.observations[index]);
    let mut result = Breakdown {
        from: first.day.min(latest.day),
        to: latest.day,
        status: "unavailable",
        missing: Vec::new(),
        start: first.net,
        end: latest.net,
        change: None,
        attribution: None,
    };
    if latest.day < first.day {
        result.start = None;
        return Ok(result);
    }
    if first.day == latest.day {
        if first.net.is_some() {
            result.status = "opening";
            result.change = Some(0);
        } else if !first.missing.is_empty() {
            result.status = "missing-fx";
            result.missing.clone_from(&first.missing);
        }
        return Ok(result);
    }
    match attribution::attribute(
        &model.book,
        &model.entries,
        &model.rates,
        first.day,
        latest.day,
    ) {
        Ok(Outcome::Complete(a)) if Some(a.start) == first.net && Some(a.end) == latest.net => {
            result.change = a.end.checked_sub(a.start);
            if result.change.is_some() {
                result.status = "complete";
                result.attribution = Some(a);
            }
        }
        Ok(Outcome::Missing(missing)) => {
            result.status = "missing-fx";
            result.missing = missing;
        }
        _ => {
            let missing = first
                .missing
                .iter()
                .chain(&latest.missing)
                .copied()
                .collect::<BTreeSet<_>>();
            if !missing.is_empty() {
                result.status = "missing-fx";
                result.missing = missing.into_iter().collect();
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
pub(super) fn breakdown(
    scope: &Scope,
    period: AssetHistoryPeriod,
    end: &str,
    request: &PageRequest,
) -> Result<AssetHistoryBreakdownResult, String> {
    request.check()?;
    let model = projection(scope, period)?;
    let detail = explain(&model, date(end)?)?;
    project_breakdown(&model, detail, request)
}

pub(super) async fn native_breakdown(
    scope: &Scope,
    period: AssetHistoryPeriod,
    end: &str,
    request: &PageRequest,
    cancellation: Cancellation,
) -> Result<AssetHistoryBreakdownResult, String> {
    request.check()?;
    let data = HistoryInputs::capture();
    let scope = scope.clone();
    let end = date(end)?;
    let request = *request;
    let cache = nsh_core::prelude::global::<HistoryCache>().get_untracked();
    nsh_core::prelude::blocking(move || {
        let model = cache.resolve((data.clone(), scope.clone(), period), || {
            project(data, &scope, period, &cancellation)
        })?;
        cancellation.check()?;
        let detail = explain(&model, end)?;
        project_breakdown(&model, detail, &request)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Rank only observed day-to-day moves. The labels describe co-occurring
/// activity, never an inference that it caused the entire price move.
fn event_days(
    model: &Projection,
    from: Date,
    to: Date,
    attribution: &Attribution,
) -> BTreeMap<String, Vec<String>> {
    use navi_finance::{account::AccountKind, holdings::Kind, journal::Source};
    let mut dates = BTreeMap::<Date, BTreeSet<&str>>::new();
    let inside = |day: Date| day > from && day <= to;
    for row in &attribution.corrections {
        dates
            .entry(row.day)
            .or_default()
            .insert(if row.part == Part::Openings {
                "opening"
            } else {
                "adjustment"
            });
    }
    for t in model
        .entries
        .iter()
        .filter(|t| inside(t.at.date()) && !matches!(t.source, Source::Investment { .. }))
    {
        for p in &t.postings {
            let kind = match p.account.kind() {
                AccountKind::Income => "income",
                AccountKind::Expenses => "spending",
                _ => continue,
            };
            dates.entry(t.at.date()).or_default().insert(kind);
        }
    }
    for t in model.book.trades.iter().filter(|t| inside(t.at.date())) {
        dates.entry(t.at.date()).or_default().insert(match t.kind {
            Kind::Opening => "opening",
            Kind::Dividend => "dividend",
            Kind::Buy | Kind::Sell => "trade",
        });
    }
    let mut moves = model
        .observations
        .windows(2)
        .filter_map(|points| {
            let day = points[1].day;
            let kinds = dates.remove(&day)?;
            Some((points[1].net?.abs_diff(points[0].net?), day, kinds))
        })
        .collect::<Vec<_>>();
    moves.sort_unstable_by_key(|(change, day, _)| std::cmp::Reverse((*change, *day)));
    moves
        .into_iter()
        .take(4)
        .map(|(_, day, kinds)| {
            (
                day.to_string(),
                kinds.into_iter().map(str::to_owned).collect(),
            )
        })
        .collect()
}

fn project_breakdown(
    model: &Projection,
    detail: Breakdown,
    request: &PageRequest,
) -> Result<AssetHistoryBreakdownResult, String> {
    let rows = detail
        .attribution
        .as_ref()
        .map_or_else(Vec::new, |a| detail_rows(model, a));
    let events = detail
        .attribution
        .as_ref()
        .filter(|_| request.offset == 0 && detail.from.tomorrow().ok() != Some(detail.to))
        .map(|a| event_days(model, detail.from, detail.to, a))
        .unwrap_or_default();
    let contributions = detail.attribution.map(|a| ReviewContributions {
        income_minor: a.income.to_string(),
        spending_minor: a.spending.to_string(),
        investment_minor: a.investment.to_string(),
        openings_minor: a.openings.to_string(),
        adjustments_minor: a.adjustments.to_string(),
        exchange_minor: a.exchange.to_string(),
    });
    Ok(AssetHistoryBreakdownResult {
        events,
        performance: navi_finance::performance::calculate(
            &model.book,
            &model.rates,
            detail.from,
            detail.to,
        )
        .map(|p| navi_extensions::InvestmentPerformance {
            net_flow_minor: p.net_flow_minor,
            profit_minor: p.profit_minor,
            twr_tenths: p.twr_tenths,
            drawdown_tenths: p.drawdown_tenths,
            xirr_tenths: p.xirr_tenths,
            series: p.series,
            comparisons: p.comparisons,
            contributors: p.contributors,
            largest: p.largest,
            closing_minor: p.closing_minor,
            daily: p
                .daily
                .into_iter()
                .map(
                    |(day, profit_minor, leaders)| navi_extensions::DailyProfit {
                        day,
                        profit_minor,
                        leaders,
                    },
                )
                .collect(),
        }),
        from: detail.from.to_string(),
        to: detail.to.to_string(),
        status: detail.status.into(),
        missing_currencies: detail.missing.iter().map(ToString::to_string).collect(),
        start_minor: detail.start.map(|value| value.to_string()),
        end_minor: detail.end.map(|value| value.to_string()),
        change_minor: detail.change.map(|value| value.to_string()),
        contributions,
        details: page(request, rows, |row| row)?,
    })
}

pub(super) fn action(scope: &Scope, target: &AssetHistoryAction) -> Result<(), String> {
    match target {
        AssetHistoryAction::Refresh { period } => {
            let model = projection(scope, *period)?;
            if matches!(
                period,
                AssetHistoryPeriod::Day | AssetHistoryPeriod::Week | AssetHistoryPeriod::Month
            ) {
                return Err("Choose a longer history interval".into());
            }
            if let Some(first) = model.first {
                let start = model.from.max(first);
                history::request_range(history::HistoryScope::Portfolio, start, model.to);
            }
        }
        AssetHistoryAction::HistoricalRate {
            period,
            currency,
            from,
            to,
        } => {
            let model = projection(scope, *period)?;
            if !model.gaps.iter().any(|row| {
                row.currency.as_ref() == Some(currency) && row.from == *from && row.to == *to
            }) {
                return Err("The selected FX gap is no longer present".into());
            }
            let currency = Currency::parse(currency).ok_or("Invalid currency")?;
            nav::push(Route::HistoricalRate {
                currency,
                from: Day(date(from)?),
                to: Day(date(to)?),
            });
        }
        AssetHistoryAction::OpenHolding { period, end, id } => {
            let model = projection(scope, *period)?;
            let a = explain(&model, date(end)?)?
                .attribution
                .ok_or("Change details unavailable")?;
            if !a.holdings.iter().any(|(holding, _)| holding == id)
                || !model.book.securities.iter().any(|s| s.id == *id)
            {
                return Err("The holding does not contribute to this interval".into());
            }
            nav::push(Route::Holding(id.clone()));
        }
        AssetHistoryAction::OpenTransaction {
            period,
            end,
            id,
            day,
        } => {
            let model = projection(scope, *period)?;
            let a = explain(&model, date(end)?)?
                .attribution
                .ok_or("Change details unavailable")?;
            let selected = date(day)?;
            if !a
                .corrections
                .iter()
                .any(|row| row.transaction == *id && row.day == selected)
            {
                return Err("The transaction does not contribute to this interval".into());
            }
            crate::shell::record_actions::perform(
                &RecordRef {
                    kind: RecordType::Transaction,
                    id: id.clone(),
                    day: day.clone(),
                },
                RecordAction::Open,
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{Span, tz::TimeZone};
    use navi_extensions::{RouteParam, Scope};
    use navi_finance::{
        account::Account,
        journal::{self, Entry, Source},
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    fn scope(from: String, to: String) -> Scope {
        Scope::Feature {
            route: "history".into(),
            params: BTreeMap::from([
                ("from".into(), RouteParam::Text(from)),
                ("to".into(), RouteParam::Text(to)),
            ]),
        }
    }

    fn opening(account: &Account, day: Date, id: &str, amount: i64) {
        finance::save(
            journal::opening(
                Entry {
                    id: id.into(),
                    at: day.at(9, 0, 0, 0),
                    payee: id.into(),
                    note: String::new(),
                    source: Source::Manual,
                },
                account,
                amount,
            )
            .unwrap(),
        )
        .unwrap();
    }

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        finance::load().unwrap();
        let today = clock::today().0;
        let first = today.checked_sub(Span::new().days(101)).unwrap();
        let first_complete = first.tomorrow().unwrap();
        let cash = Account::parse("资产:Local cash").unwrap();
        let usd = Account::parse("资产/USD:Foreign cash").unwrap();
        let extra = Account::parse("资产:Additional cash").unwrap();
        opening(&cash, first, "local", 10_000);
        opening(&usd, first, "foreign", 1_000);
        opening(&extra, today, "extra", 2_000);
        finance::store_rates(&[FxRate {
            currency: Currency::USD,
            day: first_complete,
            rate: 7_000_000,
            source: "manual".into(),
        }])
        .unwrap();
        crate::features::finance::market::reload_prices().unwrap();
        let page = PageRequest {
            offset: 0,
            limit: 8,
        };
        let general = scope(String::new(), String::new());
        let all = history(&general, AssetHistoryPeriod::All, &page, &page).unwrap();
        assert_eq!(all.from, first.to_string());
        assert_eq!(all.points.total, 102);
        assert_eq!(all.complete_days, 101);
        assert_eq!(all.trend.len(), 90);
        assert_eq!(all.trend[0].day, first_complete.to_string());
        assert_eq!(all.trend.last().unwrap().day, today.to_string());
        assert_eq!(
            all.baseline.as_ref().unwrap().day,
            first_complete.to_string()
        );
        assert_eq!(all.change_minor.as_deref(), Some("2000"));
        assert_eq!(all.gaps.total, 1);
        assert_eq!(all.gaps.items[0].from, first.to_string());
        assert_eq!(all.gaps.items[0].to, first.to_string());
        assert_eq!(all.gaps.items[0].currency.as_deref(), Some("USD"));
        assert_eq!(
            all.latest.as_ref().unwrap().net_minor.as_deref(),
            Some("19000")
        );

        // Selection is independent of both the first page and sampled chart.
        let skipped = (2..90)
            .map(|offset| {
                first
                    .checked_add(Span::new().days(offset))
                    .unwrap()
                    .to_string()
            })
            .find(|day| !all.trend.iter().any(|point| point.day == *day))
            .unwrap();
        assert!(all.cursor.is_none());
        for (day, expected) in [(skipped, Some("17000")), (first.to_string(), None)] {
            let at = Scope::Feature {
                route: "history-at".into(),
                params: BTreeMap::from([("day".into(), RouteParam::Text(day.clone()))]),
            };
            let exact = history(&at, AssetHistoryPeriod::All, &page, &page).unwrap();
            let cursor = exact.cursor.unwrap();
            assert_eq!(cursor.day, day);
            assert_eq!(cursor.net_minor.as_deref(), expected);
            assert_eq!(exact.trend, all.trend);
            assert_eq!(exact.latest, all.latest);
            assert_eq!(exact.from, all.from);
            assert_eq!(exact.to, all.to);
            let recent = history(&at, AssetHistoryPeriod::Week, &page, &page).unwrap();
            assert!(recent.cursor.is_none());
        }

        let earlier = history(
            &general,
            AssetHistoryPeriod::All,
            &PageRequest {
                offset: 100,
                limit: 8,
            },
            &page,
        )
        .unwrap();
        assert_eq!(earlier.points.items[1].status, "missing-fx");
        let ytd = history(&general, AssetHistoryPeriod::YearToDate, &page, &page).unwrap();
        assert_eq!(
            ytd.baseline.as_ref().unwrap().day,
            first_complete.to_string()
        );
        assert_eq!(ytd.change_minor.as_deref(), Some("2000"));
        let detail = breakdown(
            &general,
            AssetHistoryPeriod::YearToDate,
            &today.to_string(),
            &page,
        )
        .unwrap();
        assert_eq!(detail.status, "complete");
        assert_eq!(detail.start_minor.as_deref(), Some("17000"));
        assert_eq!(detail.change_minor.as_deref(), Some("2000"));
        assert_eq!(
            detail.contributions.as_ref().unwrap().openings_minor,
            "2000"
        );
        assert_eq!(detail.details.total, 1);
        assert_eq!(detail.details.items[0].id.as_deref(), Some("extra"));
        assert_eq!(
            detail.details.items[0].day.as_deref(),
            Some(today.to_string().as_str())
        );
        let opening_value = breakdown(
            &general,
            AssetHistoryPeriod::YearToDate,
            &first_complete.to_string(),
            &page,
        )
        .unwrap();
        assert_eq!(opening_value.status, "opening");
        let unavailable = breakdown(
            &general,
            AssetHistoryPeriod::YearToDate,
            &first.to_string(),
            &page,
        )
        .unwrap();
        assert_eq!(unavailable.status, "unavailable");
        let comparison = scope(first_complete.to_string(), today.to_string());
        let exact = history(&comparison, AssetHistoryPeriod::Comparison, &page, &page).unwrap();
        assert_eq!(exact.from, first_complete.to_string());
        assert_eq!(exact.change_minor.as_deref(), Some("2000"));
        assert!(history(&general, AssetHistoryPeriod::Comparison, &page, &page).is_err());
        let past = first.yesterday().unwrap();
        let empty = history(
            &scope(past.to_string(), past.to_string()),
            AssetHistoryPeriod::Comparison,
            &page,
            &page,
        )
        .unwrap();
        assert_eq!(empty.points.total, 0);
        assert!(empty.latest.is_none());
        assert!(
            breakdown(
                &comparison,
                AssetHistoryPeriod::Comparison,
                &first.to_string(),
                &page
            )
            .is_err()
        );
        assert!(
            action(
                &general,
                &AssetHistoryAction::HistoricalRate {
                    period: AssetHistoryPeriod::All,
                    currency: "USD".into(),
                    from: first.to_string(),
                    to: first_complete.to_string()
                }
            )
            .is_err()
        );
        assert!(
            action(
                &general,
                &AssetHistoryAction::OpenTransaction {
                    period: AssetHistoryPeriod::YearToDate,
                    end: today.to_string(),
                    id: "local".into(),
                    day: first.to_string()
                }
            )
            .is_err()
        );
        text("Asset history projection checked")
    }

    #[test]
    fn estimations_preserve_actual_long_history_and_scoped_attribution() {
        use std::time::{Duration, SystemTime};
        let at = jiff::civil::date(2026, 12, 6)
            .at(12, 0, 0, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp();
        let mut config = EngineConfig::new(Root::of::<Probe>());
        config.clock = nsh_core::time::Clock::manual(
            SystemTime::UNIX_EPOCH + Duration::from_secs(at.as_second() as u64),
        );
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Asset history projection checked").unwrap();
    }
}
