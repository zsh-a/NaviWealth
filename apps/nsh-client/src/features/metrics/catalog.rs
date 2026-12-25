//! A reading is identified by a metric and its scope, never by a translated title.
//! Persist only this definition for a live view. Amounts stay in minor units.
use crate::i18n::{catalog::copy, money_format};
use navi_finance::{
    account::{Account, AccountKind},
    currency::Currency,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Metric {
    #[serde(rename = "finance.spending")]
    Spending,
    #[serde(rename = "finance.income")]
    Income,
    #[serde(rename = "finance.savings")]
    Savings,
    #[serde(rename = "finance.available_budget")]
    Budget,
    #[serde(rename = "portfolio.net_worth")]
    NetWorth,
    #[serde(rename = "portfolio.allocation")]
    Allocation,
    #[serde(rename = "portfolio.profit")]
    Profit,
    #[serde(rename = "portfolio.return_twr")]
    Return,
    #[serde(rename = "portfolio.drawdown")]
    Drawdown,
    #[serde(rename = "nutrition.energy")]
    Energy,
    #[serde(rename = "nutrition.protein")]
    Protein,
    #[serde(rename = "nutrition.carbs")]
    Carbs,
    #[serde(rename = "nutrition.fat")]
    Fat,
    #[serde(rename = "body.weight")]
    Weight,
    #[serde(rename = "body.weight_trend")]
    WeightTrend,
    #[serde(rename = "body.body_fat")]
    BodyFat,
    #[serde(rename = "activity.steps")]
    Steps,
    #[serde(rename = "activity.sleep")]
    Sleep,
    #[serde(rename = "activity.frequency")]
    Frequency,
    #[serde(rename = "dining.personal_cost")]
    PersonalCost,
    #[serde(rename = "dining.cost_per_meal")]
    CostPerMeal,
    #[serde(rename = "dining.delivery_cost")]
    DeliveryCost,
    #[serde(rename = "dining.coverage")]
    Coverage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Money(Currency),
    Percent,
    Kcal,
    Grams,
    Kg,
    Steps,
    Seconds,
    Count,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Domain {
    Money,
    Assets,
    Meal,
    Body,
    Activity,
    Dining,
}

use Metric::*;

impl Metric {
    pub const ALL: &'static [Self] = &[
        Spending,
        Income,
        Savings,
        Budget,
        NetWorth,
        Allocation,
        Profit,
        Return,
        Drawdown,
        Energy,
        Protein,
        Carbs,
        Fat,
        Weight,
        WeightTrend,
        BodyFat,
        Steps,
        Sleep,
        Frequency,
        PersonalCost,
        CostPerMeal,
        DeliveryCost,
        Coverage,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Spending => copy("Spending", "支出"),
            Income => copy("Income", "收入"),
            Savings => copy("Net savings", "收支结余"),
            Budget => copy("Available today", "今日可花"),
            NetWorth => copy("Net worth", "净资产"),
            Allocation => copy("Asset mix", "资产占比"),
            Profit => copy("Investment profit", "投资盈亏"),
            Return => copy("Time-weighted return", "时间加权收益率"),
            Drawdown => copy("Max drawdown", "最大回撤"),
            Energy => copy("Energy intake", "热量摄入"),
            Protein => copy("Protein", "蛋白质"),
            Carbs => copy("Carbs", "碳水"),
            Fat => copy("Dietary fat", "脂肪摄入"),
            Weight => copy("Weight", "体重"),
            WeightTrend => copy("Weight trend", "体重趋势"),
            BodyFat => copy("Body fat", "体脂率"),
            Steps => copy("Steps", "步数"),
            Sleep => copy("Sleep", "睡眠"),
            Frequency => copy("Event count", "追踪次数"),
            PersonalCost => copy("Personal meal cost", "个人餐费"),
            CostPerMeal => copy("Cost per meal", "餐均费用"),
            DeliveryCost => copy("Delivery cost", "外卖餐费"),
            Coverage => copy("Meals linked", "餐食关联率"),
        }
    }

    pub fn domain(self) -> Domain {
        match self {
            Spending | Income | Savings | Budget => Domain::Money,
            NetWorth | Allocation | Profit | Return | Drawdown => Domain::Assets,
            Energy | Protein | Carbs | Fat => Domain::Meal,
            Weight | WeightTrend | BodyFat => Domain::Body,
            Steps | Sleep | Frequency => Domain::Activity,
            PersonalCost | CostPerMeal | DeliveryCost | Coverage => Domain::Dining,
        }
    }

    pub fn nutrient(self, n: navi_health::nutrition::Nutrients) -> Option<f64> {
        match self {
            Energy => Some(n.kcal),
            Protein => Some(n.protein),
            Carbs => Some(n.carbs),
            Fat => Some(n.fat),
            _ => None,
        }
    }
    pub fn daily(self) -> bool {
        !matches!(
            self,
            Budget | Profit | Return | Drawdown | Allocation | NetWorth
        )
    }
    pub fn daily_average(self) -> bool {
        matches!(self, Energy | Protein | Carbs | Fat | Steps | Sleep)
    }
    pub fn can_target(self) -> bool {
        !matches!(self, Budget | Drawdown)
    }

    pub fn native_currency(self) -> bool {
        matches!(
            self,
            Spending | Income | Savings | PersonalCost | CostPerMeal | DeliveryCost | Coverage
        )
    }

    pub fn source(self) -> &'static str {
        match self {
            Frequency => "events",
            Budget => "budget_and_postings",
            Profit | Return | Drawdown => "securities",
            _ => match self.domain() {
                Domain::Money => "transactions",
                Domain::Assets => "holdings_and_balances",
                Domain::Meal => "meals",
                Domain::Body => "weights",
                Domain::Activity => "garmin",
                Domain::Dining => "linked_meals",
            },
        }
    }

    pub fn aggregation(self) -> &'static str {
        match self {
            Spending | Income => "sum",
            Savings => "income_minus_spending",
            Budget => "remaining_daily_allowance",
            NetWorth => "closing_value",
            Allocation => "positive_asset_share",
            Profit | Return | Drawdown => "period_performance",
            Energy | Protein | Carbs | Fat => "mean_per_logged_day",
            Weight | BodyFat => "last_measurement_in_range",
            WeightTrend => "trailing_7_day_mean",
            Steps | Sleep => "mean_per_measured_day",
            Frequency => "event_count",
            PersonalCost => "personal_share_sum",
            DeliveryCost => "delivery_share_sum",
            CostPerMeal => "mean_per_linked_meal",
            Coverage => "linked_share_of_logged_meals",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tracker {
    pub extension: String,
    pub tracker: String,
}

impl Tracker {
    pub fn valid(&self) -> bool {
        [&self.extension, &self.tracker]
            .into_iter()
            .all(|s| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
    }
    pub fn name(&self) -> Option<String> {
        crate::extension_host::writable_kind(&self.extension, &self.tracker).map(|m| m.kind.name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Dimension {
    Currency,
    Market,
    Type,
}

impl Dimension {
    pub const ALL: [Self; 3] = [Self::Currency, Self::Market, Self::Type];
    pub fn key(self) -> &'static str {
        match self {
            Self::Currency => "currency",
            Self::Market => "market",
            Self::Type => "type",
        }
    }
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Currency => &["CNY", "HKD", "USD"],
            Self::Market => &["cn_a", "hk_stock", "us_stock", "funds", "unbound"],
            Self::Type => &[
                "holdings",
                "bank",
                "wallet",
                "cash",
                "brokerage",
                "unclassified-cash",
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bucket {
    pub dimension: Dimension,
    pub key: String,
}

impl Bucket {
    pub fn valid(&self) -> bool {
        self.dimension.keys().contains(&self.key.as_str())
    }
    pub fn label(&self) -> &str {
        match self.key.as_str() {
            "holdings" => copy("Holdings", "持仓"),
            "funds" => copy("Cash accounts", "资金账户"),
            "unbound" => copy("Unbound", "未绑定市场"),
            "cn_a" => copy("China A", "A 股"),
            "hk_stock" => copy("Hong Kong", "港股"),
            "us_stock" => copy("US stocks", "美股"),
            "bank" => copy("Bank", "银行账户"),
            "wallet" => copy("Wallet", "电子钱包"),
            "cash" => copy("Cash", "现金"),
            "brokerage" => copy("Brokerage", "证券资金"),
            "unclassified-cash" => copy("Other cash", "其他资金"),
            key => key,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spec {
    pub metric: Metric,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<Currency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expense_category: Option<Account>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allocation: Option<Bucket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Tracker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onsite_merchant: Option<String>,
}

impl Spec {
    pub fn new(metric: Metric) -> Self {
        Self {
            metric,
            currency: metric.native_currency().then_some(Currency::CNY),
            expense_category: None,
            allocation: None,
            event: None,
            onsite_merchant: None,
        }
    }
    pub fn provider(&self) -> Option<String> {
        match self.metric {
            Steps | Sleep => crate::extension_host::capabilities::integrations::health_source(),
            Frequency => self.event.as_ref().map(|t| t.extension.clone()),
            _ => None,
        }
    }
    pub fn available(&self) -> bool {
        match self.metric {
            Frequency => self.event.as_ref().is_some_and(|t| t.name().is_some()),
            Steps | Sleep => self.provider().is_some(),
            _ => true,
        }
    }
    pub fn valid(&self) -> bool {
        self.metric.native_currency() == self.currency.is_some()
            && self.onsite_merchant.as_ref().is_none_or(|m| {
                matches!(self.metric, PersonalCost | CostPerMeal)
                    && !m.is_empty()
                    && m.trim() == m
                    && m.chars().count() <= 100
                    && !m.chars().any(char::is_control)
            })
            && self.expense_category.as_ref().is_none_or(|a| {
                self.metric == Spending
                    && a.kind() == AccountKind::Expenses
                    && Some(a.currency()) == self.currency
            })
            && match (&self.allocation, &self.event) {
                (Some(b), None) => self.metric == Allocation && b.valid(),
                (None, Some(e)) => self.metric == Frequency && e.valid(),
                (None, None) => !matches!(self.metric, Allocation | Frequency),
                _ => false,
            }
    }
    pub fn title(&self) -> String {
        if let Some(name) = &self.onsite_merchant {
            return format!(
                "{} · {} {}",
                name,
                copy("On site", "堂食"),
                self.metric.title()
            );
        }
        if let Some(account) = &self.expense_category {
            return crate::features::records::record_labels::category_label(account);
        }
        if let Some(bucket) = &self.allocation {
            return format!("{} · {}", bucket.label(), self.metric.title());
        }
        if let Some(tracker) = &self.event
            && let Some(name) = tracker.name()
        {
            return name;
        }
        self.metric.title().to_owned()
    }
    pub fn unit(&self) -> Unit {
        match self.metric {
            Spending | Income | Savings | Budget | NetWorth | Profit | PersonalCost
            | CostPerMeal | DeliveryCost => Unit::Money(self.currency.unwrap_or(Currency::CNY)),
            Return | Drawdown | Allocation | BodyFat | Coverage => Unit::Percent,
            Energy => Unit::Kcal,
            Protein | Carbs | Fat => Unit::Grams,
            Weight | WeightTrend => Unit::Kg,
            Steps => Unit::Steps,
            Sleep => Unit::Seconds,
            Frequency => Unit::Count,
        }
    }
}

impl Unit {
    pub fn key(self) -> &'static str {
        match self {
            Self::Money(_) => "minor",
            Self::Percent => "percent_tenths",
            Self::Kcal => "kcal",
            Self::Grams => "g",
            Self::Kg => "kg",
            Self::Steps => "steps",
            Self::Seconds => "seconds",
            Self::Count => "count",
        }
    }
}

impl Unit {
    pub fn parse(self, raw: &str) -> Option<i64> {
        let raw = raw.trim();
        if matches!(self, Self::Money(_)) {
            return navi_finance::money::parse(raw, true);
        }
        if matches!(self, Self::Grams | Self::Kg | Self::Percent) {
            let (a, b) = raw.split_once('.').unwrap_or((raw, "0"));
            if a.is_empty()
                || !a.bytes().all(|c| c.is_ascii_digit())
                || b.len() != 1
                || !b.as_bytes()[0].is_ascii_digit()
            {
                return None;
            }
            return a
                .parse::<i64>()
                .ok()?
                .checked_mul(10)?
                .checked_add(i64::from(b.as_bytes()[0] - b'0'));
        }
        raw.parse::<i64>().ok()
    }
    pub fn input(self, n: i64) -> String {
        match self {
            Self::Money(_) => navi_finance::money::format(n),
            Self::Grams | Self::Kg | Self::Percent => tenths(i128::from(n)),
            _ => n.to_string(),
        }
    }
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Money(c) => c.code(),
            Self::Percent => "%",
            Self::Grams => "g",
            Self::Kg => "kg",
            Self::Kcal => "kcal",
            Self::Count => copy("times", "次"),
            Self::Steps => copy("steps", "步"),
            Self::Seconds => copy("seconds", "秒"),
        }
    }
    pub fn display(self, n: i128) -> String {
        match self {
            Self::Money(c) => money_format::format_wide(n, c),
            Self::Percent => format!("{}%", tenths(n)),
            Self::Kg | Self::Grams => format!("{} {}", tenths(n), self.suffix()),
            Self::Seconds if n >= 60 => format!("{} h {} min", n / 3600, n % 3600 / 60),
            Self::Count if n == 1 => format!("1 {}", copy("time", "次")),
            _ => format!("{n} {}", self.suffix()),
        }
    }
}
fn tenths(n: i128) -> String {
    if n % 10 == 0 {
        return (n / 10).to_string();
    }
    let abs = n.unsigned_abs();
    format!("{}{}.{}", if n < 0 { "-" } else { "" }, abs / 10, abs % 10)
}
