//! Short, shared labels for readings, including omissions that could change a decision.
use super::{Evidence, Metric, Point, Span, Spec, Unit};
use crate::i18n::{catalog::copy, s};

impl Span {
    pub fn label(self) -> String {
        if self.from == self.to {
            s().short_date(self.to)
        } else if self.from.0.year() == self.to.0.year() {
            format!(
                "{} – {}",
                s().short_date(self.from),
                s().short_date(self.to)
            )
        } else {
            format!(
                "{} – {}",
                s().axis_date(self.from, true),
                s().axis_date(self.to, true)
            )
        }
    }
}

impl Spec {
    pub fn reading_title(&self, span: Span) -> String {
        if span.days() > 1 && self.metric.daily_average() {
            format!("{} · {}", self.title(), copy("Daily mean", "日均"))
        } else {
            self.title()
        }
    }
    pub fn basis(&self) -> String {
        use Metric::*;
        if self.onsite_merchant.is_some() {
            return self.title();
        }
        match self.metric {
            Spending if self.expense_category.is_some() => format!(
                "{} · {}",
                self.title(),
                copy("Net spending by payment date", "按收支日统计净支出")
            ),
            Spending => copy("Net spending by payment date", "按收支日统计净支出").into(),
            PersonalCost => copy("Personal share by meal date", "按用餐日统计个人分摊").into(),
            DeliveryCost => copy(
                "Personal share of linked deliveries",
                "已关联外卖的个人分摊",
            )
            .into(),
            CostPerMeal => copy("Personal share per linked meal", "已关联餐食的餐均分摊").into(),
            Coverage => copy("Meals with a linked payment", "已关联付款的餐食占比").into(),
            WeightTrend => copy("Weight · 7-day mean", "体重 · 近 7 天均值").into(),
            Weight | BodyFat => format!(
                "{} · {}",
                self.title(),
                copy("Latest measurement", "最近一次测量")
            ),
            Frequency => format!("{} · {}", self.title(), copy("Logged events", "记录次数")),
            _ => self.title(),
        }
    }
}

impl Point {
    pub fn display(&self, unit: Unit) -> String {
        self.value
            .and_then(|v| v.scaled(unit))
            .map_or_else(|| "—".into(), |n| unit.display(n))
    }
    pub fn note(&self, span: Span) -> Option<String> {
        let days = span.days() as usize;
        let coverage = |n| {
            format!(
                "{} {n}/{days} {}",
                copy("Logged", "已记录"),
                copy("days", "天")
            )
        };
        Some(match &self.evidence {
            Evidence::MissingRates { missing_currencies } => format!(
                "{} {}",
                copy("Missing rates:", "缺少汇率"),
                missing_currencies
                    .iter()
                    .map(|c| c.code())
                    .collect::<Vec<_>>()
                    .join("、")
            ),
            Evidence::MissingPrices { positions } => format!(
                "{positions} {}",
                copy("holdings lack prices", "项持仓缺少报价")
            ),
            Evidence::Unavailable => copy("Source unavailable", "数据源不可用").into(),
            _ if self.value.is_none() => copy("No records", "暂无记录").into(),
            Evidence::Valuation(v) if v.cost_fallback_count > 0 => format!(
                "{} {}",
                v.cost_fallback_count,
                copy("holdings valued at cost", "项持仓按成本估值")
            ),
            _ if self.stale(span) => format!(
                "{} {}",
                copy("Oldest valuation input:", "估值沿用较早数据"),
                self.valuation()?.oldest()?
            ),
            Evidence::Linked {
                logged_meals,
                linked_meals,
                ..
            } if linked_meals < logged_meals => format!(
                "{} {linked_meals}/{logged_meals} {}",
                copy("Linked", "已关联"),
                copy("meals", "餐")
            ),
            Evidence::Nutrition {
                logged_days,
                three_meal_days,
                ..
            } if days > 1 && *three_meal_days < days => format!(
                "{} · {} {three_meal_days} {}",
                coverage(*logged_days),
                copy("3 meals on", "三餐齐全"),
                copy("days", "天")
            ),
            Evidence::Activity { synced: false, .. } => {
                copy("Sync incomplete", "同步未完成").into()
            }
            Evidence::Activity { measured_days, .. } if *measured_days < days => {
                coverage(*measured_days)
            }
            Evidence::Measurement {
                last: Some(day), ..
            } if *day != span.to => {
                format!("{} {}", copy("Measured", "测量于"), s().short_date(*day))
            }
            _ => return None,
        })
    }
}
