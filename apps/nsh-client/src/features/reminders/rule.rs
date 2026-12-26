//! What a reminder is: when to look, what must hold, and what happens next.
//! Rules are data. The phone validates, explains and evaluates them itself.
use crate::i18n::catalog::copy;
use jiff::{
    ToSpan,
    civil::{Date, DateTime, Time},
};
use navi_finance::{account::Account, currency::Currency, holdings};
use navi_health::meal::MealSlot;
use serde::{Deserialize, Serialize};

pub(crate) const MAX_TERMS: usize = 6;
const SCALE: i128 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// The owner's words for the notification heading; empty uses the condition.
    #[serde(default)]
    pub title: String,
    pub when: When,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// Stop after the first notice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    /// Keep it inside the app, without a system notification.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum When {
    Once {
        at: DateTime,
    },
    Daily {
        time: Time,
    },
    /// ISO weekdays, Monday is 1.
    Weekly {
        days: Vec<i8>,
        time: Time,
    },
    /// A day past the end of a short month means its last day.
    Monthly {
        day: i8,
        time: Time,
    },
    /// As soon as local records or quotes make the condition true.
    Change {},
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// Follow the current confirmed target. Never copy a threshold into a rule.
    Goal {
        goal_id: String,
    },
    Compare {
        value: Value,
        op: Op,
        than: String,
    },
    All {
        of: Vec<Condition>,
    },
    Any {
        of: Vec<Condition>,
    },
    /// It held on each of the last `days` days, today included.
    Streak {
        days: i32,
        of: Box<Condition>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Gt,
    Gte,
    Lt,
    Lte,
    Eq,
    Ne,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub enum Value {
    Spending(Flow),
    Income(Flow),
    BudgetUsed {},
    Balance {
        account: Account,
    },
    /// Unpaid installment on the due date of the live account plan.
    Repayment {
        account: Account,
    },
    NetWorth {},
    Price {
        security: String,
    },
    PriceChange {
        security: String,
        days: i32,
    },
    CostChange {
        security: String,
    },
    Share {
        security: String,
    },
    Rate {
        currency: Currency,
    },
    Meals {
        period: Period,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<MealSlot>,
    },
    Nutrition {
        nutrient: Nutrient,
        measure: Measure,
        period: Period,
    },
    Weight {},
    Wearable {
        field: Field,
        period: Period,
    },
    DaysSince {
        record: Kind,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub measure: Measure,
    pub period: Period,
    #[serde(default = "cny")]
    pub currency: Currency,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Account>,
    /// Literal text in the other party's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payee: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delivery: bool,
}
fn cny() -> Currency {
    Currency::CNY
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    Sum,
    Count,
    Average,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    Today,
    Week,
    Month,
    Last7Days,
    Last30Days,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nutrient {
    Kcal,
    Protein,
    Carbs,
    Fat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Steps,
    SleepHours,
    RestingHr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Meal,
    Weight,
    Transaction,
    Note,
}

impl Period {
    pub fn start(self, day: Date) -> Date {
        let back = |days: i64| day.checked_sub(days.days()).unwrap_or(day);
        match self {
            Self::Today => day,
            Self::Week => back(i64::from(day.weekday().to_monday_zero_offset())),
            Self::Month => day.first_of_month(),
            Self::Last7Days => back(6),
            Self::Last30Days => back(29),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Today => copy("today", "今天"),
            Self::Week => copy("this week", "本周"),
            Self::Month => copy("this month", "本月"),
            Self::Last7Days => copy("last 7 days", "近 7 天"),
            Self::Last30Days => copy("last 30 days", "近 30 天"),
        }
    }
}

impl Op {
    pub fn holds(self, left: i128, right: i128) -> bool {
        match self {
            Self::Gt => left > right,
            Self::Gte => left >= right,
            Self::Lt => left < right,
            Self::Lte => left <= right,
            Self::Eq => left == right,
            Self::Ne => left != right,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Gt => copy("above", "超过"),
            Self::Gte => copy("at least", "达到"),
            Self::Lt => copy("below", "低于"),
            Self::Lte => copy("at most", "不超过"),
            Self::Eq => copy("equal to", "等于"),
            Self::Ne => copy("other than", "不等于"),
        }
    }
}

/// Signed decimal text at six places; thresholds never pass through floats.
pub(crate) fn decimal(text: &str) -> Option<i128> {
    let text = text.trim();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text),
    };
    holdings::parse_units(digits).map(|v| sign * i128::from(v))
}

/// Money and percentages read at two places; exact values stay in the rule.
pub(crate) fn number(value: i128) -> String {
    let step = SCALE / 100;
    let half = if value < 0 { -step / 2 } else { step / 2 };
    let shown = (value + half) / step * step;
    i64::try_from(shown).map_or_else(|_| "—".into(), holdings::format_units)
}

pub(super) fn hhmm(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

fn weekday(day: i8) -> &'static str {
    match day {
        1 => copy("Mon", "一"),
        2 => copy("Tue", "二"),
        3 => copy("Wed", "三"),
        4 => copy("Thu", "四"),
        5 => copy("Fri", "五"),
        6 => copy("Sat", "六"),
        _ => copy("Sun", "日"),
    }
}

pub(crate) fn day_label(day: Date) -> String {
    crate::i18n::s().axis_date(
        navi_health::meal::Day(day),
        day.year() != crate::infrastructure::clock::today().0.year(),
    )
}

impl When {
    /// The date or recurrence beside an editable clock.
    pub(super) fn cadence(&self) -> String {
        let zh = crate::i18n::catalog::is_zh();
        match self {
            Self::Once { at } => day_label(at.date()),
            Self::Daily { .. } => copy("Every day", "每天").into(),
            Self::Weekly { days, .. } => {
                let names: Vec<_> = days.iter().map(|d| weekday(*d)).collect();
                if zh {
                    format!("每周{}", names.join("、"))
                } else {
                    format!("Every {}", names.join(", "))
                }
            }
            Self::Monthly { day, .. } if zh => format!("每月 {day} 日"),
            Self::Monthly { day, .. } => format!("Monthly on day {day}"),
            Self::Change {} => copy("When data changes", "数据变化时").into(),
        }
    }

    pub fn label(&self) -> String {
        let mut label = self.cadence();
        if let Some(time) = self.time() {
            if matches!(self, Self::Monthly { .. }) && !crate::i18n::catalog::is_zh() {
                label.push(',');
            }
            label.push(' ');
            label.push_str(&hhmm(time));
        }
        label
    }

    pub fn time(&self) -> Option<Time> {
        match self {
            Self::Once { at } => Some(at.time()),
            Self::Daily { time } | Self::Weekly { time, .. } | Self::Monthly { time, .. } => {
                Some(*time)
            }
            Self::Change {} => None,
        }
    }

    pub fn at_time(&self, next: Time) -> Self {
        let mut when = self.clone();
        match &mut when {
            Self::Once { at } => *at = at.date().to_datetime(next),
            Self::Daily { time } | Self::Weekly { time, .. } | Self::Monthly { time, .. } => {
                *time = next
            }
            Self::Change {} => {}
        }
        when
    }

    /// The scheduled moment on `day`, if the rule looks that day.
    pub fn on(&self, date: Date) -> Option<DateTime> {
        match self {
            Self::Once { at } => (at.date() == date).then_some(*at),
            Self::Daily { time } => Some(date.to_datetime(*time)),
            Self::Weekly { days, time } => days
                .contains(&date.weekday().to_monday_one_offset())
                .then(|| date.to_datetime(*time)),
            Self::Monthly { day, time } => {
                (date.day() == (*day).min(date.days_in_month())).then(|| date.to_datetime(*time))
            }
            Self::Change {} => None,
        }
    }
}

impl Flow {
    fn label(&self, spending: bool) -> String {
        let mut scope = Vec::new();
        if let Some(category) = &self.category {
            scope.push(crate::features::records::record_labels::category_label(
                category,
            ));
        }
        if let Some(payee) = &self.payee {
            scope.push(format!("“{payee}”"));
        }
        if self.delivery {
            scope.push(copy("takeaway", "外卖").into());
        }
        let what = match (spending, self.measure) {
            (true, Measure::Sum) => copy("spending", "支出"),
            (true, Measure::Count) => copy("payments", "支出次数"),
            (true, Measure::Average) => copy("average payment", "平均每笔支出"),
            (false, Measure::Sum) => copy("income", "收入"),
            (false, Measure::Count) => copy("income entries", "收入次数"),
            (false, Measure::Average) => copy("average income", "平均每笔收入"),
        };
        scope.push(what.into());
        if crate::i18n::catalog::is_zh() {
            format!("{}{}", self.period.label(), scope.concat())
        } else {
            format!("{} {}", scope.join(" "), self.period.label())
        }
    }
}

impl Value {
    fn security(id: &str) -> String {
        crate::features::finance::ledger::holdings_snapshot()
            .securities
            .iter()
            .find(|s| s.id == id)
            .map_or_else(
                || copy("Removed holding", "已移除的持仓").into(),
                |s| s.name.clone(),
            )
    }

    pub fn label(&self) -> String {
        let zh = crate::i18n::catalog::is_zh();
        let join = |a: &str, b: &str| {
            if zh {
                format!("{a}{b}")
            } else {
                // English names the thing first: “dinners logged today”.
                format!("{b} {a}")
            }
        };
        match self {
            Self::Spending(flow) => flow.label(true),
            Self::Income(flow) => flow.label(false),
            Self::BudgetUsed {} => copy("this month's budget used", "本月预算已用").into(),
            Self::Balance { account }
                if account.kind() == navi_finance::account::AccountKind::Liabilities =>
            {
                format!("{} {}", account.name(), copy("owed", "欠款"))
            }
            Self::Repayment { account } => {
                format!("{} {}", account.name(), copy("due today", "今日待还"))
            }
            Self::Balance { account } => format!("{} {}", account.name(), copy("balance", "余额")),
            Self::NetWorth {} => copy("net worth", "净资产").into(),
            Self::Price { security } => {
                format!("{} {}", Self::security(security), copy("price", "价格"))
            }
            Self::PriceChange { security, days } if zh => {
                format!("{} 近 {days} 天涨跌", Self::security(security))
            }
            Self::PriceChange { security, days } => {
                format!("{} {days}-day change", Self::security(security))
            }
            Self::CostChange { security } => {
                format!(
                    "{} {}",
                    Self::security(security),
                    copy("versus cost", "较成本")
                )
            }
            Self::Share { security } => {
                format!(
                    "{} {}",
                    Self::security(security),
                    copy("portfolio weight", "仓位")
                )
            }
            Self::Rate { currency } => format!("{} / CNY", currency.code()),
            Self::Meals { period, slot } => join(
                period.label(),
                match slot {
                    Some(MealSlot::Breakfast) => copy("breakfasts logged", "早餐记录"),
                    Some(MealSlot::Lunch) => copy("lunches logged", "午餐记录"),
                    Some(MealSlot::Dinner) => copy("dinners logged", "晚餐记录"),
                    Some(MealSlot::Snack) => copy("snacks logged", "加餐记录"),
                    None => copy("meals logged", "饮食记录"),
                },
            ),
            Self::Nutrition {
                nutrient,
                measure,
                period,
            } => {
                let name = match nutrient {
                    Nutrient::Kcal => copy("energy", "热量"),
                    Nutrient::Protein => copy("protein", "蛋白质"),
                    Nutrient::Carbs => copy("carbs", "碳水"),
                    Nutrient::Fat => copy("fat", "脂肪"),
                };
                let name = if *measure == Measure::Average {
                    if zh {
                        format!("日均{name}")
                    } else {
                        format!("daily {name}")
                    }
                } else {
                    name.into()
                };
                join(period.label(), &name)
            }
            Self::Weight {} => copy("7-day average weight", "近 7 天平均体重").into(),
            Self::Wearable { field, period } => {
                let name = match field {
                    Field::Steps => copy("daily steps", "日均步数"),
                    Field::SleepHours => copy("nightly sleep", "日均睡眠"),
                    Field::RestingHr => copy("resting heart rate", "静息心率"),
                };
                join(period.label(), name)
            }
            Self::DaysSince { record } => match record {
                Kind::Meal => copy("days since the last meal entry", "距上次记饮食"),
                Kind::Weight => copy("days since the last weigh-in", "距上次称体重"),
                Kind::Transaction => copy("days since the last transaction", "距上次记账"),
                Kind::Note => copy("days since the last note", "距上次写笔记"),
            }
            .into(),
        }
    }

    pub fn unit(&self) -> String {
        match self {
            Self::Spending(f) | Self::Income(f) if f.measure == Measure::Count => {
                copy("", "次").into()
            }
            Self::Spending(f) | Self::Income(f) => currency_unit(f.currency),
            Self::Balance { account } | Self::Repayment { account } => {
                currency_unit(account.currency())
            }
            Self::NetWorth {} => currency_unit(Currency::CNY),
            Self::Price { security } => crate::features::finance::ledger::holdings_snapshot()
                .securities
                .iter()
                .find(|s| &s.id == security)
                .map(|s| currency_unit(s.currency()))
                .unwrap_or_default(),
            Self::BudgetUsed {}
            | Self::PriceChange { .. }
            | Self::CostChange { .. }
            | Self::Share { .. } => "%".into(),
            Self::Rate { .. } => String::new(),
            Self::Meals { .. } => copy("", "条").into(),
            Self::Nutrition {
                nutrient: Nutrient::Kcal,
                ..
            } => copy("kcal", "千卡").into(),
            Self::Nutrition { .. } => copy("g", "克").into(),
            Self::Weight {} => "kg".into(),
            Self::Wearable { field, .. } => match field {
                Field::Steps => copy("steps", "步"),
                Field::SleepHours => copy("hours", "小时"),
                Field::RestingHr => "bpm",
            }
            .into(),
            Self::DaysSince { .. } => copy("days", "天").into(),
        }
    }

    pub fn show(&self, value: i128) -> String {
        let unit = self.unit();
        let gap = if unit.is_empty() || unit == "%" {
            ""
        } else {
            " "
        };
        format!("{}{gap}{unit}", number(value))
    }

    fn valid(&self) -> bool {
        let id = |id: &str| !id.is_empty() && id.len() <= 80;
        match self {
            Self::Spending(f) | Self::Income(f) => {
                let kind = if matches!(self, Self::Spending(_)) {
                    navi_finance::account::AccountKind::Expenses
                } else {
                    navi_finance::account::AccountKind::Income
                };
                f.category
                    .as_ref()
                    .is_none_or(|c| c.kind() == kind && c.currency() == f.currency)
                    && f.payee
                        .as_ref()
                        .is_none_or(|p| !p.trim().is_empty() && p.chars().count() <= 60)
            }
            Self::Balance { account } => account.is_cash(),
            Self::Repayment { account } => {
                account.kind() == navi_finance::account::AccountKind::Liabilities
            }
            Self::Price { security } | Self::CostChange { security } | Self::Share { security } => {
                id(security)
            }
            Self::PriceChange { security, days } => id(security) && (1..=365).contains(days),
            Self::Rate { currency } => *currency != Currency::CNY,
            Self::Nutrition { measure, .. } => *measure != Measure::Count,
            _ => true,
        }
    }
}

fn currency_unit(currency: Currency) -> String {
    match currency {
        Currency::CNY => copy("CNY", "元").into(),
        other => other.code().into(),
    }
}

impl Condition {
    pub fn visit(&self, f: &mut impl FnMut(&Value, Op, &str)) {
        match self {
            Self::Goal { .. } => {}
            Self::Compare { value, op, than } => f(value, *op, than),
            Self::All { of } | Self::Any { of } => of.iter().for_each(|c| c.visit(f)),
            Self::Streak { of, .. } => of.visit(f),
        }
    }

    pub fn values_mut(&mut self, f: &mut impl FnMut(&mut Value)) {
        match self {
            Self::Goal { .. } => {}
            Self::Compare { value, .. } => f(value),
            Self::All { of } | Self::Any { of } => of.iter_mut().for_each(|c| c.values_mut(f)),
            Self::Streak { of, .. } => of.values_mut(f),
        }
    }

    fn valid(&self, depth: usize) -> bool {
        depth <= 3
            && match self {
                Self::Goal { goal_id } => {
                    depth == 0
                        && !goal_id.is_empty()
                        && goal_id.len() <= 160
                        && !goal_id.chars().any(char::is_control)
                }
                Self::Compare { value, than, .. } => {
                    value.valid() && than.len() <= 24 && decimal(than).is_some()
                }
                Self::All { of } | Self::Any { of } => {
                    (2..=MAX_TERMS).contains(&of.len()) && of.iter().all(|c| c.valid(depth + 1))
                }
                Self::Streak { days, of } => (2..=31).contains(days) && of.valid(depth + 1),
            }
    }

    pub fn label(&self) -> String {
        let zh = crate::i18n::catalog::is_zh();
        match self {
            Self::Goal { .. } => copy(
                "outside the active goal with sufficient data",
                "有足够记录且偏离当前目标",
            )
            .into(),
            Self::Compare { value, op, than } => {
                let than = decimal(than).unwrap_or_default();
                match (value, op) {
                    (Value::CostChange { security }, Op::Lte) if zh && than < 0 => {
                        format!(
                            "{} 较成本下跌至少 {}",
                            Value::security(security),
                            value.show(-than)
                        )
                    }
                    (Value::PriceChange { security, days }, Op::Lte) if zh && than < 0 => {
                        format!(
                            "{} 近 {days} 天跌幅达到 {}",
                            Value::security(security),
                            value.show(-than)
                        )
                    }
                    // “No dinner logged” reads better than a count below one.
                    (Value::Meals { .. }, Op::Lt | Op::Eq | Op::Lte)
                        if than == 0 || (*op == Op::Lt && than == SCALE) =>
                    {
                        if zh {
                            format!("没有{}", value.label())
                        } else {
                            format!("no {}", value.label())
                        }
                    }
                    (Value::Spending(_) | Value::Income(_), Op::Gt) if than == 0 => {
                        let label = value.label();
                        let (Value::Spending(flow) | Value::Income(flow)) = value else {
                            return label;
                        };
                        match label.strip_prefix(flow.period.label()).filter(|_| zh) {
                            Some(rest) => format!("{}有{rest}", flow.period.label()),
                            None => format!("there is {label}"),
                        }
                    }
                    (Value::Repayment { account }, Op::Gt) if than == 0 => format!(
                        "{} {}",
                        account.name(),
                        copy("has an unpaid amount due today", "今天到期且未还清")
                    ),
                    (Value::Balance { account }, Op::Ne | Op::Gt)
                        if than == 0
                            && account.kind()
                                == navi_finance::account::AccountKind::Liabilities =>
                    {
                        format!("{} {}", account.name(), copy("is still owed", "还有欠款"))
                    }
                    _ => format!("{} {} {}", value.label(), op.label(), value.show(than)),
                }
            }
            Self::All { of } => join(of, copy(" and ", "，并且")),
            Self::Any { of } => join(of, copy(" or ", "，或者")),
            Self::Streak { days, of } if zh => format!("连续 {days} 天{}", of.label()),
            Self::Streak { days, of } => format!("{} for {days} days in a row", of.label()),
        }
    }
}
fn join(of: &[Condition], with: &str) -> String {
    of.iter()
        .map(Condition::label)
        .collect::<Vec<_>>()
        .join(with)
}

impl Rule {
    /// A closed shape: anything that cannot be evaluated is refused with a reason.
    pub fn goal_id(&self) -> Option<&str> {
        match &self.condition {
            Some(Condition::Goal { goal_id }) => Some(goal_id),
            _ => None,
        }
    }
    pub(crate) fn meal_gap(&self) -> Option<MealSlot> {
        let Some(Condition::Compare {
            value:
                Value::Meals {
                    period: Period::Today,
                    slot,
                },
            op,
            than,
        }) = &self.condition
        else {
            return None;
        };
        if matches!(
            (op, decimal(than)?),
            (Op::Eq | Op::Lte, 0) | (Op::Lt, SCALE)
        ) {
            *slot
        } else {
            None
        }
    }

    pub fn check(&self) -> Result<(), &'static str> {
        let clean = |t: &str| t.chars().count() <= 40 && !t.chars().any(char::is_control);
        if !clean(&self.title) || (self.title.trim().is_empty() && self.condition.is_none()) {
            return Err("invalid_title");
        }
        if self.condition.as_ref().is_some_and(|c| !c.valid(0)) {
            return Err("invalid_condition");
        }
        match &self.when {
            When::Weekly { days, .. }
                if days.is_empty()
                    || days.len() > 7
                    || days.iter().any(|d| !(1..=7).contains(d))
                    || days.windows(2).any(|w| w[0] >= w[1]) =>
            {
                Err("invalid_weekdays")
            }
            When::Monthly { day, .. } if !(1..=31).contains(day) => Err("invalid_month_day"),
            When::Change {} => {
                // Elapsed days and streaks move with the clock, not with a new record.
                let mut clock = false;
                let condition = self.condition.as_ref().ok_or("change_needs_condition")?;
                condition.visit(&mut |v, _, _| clock |= matches!(v, Value::DaysSince { .. }));
                if clock {
                    Err("elapsed_days_need_a_time")
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        }
    }

    pub fn heading(&self) -> String {
        match &self.condition {
            _ if !self.title.trim().is_empty() => self.title.trim().into(),
            Some(condition) => condition.label(),
            None => copy("Reminder", "提醒").into(),
        }
    }

    /// The rule in the phone's own words, never the model's.
    pub fn sentence(&self) -> String {
        let mut text = self.when.label();
        if let Some(condition) = &self.condition {
            text = if matches!(self.when, When::Change {}) {
                format!("{}{}", copy("As soon as ", "一旦"), condition.label())
            } else {
                format!("{text}{}{}", copy(", if ", "，如果"), condition.label())
            };
        }
        if self.once && !matches!(self.when, When::Once { .. }) {
            text.push_str(copy(", once", "，只提醒一次"));
        }
        if let Some(day) = self.until {
            text.push_str(copy(", until ", "，到"));
            text.push_str(&day_label(day));
            text.push_str(copy("", "为止"));
        }
        text
    }

    /// The kind of data, shown on a locked screen instead of any figure.
    pub fn category(&self) -> &'static str {
        let mut money = false;
        let mut health = false;
        if let Some(condition) = &self.condition {
            condition.visit(&mut |v, _, _| match v {
                Value::Meals { .. }
                | Value::Nutrition { .. }
                | Value::Weight {}
                | Value::Wearable { .. }
                | Value::DaysSince {
                    record: Kind::Meal | Kind::Weight,
                } => health = true,
                Value::DaysSince { record: Kind::Note } => {}
                _ => money = true,
            });
        }
        match (money, health) {
            (true, false) => copy("Money reminder", "财务提醒"),
            (false, true) => copy("Health reminder", "健康提醒"),
            _ => copy("Reminder", "提醒"),
        }
    }

    /// Ready-made edits for the card; each one is a complete, valid rule.
    pub fn tweaks(&self) -> Vec<(String, Rule)> {
        let mut rows = Vec::new();
        if let Some(time) = self.when.time() {
            for (hours, label) in [
                (-1, copy("1 hour earlier", "早一小时")),
                (1, copy("1 hour later", "晚一小时")),
            ] {
                let hour = i64::from(time.hour()) + hours;
                if (0..24).contains(&hour)
                    && let Ok(next) = Time::new(hour as i8, time.minute(), 0, 0)
                {
                    rows.push((
                        label.into(),
                        Rule {
                            when: self.when.at_time(next),
                            ..self.clone()
                        },
                    ));
                }
            }
        }
        if !matches!(self.when, When::Once { .. }) {
            rows.push((
                if self.once {
                    copy("Every time", "每次都提醒")
                } else {
                    copy("Only once", "只提醒一次")
                }
                .into(),
                Rule {
                    once: !self.once,
                    ..self.clone()
                },
            ));
        }
        if self.when.time().is_none() {
            rows.push((
                if self.silent {
                    copy("Notify me", "发系统通知")
                } else {
                    copy("In app only", "仅应用内")
                }
                .into(),
                Rule {
                    silent: !self.silent,
                    ..self.clone()
                },
            ));
        }
        rows
    }
}

pub(crate) fn time_of(hour: i8, minute: i8) -> Time {
    Time::new(hour, minute, 0, 0).unwrap_or(Time::midnight())
}
