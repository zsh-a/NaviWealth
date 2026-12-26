//! A target binds one unit and one source. Progress is a projection of confirmed
//! facts, never a counter incremented by a tool or a notification.
use crate::{
    features::{
        metrics::{Bucket, Evidence, Metric, Point, Span, Spec, Unit, Window, Windows},
        settings::preferences,
    },
    i18n::catalog::copy,
};
use navi_finance::currency::Currency;
use navi_health::{
    meal::Day,
    review::{self, Period, WeekStart},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cycle {
    Once,
    Day,
    Week,
    Month,
}

impl Cycle {
    pub fn title(self) -> &'static str {
        match self {
            Self::Once => copy("One time", "一次性"),
            Self::Day => copy("Daily", "每天"),
            Self::Week => copy("Weekly", "每周"),
            Self::Month => copy("Monthly", "每月"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Reach,
    Limit,
    Minimum,
    Range,
    Frequency,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Reach => copy("Reach", "达到"),
            Self::Limit => copy("At most", "上限"),
            Self::Minimum => copy("At least", "下限"),
            Self::Range => copy("Range", "区间"),
            Self::Frequency => copy("Frequency", "频次"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Active,
    Paused,
    Completed,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub title: String,
    pub spec: Spec,
    pub kind: Kind,
    pub cycle: Cycle,
    /// Minor currency units, tenths of kg/g/percent, or whole counts/kcal/seconds.
    pub value: i64,
    pub upper: Option<i64>,
    pub start: Option<Day>,
    pub deadline: Option<Day>,
    pub state: State,
    /// Captured for a one-time goal, so a subsequent crossing doesn't reverse its direction.
    pub baseline: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub id: String,
    pub revision: u32,
    pub effective: Option<Day>,
    pub plan: Plan,
}

/// Native target values are projected from their original settings, even
/// after an independent edit or a restore that keeps the phone's preferences.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Native {
    Budget,
    Energy,
    Weight,
    Allocation(Bucket),
}

impl Native {
    pub fn id(&self) -> String {
        match self {
            Self::Budget => "monthly-budget".into(),
            Self::Energy => "daily-energy".into(),
            Self::Weight => "weight".into(),
            Self::Allocation(b) => format!("allocation-{}-{}", b.dimension.key(), b.key),
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Budget => copy("Monthly budget", "每月预算"),
            Self::Energy => copy("Daily energy goal", "每日热量目标"),
            Self::Weight => copy("Weight goal", "目标体重"),
            Self::Allocation(_) => copy("Allocation target", "配置目标"),
        }
    }
    pub fn plan(&self, value: i64) -> Plan {
        let (metric, kind, cycle) = match self {
            Self::Budget => (Metric::Spending, Kind::Limit, Cycle::Month),
            Self::Energy => (Metric::Energy, Kind::Limit, Cycle::Day),
            Self::Weight => (Metric::Weight, Kind::Reach, Cycle::Once),
            Self::Allocation(_) => (Metric::Allocation, Kind::Range, Cycle::Day),
        };
        let mut spec = Spec::new(metric);
        if let Self::Allocation(bucket) = self {
            spec.allocation = Some(bucket.clone());
        }
        Plan {
            spec,
            kind,
            cycle,
            value,
            upper: (kind == Kind::Range).then_some(value),
            title: String::new(),
            start: None,
            deadline: None,
            state: State::Active,
            baseline: None,
        }
    }
}

impl Plan {
    pub fn native(&self) -> Option<Native> {
        match self.spec.metric {
            Metric::Spending
                if self.cycle == Cycle::Month
                    && self.kind == Kind::Limit
                    && self.spec.currency == Some(Currency::CNY)
                    && self.spec.expense_category.is_none() =>
            {
                Some(Native::Budget)
            }
            Metric::Energy if self.kind == Kind::Limit && self.cycle == Cycle::Day => {
                Some(Native::Energy)
            }
            Metric::Weight if self.kind == Kind::Reach => Some(Native::Weight),
            Metric::Allocation if self.upper == Some(self.value) => {
                self.spec.allocation.clone().map(Native::Allocation)
            }
            _ => None,
        }
    }

    pub fn label(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        match self.native() {
            Some(Native::Budget) => Native::Budget.label().into(),
            _ => self.spec.title(),
        }
    }

    pub(crate) fn condition(&self) -> String {
        if matches!(self.native(), Some(Native::Allocation(_))) {
            return format!("{} {}", copy("Target", "目标"), self.target());
        }
        let kind = self.kind.title();
        let avg = if self.cycle != Cycle::Day && self.spec.metric.daily_average() {
            copy("Daily mean · ", "日均")
        } else {
            ""
        };
        if crate::i18n::s().lang == navi_health::recognition::Lang::Zh {
            let how = match self.kind {
                Kind::Reach => "达到",
                Kind::Limit => "不超过",
                Kind::Minimum | Kind::Frequency => "至少",
                Kind::Range => "目标",
            };
            return if self.kind == Kind::Reach {
                format!("{avg}{how} {}", self.target())
            } else {
                format!("{}{avg}{how} {}", self.cycle.title(), self.target())
            };
        }
        format!("{} · {avg}{kind} {}", self.cycle.title(), self.target())
    }

    pub fn target(&self) -> String {
        let unit = self.spec.unit();
        let value = unit.display(i128::from(self.value));
        match self.upper {
            Some(v) if v != self.value => format!("{value} – {}", unit.display(i128::from(v))),
            _ => value,
        }
    }

    pub fn allows_initial(&self) -> bool {
        self.kind == Kind::Reach
            && matches!(
                self.spec.metric,
                Metric::Weight
                    | Metric::WeightTrend
                    | Metric::NetWorth
                    | Metric::BodyFat
                    | Metric::Allocation
            )
    }
    pub fn overlaps(&self, other: &Self) -> bool {
        self.state == State::Active
            && other.state == State::Active
            && self.spec == other.spec
            && self.kind == other.kind
            && self.native() == other.native()
            && self.cycle == other.cycle
            && self.start.zip(other.deadline).is_none_or(|(s, d)| s <= d)
            && other.start.zip(self.deadline).is_none_or(|(s, d)| s <= d)
    }

    /// Bounds are expressed in the same exact units used by the tool and form.
    pub(super) fn limits(&self) -> std::ops::RangeInclusive<i64> {
        use navi_health::weight::records::{MAX_KG, MIN_KG};
        match self.native() {
            Some(Native::Budget) => return navi_finance::repository::BUDGET_RANGE,
            Some(Native::Energy) => {
                return (*preferences::GOAL_RANGE.start() as i64)
                    ..=(*preferences::GOAL_RANGE.end() as i64);
            }
            _ => {}
        }
        let high = match self.spec.unit() {
            Unit::Kg => return (MIN_KG as i64 * 10)..=(MAX_KG as i64 * 10),
            Unit::Percent => 1000,
            Unit::Grams | Unit::Kcal => 100_000,
            Unit::Seconds => 86_400,
            Unit::Steps => 1_000_000,
            Unit::Count => 10_000,
            Unit::Money(_) => 1_000_000_000_000_000,
        };
        let low = if self.kind == Kind::Range { 0 } else { 1 };
        low..=high
    }

    pub(super) fn valid_initial(&self, value: i64) -> bool {
        self.allows_initial()
            && match self.spec.unit() {
                Unit::Kg => self.limits().contains(&value),
                Unit::Percent => (0..=1000).contains(&value),
                _ => value.unsigned_abs() <= 1_000_000_000_000_000_000,
            }
    }

    pub(super) fn valid_title(&self) -> bool {
        self.title == self.title.trim()
            && self.title.chars().count() <= 60
            && !self.title.chars().any(char::is_control)
    }

    pub fn valid(&self) -> bool {
        self.spec.valid()
            && self.valid_title()
            && self.start.zip(self.deadline).is_none_or(|(a, b)| a <= b)
            && self.spec.metric.can_target()
            && self.limits().contains(&self.value)
            && self
                .upper
                .is_none_or(|v| v >= self.value && self.limits().contains(&v))
            && (self.upper.is_some() == (self.kind == Kind::Range))
            && ((self.kind == Kind::Reach) == (self.cycle == Cycle::Once))
            && ((self.kind == Kind::Frequency) == (self.spec.metric == Metric::Frequency))
            && self.baseline.is_none_or(|v| self.valid_initial(v))
            && (self.state != State::Completed || self.cycle == Cycle::Once)
            && (!matches!(self.native(), Some(Native::Allocation(_))) || self.cycle == Cycle::Day)
    }

    pub fn active(&self, today: Day) -> bool {
        self.state == State::Active
            && self.start.is_none_or(|d| d <= today)
            && self.deadline.is_none_or(|d| today <= d)
    }
    pub fn initial(&self, day: Day) -> Option<i64> {
        if !self.allows_initial() || self.start.is_some_and(|d| d > day) {
            return None;
        }
        let to = self.start.unwrap_or(day);
        let span = Span {
            from: to.plus_days(-89),
            to,
        };
        let point = Window::new(span, self.spec.currency.unwrap_or_default())
            .read(&self.spec)
            .ok()?;
        if point.stale(span) || !point.covered(span) {
            return None;
        }
        point.value?.scaled(self.spec.unit())?.try_into().ok()
    }
    pub fn status(&self, day: Day) -> &'static str {
        match self.state {
            State::Paused => copy("Paused", "已暂停"),
            State::Archived => copy("Archived", "已归档"),
            State::Completed => copy("Completed", "已完成"),
            State::Active if self.deadline.is_some_and(|d| d < day) => copy("Expired", "已到期"),
            State::Active if self.start.is_some_and(|d| d > day) => copy("Upcoming", "未开始"),
            State::Active => self.cycle.title(),
        }
    }
}

impl Goal {
    pub fn valid(&self) -> bool {
        self.plan.valid()
            && (self.revision == 0) == self.effective.is_none()
            && match self.plan.native() {
                Some(n) => n.id() == self.id,
                None => {
                    self.revision > 0
                        && self.id.starts_with("goal-")
                        && self.id.len() <= 100
                        && self
                            .id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                }
            }
    }
    pub fn span(&self, day: Day, week: WeekStart) -> Option<Span> {
        if self.effective.is_some_and(|d| d > day) {
            return None;
        }
        let as_of = if self.plan.state == State::Active {
            day
        } else {
            self.effective.unwrap_or(day)
        };
        let plan = &self.plan;
        let to = plan.deadline.map_or(as_of, |d| d.min(as_of));
        // A target set in Settings has no explicit start. Its first weigh-in
        // must remain the baseline on later days, even after crossing it.
        let first = match plan.cycle {
            Cycle::Once => plan.start.or(self.effective).unwrap_or(to),
            Cycle::Day => to,
            Cycle::Week => review::period_days_starting(Period::Week, to, 0, week)[0],
            Cycle::Month => Day(to.0.first_of_month()),
        };
        let from = plan.start.map_or(first, |s| s.max(first));
        (from <= to).then_some(Span { from, to })
    }

    pub fn progress(&self, day: Day) -> Option<Progress> {
        self.progress_in(day, &mut Windows::default())
    }

    pub fn progress_in(&self, day: Day, windows: &mut Windows) -> Option<Progress> {
        let span = self.span(day, crate::i18n::s().week_start())?;
        Some(self.measure(span, windows.point(span, &self.plan.spec)))
    }

    pub fn measure(&self, span: Span, point: Point) -> Progress {
        let plan = &self.plan;
        let amount = point.value.and_then(|v| v.scaled(plan.spec.unit()));
        let reliable = !point.stale(span)
            && match point.evidence {
                Evidence::Measurement { last, .. } => {
                    last == Some(span.to) || plan.spec.metric == Metric::WeightTrend
                }
                Evidence::Linked { .. } if plan.spec.metric == Metric::Coverage => true,
                _ => point.covered(span),
            };
        let target = i128::from(plan.value);
        // When a goal predates the first weigh-in, use that observation as
        // the start, never the most recent one after crossing the target.
        let baseline = plan
            .baseline
            .map(i128::from)
            .or_else(|| match point.evidence {
                Evidence::Measurement { first, .. } => first?.scaled(plan.spec.unit()),
                _ => None,
            });
        let met = amount.filter(|_| reliable).and_then(|v| match plan.kind {
            Kind::Minimum | Kind::Frequency => Some(v >= target),
            Kind::Limit => Some(v <= target),
            Kind::Range => Some(v >= target && v <= i128::from(plan.upper?)),
            Kind::Reach => match baseline {
                Some(initial) if initial > target => Some(v <= target),
                None if matches!(
                    plan.spec.metric,
                    Metric::Weight | Metric::WeightTrend | Metric::BodyFat
                ) =>
                {
                    (v == target).then_some(true)
                }
                _ => Some(v >= target),
            },
        });
        Progress { span, point, met }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    pub span: Span,
    pub point: Point,
    pub met: Option<bool>,
}

impl Progress {
    pub fn amount(&self, unit: Unit) -> Option<i128> {
        self.point.value.and_then(|v| v.scaled(unit))
    }

    pub(crate) fn difference(&self, plan: &Plan) -> Option<String> {
        let unit = plan.spec.unit();
        let current = self.amount(unit)?;
        let lower = i128::from(plan.value);
        let upper = i128::from(plan.upper.unwrap_or(plan.value));
        let (label, gap) = match plan.kind {
            Kind::Limit if current > upper => (copy("Over by", "超出"), current - upper),
            Kind::Limit => (copy("Left", "剩余"), upper - current),
            Kind::Minimum | Kind::Frequency if current < lower => {
                (copy("To go", "还差"), lower - current)
            }
            Kind::Range if lower == upper && current < lower => {
                (copy("Below target by", "低于目标"), lower - current)
            }
            Kind::Range if lower == upper && current > upper => {
                (copy("Above target by", "高于目标"), current - upper)
            }
            Kind::Range if current < lower => (copy("Below by", "低于区间"), lower - current),
            Kind::Range if current > upper => (copy("Above by", "高于区间"), current - upper),
            Kind::Reach if self.met != Some(true) => {
                (copy("Difference", "相差"), (lower - current).abs())
            }
            Kind::Range if self.met == Some(true) => {
                return Some(copy("In range", "区间内").into());
            }
            _ if self.met == Some(true) => return Some(copy("Reached", "已达到").into()),
            _ => return None,
        };
        let gap = if unit == Unit::Percent {
            format!(
                "{} {}",
                unit.display(gap).trim_end_matches('%'),
                copy("pp", "个百分点")
            )
        } else {
            unit.display(gap)
        };
        Some(format!("{label} {gap}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::metrics::Sample;
    fn goal(plan: Plan) -> Goal {
        Goal {
            revision: 1,
            id: plan
                .native()
                .map_or_else(|| "goal-test".to_owned(), |n| n.id()),
            effective: Some("2026-01-01".parse().unwrap()),
            plan,
        }
    }
    #[test]
    fn cycles_roll_over_and_never_count_partial_intake_as_failure() {
        let mut plan = Native::Budget.plan(150000);
        plan.start = Some("2026-01-22".parse().unwrap());
        let feb = "2026-02-01".parse::<Day>().unwrap();
        let jan = feb.plus_days(-1);
        let month = |day| goal(plan.clone()).span(day, WeekStart::Monday).unwrap();
        assert_eq!(month(jan).days(), 10);
        assert_eq!(month(feb).days(), 1);
        plan.cycle = Cycle::Week;
        let weekly = goal(plan.clone());
        assert_eq!(weekly.span(feb, WeekStart::Monday).unwrap().days(), 7);
        assert_eq!(weekly.span(feb, WeekStart::Sunday).unwrap().days(), 1);
        plan.cycle = Cycle::Day;
        plan.spec = Spec::new(Metric::Protein);
        plan.kind = Kind::Minimum;
        plan.value = 1300;
        plan.deadline = Some(feb);
        let g = goal(plan);
        assert!(g.valid());
        assert!(!g.plan.active(feb.plus_days(1)));
        let reading = |total, complete: bool| {
            g.measure(
                Span { from: feb, to: feb },
                Point {
                    value: Some(Sample::Observed(total)),
                    evidence: Evidence::Nutrition {
                        logged_days: 1,
                        estimated_days: 0,
                        three_meal_days: usize::from(complete),
                        average_per_three_meal_day: complete.then_some(Sample::Observed(total)),
                    },
                },
            )
        };
        assert_eq!(reading(10., false).met, None);
        assert_eq!(reading(129.9, true).met, Some(false));
        assert_eq!(reading(130., true).met, Some(true));
    }

    #[test]
    fn a_weight_target_set_before_the_first_measurement_keeps_its_direction() {
        let weight = goal(Native::Weight.plan(630));
        let start = weight.effective.unwrap();
        let day = start.plus_days(14);
        let span = weight.span(day, WeekStart::Monday).unwrap();
        assert_eq!(
            span,
            Span {
                from: start,
                to: day
            }
        );
        let progress = weight.measure(
            span,
            Point {
                value: Some(Sample::Observed(62.8)),
                evidence: Evidence::Measurement {
                    measured_days: 2,
                    first: Some(Sample::Observed(66.3)),
                    last: Some(day),
                    model: None,
                },
            },
        );
        assert_eq!(progress.met, Some(true));
    }

    #[test]
    fn goal_directions_and_valuation_quality_do_not_invert_success() {
        let day = "2026-02-22".parse().unwrap();
        let span = Span { from: day, to: day };
        let mut p = Native::Weight.plan(630);
        p.baseline = Some(663);
        let weight = goal(p);
        let measure = |n| {
            weight
                .measure(
                    span,
                    Point {
                        value: Some(Sample::Observed(n)),
                        evidence: Evidence::Measurement {
                            measured_days: 1,
                            first: Some(Sample::Observed(n)),
                            last: Some(day),
                            model: None,
                        },
                    },
                )
                .met
        };
        assert_eq!(measure(63.1), Some(false));
        assert_eq!(measure(62.8), Some(true));
        let budget = goal(Native::Budget.plan(100));
        let spend = |n| {
            budget
                .measure(
                    span,
                    Point {
                        value: Some(Sample::Exact(n)),
                        evidence: Evidence::Postings { records: 1 },
                    },
                )
                .met
        };
        assert_eq!(spend(101), Some(false));
        assert_eq!(spend(-80), Some(true));
        let band = goal(Plan {
            upper: Some(600),
            ..Native::Allocation(Bucket {
                dimension: crate::features::metrics::Dimension::Currency,
                key: "USD".into(),
            })
            .plan(500)
        });
        assert!(band.valid());
        assert!(band.plan.native().is_none());
        let mix = |n, cost| {
            band.measure(
                span,
                Point {
                    value: Some(Sample::Exact(n)),
                    evidence: Evidence::Valuation(crate::features::metrics::Valuation {
                        cost_fallback_count: cost,
                        ..Default::default()
                    }),
                },
            )
            .met
        };
        assert_eq!(mix(600, 0), Some(true));
        assert_eq!(mix(601, 0), Some(false));
        assert_eq!(mix(601, 1), None);
    }
}
