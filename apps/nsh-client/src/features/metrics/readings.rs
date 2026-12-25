//! The same dated facts supply model results, view snapshots and goal progress.
//! A window lives for one projection. Its caches never survive a data change.
use super::{Bucket, Dimension, Metric, Span, Spec, Unit};
use crate::{
    extension_host,
    features::{
        dining,
        finance::{
            catalog, ledger,
            portfolio::{allocation::Allocation, current},
        },
        health::{body_metrics, meals, measurements, wearable, weights},
        review::today_projection,
    },
    infrastructure::clock,
};
use navi_finance::{
    currency::Currency,
    performance::{self, Performance},
    review::{FlowKind, FlowTotals, flow_in},
};
use navi_health::{
    bodycomp::Algorithm,
    meal::Day,
    review::{self, Intake, Recovery},
    weight::records::trend_weight,
};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Sample {
    /// Money in minor units, ratios in tenths of a percent. JSON never rounds them.
    Exact(i128),
    Observed(f64),
}

impl Serialize for Sample {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Exact(n) => s.collect_str(n),
            Self::Observed(n) => s.serialize_f64(*n),
        }
    }
}

// The workspace uses arbitrary-precision JSON. Serde's untagged enum
// buffering loses the distinction between a decimal number and a map.
impl<'de> Deserialize<'de> for Sample {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde_json::Value;
        match Value::deserialize(d)? {
            Value::String(n) => n.parse().map(Self::Exact).map_err(serde::de::Error::custom),
            Value::Number(n) => n
                .as_f64()
                .map(Self::Observed)
                .ok_or_else(|| serde::de::Error::custom("invalid observation")),
            _ => Err(serde::de::Error::custom("invalid metric value")),
        }
    }
}

impl Sample {
    /// Exact units for comparison with a user-entered threshold. Only observed
    /// health quantities are rounded to their display precision.
    pub fn scaled(self, unit: Unit) -> Option<i128> {
        match (self, unit) {
            // A difference may compare any two checked readings, including
            // negative refunds. Leave one bit for that subtraction.
            (Self::Exact(n), Unit::Money(_) | Unit::Percent) if n.checked_mul(2).is_some() => {
                Some(n)
            }
            (Self::Observed(n), Unit::Grams | Unit::Kg) if (0.0..=i64::MAX as f64).contains(&n) => {
                Some((n * 10.).round() as i128)
            }
            (Self::Observed(n), Unit::Kcal | Unit::Seconds | Unit::Steps | Unit::Count)
                if (0.0..=i64::MAX as f64).contains(&n) =>
            {
                Some(n.round() as i128)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Valuation {
    pub cost_fallback_count: usize,
    pub oldest_quote: Option<Day>,
    pub oldest_rate: Option<Day>,
    pub quote_sources: Vec<String>,
    pub rate_sources: Vec<String>,
}

impl Valuation {
    pub fn oldest(&self) -> Option<Day> {
        self.oldest_quote.into_iter().chain(self.oldest_rate).min()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "basis", deny_unknown_fields)]
pub(crate) enum Evidence {
    Postings {
        records: usize,
    },
    Nutrition {
        logged_days: usize,
        estimated_days: usize,
        three_meal_days: usize,
        average_per_three_meal_day: Option<Sample>,
    },
    Linked {
        logged_meals: u32,
        linked_meals: u32,
        matched_meals: u32,
    },
    Activity {
        measured_days: usize,
        synced: bool,
    },
    Measurement {
        measured_days: usize,
        first: Option<Sample>,
        last: Option<Day>,
        model: Option<String>,
    },
    Events {
        recorded_days: usize,
    },
    Valuation(Valuation),
    MissingPrices {
        positions: usize,
    },
    MissingRates {
        missing_currencies: Vec<Currency>,
    },
    Performance {
        net_flow_minor: String,
        closing_minor: String,
        valuation: Valuation,
    },
    NoRecords,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Point {
    pub value: Option<Sample>,
    pub evidence: Evidence,
}

impl Point {
    pub fn unavailable() -> Self {
        Self {
            value: None,
            evidence: Evidence::Unavailable,
        }
    }
    fn empty() -> Self {
        Self {
            value: None,
            evidence: Evidence::NoRecords,
        }
    }
    pub fn valid(&self, unit: Unit) -> bool {
        self.value.is_none_or(|n| n.scaled(unit).is_some())
            && match &self.evidence {
                Evidence::Nutrition {
                    logged_days,
                    estimated_days,
                    three_meal_days,
                    average_per_three_meal_day,
                } => {
                    three_meal_days <= logged_days
                        && estimated_days <= logged_days
                        && average_per_three_meal_day.is_none_or(|v| v.scaled(unit).is_some())
                }
                Evidence::Linked {
                    logged_meals,
                    linked_meals,
                    matched_meals,
                } => matched_meals <= linked_meals && linked_meals <= logged_meals,
                Evidence::Measurement { first, model, .. } => {
                    first.is_none_or(|v| v.scaled(unit).is_some())
                        && model.as_ref().is_none_or(|m| m.len() <= 256)
                }
                Evidence::MissingRates { missing_currencies } => {
                    missing_currencies.len() <= Currency::ALL.len() && self.value.is_none()
                }
                Evidence::MissingPrices { positions } => *positions > 0 && self.value.is_none(),
                Evidence::Performance {
                    net_flow_minor,
                    closing_minor,
                    ..
                } => {
                    net_flow_minor.parse::<i128>().is_ok() && closing_minor.parse::<i128>().is_ok()
                }
                Evidence::Unavailable | Evidence::NoRecords => self.value.is_none(),
                _ => true,
            }
    }
    pub fn valuation(&self) -> Option<&Valuation> {
        match &self.evidence {
            Evidence::Valuation(v) | Evidence::Performance { valuation: v, .. } => Some(v),
            _ => None,
        }
    }

    pub fn estimated(&self) -> bool {
        matches!(self.evidence,Evidence::Nutrition{estimated_days,..} if estimated_days>0)
            || self.valuation().is_some_and(|v| v.cost_fallback_count > 0)
    }

    pub fn stale(&self, span: Span) -> bool {
        self.valuation()
            .and_then(Valuation::oldest)
            .is_some_and(|d| i64::from(span.to.days_since(d)) > super::FRESH_DAYS)
    }

    pub fn covered(&self, span: Span) -> bool {
        if self.value.is_none() {
            return false;
        }
        match self.evidence {
            Evidence::Nutrition {
                three_meal_days, ..
            } => three_meal_days == span.days() as usize,
            Evidence::Linked {
                logged_meals,
                linked_meals,
                ..
            } => logged_meals == linked_meals,
            Evidence::Activity {
                measured_days,
                synced,
            } => synced && measured_days == span.days() as usize,
            Evidence::Valuation(ref v)
            | Evidence::Performance {
                valuation: ref v, ..
            } => v.cost_fallback_count == 0,
            _ => true,
        }
    }

    pub fn comparable(&self, other: &Self, current: Span, previous: Span) -> bool {
        if !self.covered(current)
            || !other.covered(previous)
            || self.stale(current)
            || other.stale(previous)
        {
            return false;
        }
        match (&self.evidence, &other.evidence) {
            (Evidence::Measurement { model: a, .. }, Evidence::Measurement { model: b, .. }) => {
                a == b
            }
            _ => true,
        }
    }
}

struct Observations {
    averages: Recovery,
    steps: usize,
    sleep: usize,
    synced: bool,
}

/// Short-lived, local to a single render or tool call. Multiple allocation
/// targets, for example, all read the same closing balance and FX inputs.
#[derive(Default)]
pub(crate) struct Windows(std::collections::BTreeMap<(Day, Day, Currency), Window>);

impl Windows {
    pub fn get(&mut self, span: Span, spec: &Spec) -> &Window {
        let currency = spec.currency.unwrap_or_default();
        self.0
            .entry((span.from, span.to, currency))
            .or_insert_with(|| Window::new(span, currency))
    }

    pub fn point(&mut self, span: Span, spec: &Spec) -> Point {
        self.get(span, spec)
            .read(spec)
            .unwrap_or_else(|_| Point::unavailable())
    }
}

pub(crate) struct Window {
    pub span: Span,
    intake: OnceCell<(Intake, usize)>,
    observations: OnceCell<Observations>,
    portfolio: OnceCell<Result<current::Overview, String>>,
    allocation: OnceCell<Result<Allocation, String>>,
    performance: OnceCell<Option<Performance>>,
    flows: [OnceCell<FlowTotals>; 2],
    meals: OnceCell<Result<dining::report::Snapshot, String>>,
    currency: Currency,
}

impl Window {
    pub fn new(span: Span, currency: Currency) -> Self {
        Self {
            span,
            currency,
            intake: OnceCell::new(),
            observations: OnceCell::new(),
            portfolio: OnceCell::new(),
            allocation: OnceCell::new(),
            performance: OnceCell::new(),
            flows: Default::default(),
            meals: OnceCell::new(),
        }
    }

    fn entries<'a>(
        &self,
        entries: &'a [navi_finance::journal::Transaction],
    ) -> &'a [navi_finance::journal::Transaction] {
        let start = entries.partition_point(|t| t.at.date() < self.span.from.0);
        let end = entries.partition_point(|t| t.at.date() <= self.span.to.0);
        &entries[start..end]
    }

    fn flow(&self, kind: FlowKind) -> &FlowTotals {
        self.flows[usize::from(kind == FlowKind::Income)].get_or_init(|| {
            let entries = ledger::transactions_snapshot();
            flow_in(
                self.entries(&entries),
                self.span.from.0,
                self.span.to.0,
                self.currency,
                kind,
            )
        })
    }

    fn food(&self, metric: Metric) -> Point {
        let (i, estimated_days) = self.intake.get_or_init(|| {
            let index = meals::summaries_snapshot();
            let summaries: Vec<_> = index
                .range(self.span.from..=self.span.to)
                .map(|(_, s)| *s)
                .collect();
            let estimated = summaries
                .iter()
                .filter(|summary| summary.coverage.includes_estimates())
                .count();
            (review::intake(&summaries), estimated)
        });
        let select = |n| metric.nutrient(n);
        Point {
            value: i.logged_average.and_then(select).map(Sample::Observed),
            evidence: Evidence::Nutrition {
                logged_days: i.logged_days,
                estimated_days: *estimated_days,
                three_meal_days: i.three_meal_days,
                average_per_three_meal_day: i
                    .three_meal_average
                    .and_then(select)
                    .map(Sample::Observed),
            },
        }
    }

    fn activity(&self, metric: Metric) -> Point {
        let observed = self.observations.get_or_init(|| {
            let index = wearable::snapshot();
            let days: Vec<_> = index
                .range(self.span.from..=self.span.to)
                .map(|(_, d)| d.clone())
                .collect();
            Observations {
                averages: review::recovery(&days),
                steps: days.iter().filter(|d| d.steps.is_some()).count(),
                sleep: days.iter().filter(|d| d.sleep_seconds.is_some()).count(),
                synced: wearable::is_range_covered(self.span.from, self.span.to),
            }
        });
        let (value, measured_days) = if metric == Metric::Steps {
            (observed.averages.steps, observed.steps)
        } else {
            (observed.averages.sleep_seconds, observed.sleep)
        };
        Point {
            value: value.map(Sample::Observed),
            evidence: Evidence::Activity {
                measured_days,
                synced: observed.synced,
            },
        }
    }

    fn body(&self, metric: Metric) -> Point {
        let end = self.span.to;
        if metric == Metric::BodyFat {
            let evidence = measurements::evidence_snapshot();
            let metrics = body_metrics::snapshot();
            let mut valid = metrics
                .iter()
                .rev()
                .filter(|m| self.span.contains(m.day))
                .filter_map(|m| {
                    let fat = evidence.composition(m.day, Some(m.metrics.clone()))?;
                    let model = Algorithm::from_model_id(&fat.model)
                        .map_or(fat.model, |a| a.id().to_owned());
                    Some((m.day, model, fat.body_fat_percent))
                });
            let Some((day, model, value)) = valid.next() else {
                return Point::empty();
            };
            let (measured_days, first) = valid
                .filter(|(_, id, _)| *id == model)
                .fold((1, value), |(n, _), (_, _, fat)| (n + 1, fat));
            let sample = |fat: f64| Sample::Exact((fat * 10.).round() as i128);
            return Point {
                value: Some(sample(value)),
                evidence: Evidence::Measurement {
                    measured_days,
                    first: Some(sample(first)),
                    last: Some(day),
                    model: Some(model),
                },
            };
        }
        let weights = weights::snapshot();
        let from = if metric == Metric::WeightTrend {
            end.plus_days(-6)
        } else {
            self.span.from
        };
        let rows = &weights
            [weights.partition_point(|w| w.day < from)..weights.partition_point(|w| w.day <= end)];
        let value = if metric == Metric::WeightTrend {
            trend_weight(rows, end)
        } else {
            rows.last().map(|w| w.kg)
        };
        Point {
            value: value.map(Sample::Observed),
            evidence: Evidence::Measurement {
                measured_days: rows.len(),
                first: if metric == Metric::WeightTrend {
                    None
                } else {
                    rows.first().map(|w| Sample::Observed(w.kg))
                },
                last: rows.last().map(|w| w.day),
                model: None,
            },
        }
    }

    pub fn portfolio(&self) -> Result<&current::Overview, String> {
        self.portfolio
            .get_or_init(|| {
                current::compute(
                    &ledger::transactions_snapshot(),
                    &ledger::holdings_snapshot(),
                    &ledger::rates_snapshot(),
                    &ledger::checks_snapshot(),
                    self.span.to.0,
                )
            })
            .as_ref()
            .map_err(|_| "analysis_unavailable".to_owned())
    }
    pub fn allocation(&self) -> Result<&Allocation, String> {
        self.allocation
            .get_or_init(|| {
                let p = self.portfolio()?;
                let bindings = catalog::bindings();
                Allocation::from_values(
                    &p.balances,
                    &p.positions.open,
                    &ledger::rates_snapshot(),
                    &ledger::purposes_snapshot(),
                    self.span.to.0,
                    |id| bindings.iter().find(|b| b.security == id),
                )
            })
            .as_ref()
            .map_err(|_| "analysis_unavailable".to_owned())
    }

    fn closing(&self, bucket: Option<&Bucket>) -> Result<Point, String> {
        let p = self.portfolio()?;
        if !p.has_values {
            return Ok(Point::empty());
        }
        let (value, missing_currencies) = if let Some(bucket) = bucket {
            let allocation = self.allocation()?;
            let slices = match bucket.dimension {
                Dimension::Type => &allocation.by_type,
                Dimension::Currency => &allocation.by_currency,
                Dimension::Market => &allocation.by_market,
            };
            let share = slices
                .iter()
                .find(|s| s.key.id() == bucket.key)
                .map_or(0, |s| s.share_tenths);
            (
                (allocation.total_cny > 0).then_some(i128::from(share)),
                allocation.excluded_currencies.clone(),
            )
        } else {
            (
                Some(i128::from(p.net.net)),
                p.excluded.keys().copied().collect(),
            )
        };
        if !missing_currencies.is_empty() {
            return Ok(Point {
                value: None,
                evidence: Evidence::MissingRates { missing_currencies },
            });
        }
        Ok(Point {
            value: value.map(Sample::Exact),
            evidence: Evidence::Valuation(self.valuation(p, true)),
        })
    }

    fn valuation(&self, p: &current::Overview, include_cash: bool) -> Valuation {
        let prices = crate::features::finance::market::PriceSources::current();
        let mut quote_sources = std::collections::BTreeSet::new();
        let mut rate_sources = std::collections::BTreeSet::new();
        let oldest_quote = p
            .positions
            .open
            .iter()
            .filter_map(|(_, p)| {
                p.quote.as_ref().map(|q| {
                    if let Some(source) = prices.source(q) {
                        quote_sources.insert(source.provider());
                    }
                    Day(q.day)
                })
            })
            .min();
        let rates = ledger::rates_snapshot();
        let oldest_rate = Currency::ALL
            .into_iter()
            .filter(|&c| {
                c != Currency::CNY
                    && (include_cash
                        && p.balances
                            .iter()
                            .any(|(a, &n)| n != 0 && a.is_cash() && a.currency() == c)
                        || p.positions.open.iter().any(|(s, _)| s.currency() == c))
            })
            .filter_map(|c| {
                navi_finance::currency::rate_in(&rates, c, self.span.to.0).map(|r| {
                    rate_sources.insert(r.source);
                    Day(r.day)
                })
            })
            .min();
        Valuation {
            cost_fallback_count: p.at_cost.len(),
            oldest_quote,
            oldest_rate,
            quote_sources: quote_sources.into_iter().collect(),
            rate_sources: rate_sources.into_iter().collect(),
        }
    }

    fn investment(&self, metric: Metric) -> Result<Point, String> {
        let closing = self.portfolio()?;
        // Unlike the balance sheet, returns include securities only and
        // cannot use cost in place of a missing closing price.
        let missing_currencies = &closing.holdings_subtotal.excluded_currencies;
        if !missing_currencies.is_empty() {
            return Ok(Point {
                value: None,
                evidence: Evidence::MissingRates {
                    missing_currencies: missing_currencies.clone(),
                },
            });
        }
        if !closing.at_cost.is_empty() {
            return Ok(Point {
                value: None,
                evidence: Evidence::MissingPrices {
                    positions: closing.at_cost.len(),
                },
            });
        }
        let p = self.performance.get_or_init(|| {
            performance::calculate(
                &ledger::holdings_snapshot(),
                &ledger::rates_snapshot(),
                self.span.from.0.yesterday().ok()?,
                self.span.to.0,
            )
        });
        let Some(p) = p else {
            return Ok(Point::unavailable());
        };
        let amount = match metric {
            Metric::Profit => &p.profit_minor,
            Metric::Return => &p.twr_tenths,
            _ => &p.drawdown_tenths,
        };
        Ok(Point {
            value: amount.parse().ok().map(Sample::Exact),
            evidence: Evidence::Performance {
                net_flow_minor: p.net_flow_minor.clone(),
                closing_minor: p.closing_minor.clone(),
                valuation: self.valuation(closing, false),
            },
        })
    }

    fn dining(&self) -> Result<&dining::report::Snapshot, String> {
        self.meals
            .get_or_init(|| dining::report::Snapshot::capture(self.span.from, self.span.to))
            .as_ref()
            .map_err(|_| "analysis_unavailable".to_owned())
    }

    fn meal_cost(metric: Metric, costs: &dining::report::Costs) -> Point {
        let amount = match metric {
            Metric::Coverage if costs.logged > 0 => Some(
                (i128::from(costs.linked) * 1000 + i128::from(costs.logged) / 2)
                    / i128::from(costs.logged),
            ),
            _ if costs.matched == 0 => None,
            Metric::CostPerMeal => costs.mean(),
            Metric::DeliveryCost => Some(costs.delivered),
            _ => Some(costs.amount),
        };
        Point {
            value: amount.map(Sample::Exact),
            evidence: Evidence::Linked {
                logged_meals: costs.logged,
                linked_meals: costs.linked,
                matched_meals: costs.matched,
            },
        }
    }

    /// Dates are implicit in the ordered series. Include missing slots so a
    /// touch never jumps over an unobserved day. Share one dining snapshot.
    pub fn series(&self, spec: &Spec) -> Result<Vec<Option<Sample>>, String> {
        if !spec.metric.daily() || !(1..=90).contains(&self.span.days()) {
            return Err("invalid_date_range".into());
        }
        if spec.metric.domain() == super::Domain::Dining {
            let costs = self
                .dining()?
                .daily_costs(self.currency, spec.onsite_merchant.as_deref());
            return Ok((0..self.span.days())
                .map(|i| {
                    costs
                        .get(&self.span.from.plus_days(i))
                        .and_then(|c| Self::meal_cost(spec.metric, c).value)
                })
                .collect());
        }
        // Keep body-fat charts on one algorithm, exactly like their
        // comparisons. A switch is a gap, not a measured jump.
        let model = if spec.metric == Metric::BodyFat {
            match self.body(Metric::BodyFat).evidence {
                Evidence::Measurement { model, .. } => model,
                _ => None,
            }
        } else {
            None
        };
        (0..self.span.days())
            .map(|i| {
                let day = self.span.from.plus_days(i);
                let window = Self::new(Span { from: day, to: day }, self.currency);
                let point = window.read(spec)?;
                if let Evidence::Measurement {
                    model: ref method, ..
                } = point.evidence
                    && method != &model
                {
                    return Ok(None);
                }
                Ok(point.value)
            })
            .collect()
    }

    fn budget(&self) -> Point {
        if self.span.to != clock::today() {
            return Point::unavailable();
        }
        let entries = ledger::transactions_snapshot();
        let Some(budget) = today_projection::budget_pace(
            &entries,
            self.span.to,
            ledger::monthly_budget(),
            extension_host::storage::publications::budget_reserve(),
        ) else {
            return Point::unavailable();
        };
        let spent = flow_in(
            &entries,
            self.span.to.0,
            self.span.to.0,
            Currency::CNY,
            FlowKind::Spending,
        );
        let left = budget
            .allowance_minor
            .parse::<i128>()
            .ok()
            .zip(budget.paid_today_minor.parse::<i128>().ok())
            .map(|(allowance, paid)| allowance - spent.total + paid);
        Point {
            value: left.map(Sample::Exact),
            evidence: Evidence::Postings {
                records: spent.records,
            },
        }
    }

    pub fn read(&self, spec: &Spec) -> Result<Point, String> {
        use Metric::*;
        if !spec.valid() || spec.currency.is_some_and(|c| c != self.currency) {
            return Err("invalid_tool_arguments".into());
        }
        if !spec.available() {
            return Ok(Point::unavailable());
        }
        let metric = spec.metric;
        Ok(match metric {
            Spending | Income | Savings => {
                let flow = self.flow(if metric == Income {
                    FlowKind::Income
                } else {
                    FlowKind::Spending
                });
                let (value, records) = if let Some(account) = &spec.expense_category {
                    let value = flow
                        .categories
                        .iter()
                        .find(|(name, _)| name == account.as_str())
                        .map(|(_, v)| *v);
                    let count = self
                        .entries(&ledger::transactions_snapshot())
                        .iter()
                        .filter(|t| t.postings.iter().any(|p| p.account == *account))
                        .count();
                    (value, count)
                } else if metric == Savings {
                    let income = self.flow(FlowKind::Income);
                    let count = income.records + flow.records;
                    ((count > 0).then_some(income.total - flow.total), count)
                } else {
                    ((flow.records > 0).then_some(flow.total), flow.records)
                };
                Point {
                    value: value.map(Sample::Exact),
                    evidence: Evidence::Postings { records },
                }
            }
            Budget => self.budget(),
            NetWorth | Allocation => self.closing(spec.allocation.as_ref())?,
            Profit | Return | Drawdown => self.investment(metric)?,
            Energy | Protein | Carbs | Fat => self.food(metric),
            Weight | WeightTrend | BodyFat => self.body(metric),
            Steps | Sleep => self.activity(metric),
            Frequency => {
                let tracker = spec.event.as_ref().ok_or("invalid_tool_arguments")?;
                let dates = extension_host::event_dates(
                    &tracker.extension,
                    &tracker.tracker,
                    self.span.from,
                    self.span.to,
                );
                let count = dates.len();
                let recorded_days = dates
                    .into_iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                Point {
                    value: (count > 0).then_some(Sample::Observed(count as f64)),
                    evidence: Evidence::Events { recorded_days },
                }
            }
            PersonalCost | CostPerMeal | DeliveryCost | Coverage => Self::meal_cost(
                metric,
                &self
                    .dining()?
                    .costs(self.currency, spec.onsite_merchant.as_deref()),
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_readings_keep_exact_money_separate_from_observed_decimals() {
        let money = Sample::Exact(9_007_199_254_740_993);
        let exact = serde_json::to_string(&money).unwrap();
        assert_eq!(exact, "\"9007199254740993\"");
        assert_eq!(serde_json::from_str::<Sample>(&exact).unwrap(), money);
        assert!(money.scaled(Unit::Kg).is_none());
        let point = Point {
            value: Some(Sample::Observed(125.75)),
            evidence: Evidence::Nutrition {
                logged_days: 3,
                estimated_days: 1,
                three_meal_days: 2,
                average_per_three_meal_day: Some(Sample::Observed(130.5)),
            },
        };
        let raw = serde_json::to_string(&point).unwrap();
        assert_eq!(serde_json::from_str::<Point>(&raw).unwrap(), point);
        assert!(point.valid(Unit::Grams));
        assert!(!point.valid(Unit::Money(Currency::CNY)));
    }

    #[test]
    fn unsynced_activity_and_different_body_models_are_not_comparable() {
        let day: Day = "2026-02-28".parse().unwrap();
        let span = Span { from: day, to: day };
        let steps = Point {
            value: Some(Sample::Observed(8900.)),
            evidence: Evidence::Activity {
                measured_days: 1,
                synced: false,
            },
        };
        assert!(!steps.covered(span));
        let fat = |model: &str| Point {
            value: Some(Sample::Exact(195)),
            evidence: Evidence::Measurement {
                measured_days: 1,
                last: Some(day),
                first: Some(Sample::Exact(195)),
                model: Some(model.into()),
            },
        };
        assert!(fat("a").comparable(&fat("a"), span, span));
        assert!(!fat("a").comparable(&fat("b"), span, span));
    }
}
