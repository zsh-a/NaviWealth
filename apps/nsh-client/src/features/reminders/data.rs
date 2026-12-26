//! The local facts a rule may read, captured once per check. Every value is
//! fixed-point at six places; an absent observation is a reason, not a zero.
use super::rule::*;
use crate::{
    features::{
        dining,
        finance::ledger,
        health::{meals, wearable, weights},
        review::notes,
    },
    i18n::catalog::copy,
    infrastructure::{clock, database as db},
};
use jiff::{
    ToSpan,
    civil::{Date, DateTime},
};
use navi_finance::{
    account::{Account, AccountKind},
    assets,
    assets::balance_dates,
    currency::{Currency, FxRate, convert_to_cny, rate_in},
    holdings::{Book, Position},
    journal::{self, Transaction},
    repository::BalanceCheck,
};
use navi_health::{
    meal::{Day, Meal},
    weight::records::{Weight, trend_weight},
};
use std::{cell::RefCell, collections::HashMap, collections::HashSet, sync::Arc};

const SCALE: i128 = 1_000_000;
const CENTS: i128 = SCALE / 100;
use crate::features::metrics::FRESH_DAYS;

pub(super) type Reading = Result<i128, String>;

#[derive(Clone)]
pub(super) struct GoalCheck {
    met: Option<bool>,
    label: String,
    reading: String,
}

pub(crate) struct Data {
    pub now: DateTime,
    entries: Arc<Vec<Transaction>>,
    checks: Arc<Vec<BalanceCheck>>,
    plans: Arc<navi_finance::plans::Plans>,
    archived: Arc<Vec<Account>>,
    accounts: Arc<Vec<Account>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
    budget: Option<i64>,
    meals: Arc<Vec<Meal>>,
    meal_logged: Vec<DateTime>,
    weights: Arc<Vec<Weight>>,
    wearables: wearable::Days,
    notes: Vec<Date>,
    delivered: HashSet<String>,
    balances: RefCell<HashMap<(Account, Date), Reading>>,
    positions: RefCell<HashMap<(String, Date), Option<Position>>>,
    goals: RefCell<HashMap<String, Option<GoalCheck>>>,
}

fn missing(en: &'static str, zh: &'static str) -> String {
    copy(en, zh).into()
}

impl Data {
    /// Reads the committed snapshots, subscribing the caller to each of them.
    pub fn capture() -> Self {
        dining::observe_changes();
        let entries = ledger::transactions_snapshot();
        let meals = meals::snapshot();
        let delivered = db::with(|c| {
            c.prepare("SELECT transaction_id FROM dining_bills WHERE delivery=1")?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()
        })
        .and_then(Result::ok)
        .unwrap_or_default();
        let epoch = Day(Date::constant(1970, 1, 1));
        Self {
            now: clock::zoned(clock::now_ms()).datetime(),
            entries,
            checks: ledger::checks_snapshot(),
            plans: ledger::plans_snapshot(),
            archived: ledger::archived_accounts(),
            accounts: ledger::accounts_snapshot(),
            book: ledger::holdings_snapshot(),
            rates: ledger::rates_snapshot(),
            budget: ledger::monthly_budget(),
            meal_logged: meals
                .iter()
                .map(|m| clock::zoned(m.logged_at_ms).datetime())
                .collect(),
            meals,
            weights: weights::snapshot(),
            wearables: wearable::snapshot(),
            notes: notes::between(epoch, clock::today())
                .into_iter()
                .map(|(d, _)| d.0)
                .collect(),
            delivered,
            balances: RefCell::default(),
            positions: RefCell::default(),
            goals: RefCell::default(),
        }
    }

    /// The first day any record exists; a back-test never claims earlier ones.
    pub fn since(&self) -> Option<Date> {
        [
            self.entries.first().map(|t| t.at.date()),
            self.meals.iter().map(|m| m.day.0).min(),
            self.weights.iter().map(|w| w.day.0).min(),
            self.book.quotes.iter().map(|q| q.day).min(),
            self.wearables.first_key_value().map(|(d, _)| d.0),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn window(&self, from: Date, at: DateTime) -> impl Iterator<Item = &Transaction> {
        let first = self.entries.partition_point(|row| row.at.date() < from);
        let last = self.entries.partition_point(|row| row.at <= at);
        self.entries[first..last.max(first)].iter()
    }

    fn flow(&self, flow: &Flow, spending: bool, at: DateTime) -> Reading {
        let (kind, sign) = if spending {
            (AccountKind::Expenses, 1)
        } else {
            (AccountKind::Income, -1)
        };
        let payee = flow.payee.as_ref().map(|p| p.trim().to_lowercase());
        let (mut total, mut count) = (0i128, 0i128);
        for entry in self.window(flow.period.start(at.date()), at) {
            if payee
                .as_ref()
                .is_some_and(|p| !entry.payee.to_lowercase().contains(p))
                || flow.delivery && !self.delivery(entry)
            {
                continue;
            }
            let amount: i128 = entry
                .postings
                .iter()
                .filter(|p| {
                    p.account.kind() == kind
                        && p.account.currency() == flow.currency
                        && flow.category.as_ref().is_none_or(|c| *c == p.account)
                })
                .map(|p| sign * i128::from(p.amount))
                .sum();
            total += amount;
            // A refund lowers the sum but is not another payment.
            count += i128::from(amount > 0);
        }
        match flow.measure {
            Measure::Sum => Ok(total * CENTS),
            Measure::Count => Ok(count * SCALE),
            Measure::Average => (total * CENTS)
                .checked_div(count)
                .ok_or_else(|| missing("There are no matching records.", "没有符合条件的记录。")),
        }
    }

    /// A linked takeaway bill, or one the records name as such.
    fn delivery(&self, entry: &Transaction) -> bool {
        let named = |text: &str| {
            let text = text.to_lowercase();
            ["外卖", "饿了么", "delivery", "takeaway"]
                .iter()
                .any(|w| text.contains(w))
        };
        self.delivered.contains(&entry.id)
            || named(&entry.payee)
            || named(&entry.note)
            || entry
                .postings
                .iter()
                .any(|p| p.account.kind() == AccountKind::Expenses && named(p.account.name()))
    }

    fn balance(&self, account: &Account, day: Date) -> Reading {
        // Future checks reuse the last recorded day instead of replaying the ledger.
        let last = self.entries.last().map_or(day, |t| t.at.date());
        let last = self
            .checks
            .iter()
            .map(|c| c.day)
            .max()
            .map_or(last, |d| d.max(last));
        let key = (account.clone(), day.min(last));
        if let Some(value) = self.balances.borrow().get(&key) {
            return value.clone();
        }
        let value = if !self.accounts.contains(account) {
            Err(format!(
                "{} {}",
                copy("Account not found:", "找不到账户："),
                account.name()
            ))
        } else if !balance_dates(&self.entries, &self.checks, key.1).contains_key(account) {
            Err(format!(
                "{} {}",
                account.name(),
                copy("has no confirmed balance yet.", "还没有核对过余额。")
            ))
        } else {
            journal::balance_on_checked(self.entries.iter(), account, key.1)
                .map(|v| i128::from(assets::displayed(account, v)) * CENTS)
                .map_err(|e| e.to_string())
        };
        self.balances.borrow_mut().insert(key, value.clone());
        value
    }

    /// During a day its closing price is unknown until the afternoon.
    fn quote_day(&self, at: DateTime) -> Date {
        if at.date() < self.now.date() && at.hour() < 15 {
            at.date().yesterday().unwrap_or(at.date())
        } else {
            at.date()
        }
    }

    fn position(&self, id: &str, day: Date) -> Result<Position, String> {
        let gone = || missing("The holding was not found.", "找不到这项持仓。");
        let day = day.min(self.now.date());
        let key = (id.to_owned(), day);
        if let Some(value) = self.positions.borrow().get(&key) {
            return value.clone().ok_or_else(gone);
        }
        let value = self
            .book
            .securities
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| self.book.position(s, day).ok());
        self.positions.borrow_mut().insert(key, value.clone());
        value.ok_or_else(gone)
    }

    /// The position with a price recent enough to act on at `at`.
    fn priced(&self, id: &str, at: DateTime) -> Result<(Position, i128), String> {
        let position = self.position(id, self.quote_day(at))?;
        let quote = position
            .quote
            .as_ref()
            .ok_or_else(|| missing("There is no price yet.", "还没有价格。"))?;
        let oldest = at
            .date()
            .checked_sub(FRESH_DAYS.days())
            .unwrap_or(quote.day);
        if quote.day < oldest {
            return Err(format!(
                "{} {}",
                copy("The last price is from", "价格停留在"),
                quote.day
            ));
        }
        let price = i128::from(quote.price);
        Ok((position, price))
    }

    fn change(price: i128, base: i128) -> Reading {
        ((price - base) * 100 * SCALE)
            .checked_div(base)
            .ok_or_else(|| missing("There is no price to compare.", "没有可比较的价格。"))
    }

    fn share(&self, id: &str, at: DateTime) -> Reading {
        let day = self.quote_day(at);
        let (mut part, mut total) = (0i128, 0i128);
        for security in &self.book.securities {
            let position = self.position(&security.id, day)?;
            if position.quantity == 0 {
                continue;
            }
            let no_value = || {
                format!(
                    "{} {}",
                    security.name,
                    copy("has no price or rate.", "缺少价格或汇率。")
                )
            };
            let rate = rate_in(&self.rates, security.currency(), day).ok_or_else(no_value)?;
            let value = position
                .value
                .and_then(|v| convert_to_cny(v, rate.rate).ok())
                .map(i128::from)
                .ok_or_else(no_value)?;
            if security.id == id {
                part = value;
            }
            total += value;
        }
        (part * 100 * SCALE)
            .checked_div(total)
            .ok_or_else(|| missing("There are no open holdings.", "目前没有持仓。"))
    }

    fn net_worth(&self, day: Date) -> Reading {
        let day = day.min(self.now.date());
        let unknown = || {
            missing(
                "Some balances, prices or rates are missing.",
                "部分余额、价格或汇率缺失。",
            )
        };
        let basis = balance_dates(&self.entries, &self.checks, day);
        let seen = self.entries.iter().filter(|t| t.at.date() <= day);
        if self.entries.is_empty()
            || seen
                .flat_map(|t| t.own_postings())
                .any(|p| p.account.is_cash() && !basis.contains_key(&p.account))
        {
            return Err(unknown());
        }
        for security in &self.book.securities {
            let position = self.position(&security.id, day)?;
            if position.quantity > 0 && position.quote.is_none() {
                return Err(unknown());
            }
        }
        let view = self
            .book
            .overview_with_rates(&self.entries, day, &self.rates)
            .map_err(|_| unknown())?;
        if view.missing.is_empty() {
            Ok(i128::from(view.snapshot.net) * CENTS)
        } else {
            Err(unknown())
        }
    }

    fn meals_in(&self, period: Period, at: DateTime) -> impl Iterator<Item = &Meal> {
        let from = period.start(at.date());
        self.meals
            .iter()
            .zip(&self.meal_logged)
            .filter(move |(m, logged)| m.day.0 >= from && m.day.0 <= at.date() && **logged <= at)
            .map(|(m, _)| m)
    }

    pub fn read(&self, value: &Value, at: DateTime) -> Reading {
        let day = at.date();
        let health = |v: f64| (v * SCALE as f64).round() as i128;
        match value {
            Value::Spending(flow) => self.flow(flow, true, at),
            Value::Income(flow) => self.flow(flow, false, at),
            Value::BudgetUsed {} => {
                let budget = self
                    .budget
                    .filter(|v| *v > 0)
                    .ok_or_else(|| missing("No monthly budget is set.", "还没有设置每月预算。"))?;
                let flow = Flow {
                    measure: Measure::Sum,
                    period: Period::Month,
                    currency: Currency::CNY,
                    category: None,
                    payee: None,
                    delivery: false,
                };
                Ok(self.flow(&flow, true, at)? * 10_000 / i128::from(budget))
            }
            Value::Balance { account } => self.balance(account, day),
            Value::Repayment { account } => {
                let due = self
                    .plans
                    .get(account)
                    .filter(|_| !self.archived.contains(account))
                    .and_then(|p| p.due(account, &self.entries, &self.checks, day))
                    .ok_or_else(|| missing("No active repayment plan.", "暂无还款计划。"))?;
                if due.day != day {
                    return Ok(0);
                }
                let p = due
                    .amounts
                    .ok_or_else(|| missing("Check the balance first.", "请先核对余额。"))?;
                Ok((i128::from(p.principal) + i128::from(p.interest)) * CENTS)
            }
            Value::NetWorth {} => self.net_worth(day),
            Value::Price { security } => self.priced(security, at).map(|(_, p)| p),
            Value::PriceChange { security, days } => {
                let (_, price) = self.priced(security, at)?;
                let then = self
                    .quote_day(at)
                    .checked_sub(i64::from(*days).days())
                    .map_err(|e| e.to_string())?;
                let base = self
                    .position(security, then)?
                    .quote
                    .ok_or_else(|| missing("Price history is too short.", "历史价格不够长。"))?;
                Self::change(price, i128::from(base.price))
            }
            Value::CostChange { security } => {
                let (position, price) = self.priced(security, at)?;
                let cost = position
                    .average()
                    .ok_or_else(|| missing("This holding is not open.", "目前没有持有它。"))?;
                Self::change(price, i128::from(cost))
            }
            Value::Share { security } => self.share(security, at),
            Value::Rate { currency } => rate_in(&self.rates, *currency, day)
                .map(|r| i128::from(r.rate))
                .ok_or_else(|| missing("There is no exchange rate yet.", "还没有汇率。")),
            Value::Meals { period, slot } => Ok(self
                .meals_in(*period, at)
                .filter(|m| slot.is_none_or(|s| s == m.slot))
                .count() as i128
                * SCALE),
            Value::Nutrition {
                nutrient,
                measure,
                period,
            } => {
                let mut days = HashSet::new();
                let mut total = 0f64;
                for meal in self.meals_in(*period, at) {
                    let sum = meal.total();
                    days.insert(meal.day);
                    total += match nutrient {
                        Nutrient::Kcal => sum.kcal,
                        Nutrient::Protein => sum.protein,
                        Nutrient::Carbs => sum.carbs,
                        Nutrient::Fat => sum.fat,
                    };
                }
                if days.is_empty() {
                    return Err(missing(
                        "No meals are logged in this period.",
                        "这段时间没有饮食记录。",
                    ));
                }
                if *measure == Measure::Average {
                    total /= days.len() as f64;
                }
                Ok(health(total))
            }
            Value::Weight {} => trend_weight(&self.weights, Day(day))
                .map(health)
                .ok_or_else(|| missing("There is no recent weight.", "近 7 天没有体重记录。")),
            Value::Wearable { field, period } => {
                let from = period.start(day);
                let rows: Vec<f64> = self
                    .wearables
                    .range(Day(from)..=Day(day))
                    .filter_map(|(_, w)| match field {
                        Field::Steps => w.steps.map(f64::from),
                        Field::SleepHours => w.sleep_seconds.map(|s| f64::from(s) / 3600.),
                        Field::RestingHr => w.resting_hr.map(f64::from),
                    })
                    .collect();
                if rows.is_empty() {
                    return Err(missing(
                        "There is no watch data in this period.",
                        "这段时间没有手表数据。",
                    ));
                }
                Ok(health(rows.iter().sum::<f64>() / rows.len() as f64))
            }
            Value::DaysSince { record } => {
                let last = match record {
                    Kind::Meal => self.meals_since(at),
                    Kind::Weight => self
                        .weights
                        .iter()
                        .filter(|w| w.day.0 <= day && clock::zoned(w.logged_at_ms).datetime() <= at)
                        .map(|w| w.day.0)
                        .max(),
                    Kind::Transaction => self
                        .entries
                        .partition_point(|row| row.at <= at)
                        .checked_sub(1)
                        .map(|i| self.entries[i].at.date()),
                    Kind::Note => self.notes.iter().copied().filter(|d| *d <= day).max(),
                };
                let last = last.ok_or_else(|| {
                    missing("Nothing of this kind is recorded yet.", "还没有这类记录。")
                })?;
                Ok(i128::from(Day(day).days_since(Day(last))) * SCALE)
            }
        }
    }

    fn meals_since(&self, at: DateTime) -> Option<Date> {
        self.meals
            .iter()
            .zip(&self.meal_logged)
            .filter(|(m, logged)| m.day.0 <= at.date() && **logged <= at)
            .map(|(m, _)| m.day.0)
            .max()
    }

    /// Three-valued: a known answer wins over a missing part that cannot change it.
    /// Resolve only the goals used by this check. The preview, schedule
    /// and notification then share one dated reading and source permission.
    pub(super) fn goal(&self, id: &str) -> Option<GoalCheck> {
        if let Some(check) = self.goals.borrow().get(id) {
            return check.clone();
        }
        let day = Day(self.now.date());
        let check = crate::features::goals::all()
            .ok()?
            .into_iter()
            .find(|g| g.id == id && g.plan.active(day) && g.plan.spec.available())
            .map(|g| {
                let progress = g.progress(day);
                let current = progress
                    .as_ref()
                    .map_or_else(|| "—".to_owned(), |r| r.point.display(g.plan.spec.unit()));
                GoalCheck {
                    label: g.plan.label(),
                    reading: format!("{} · {}", current, g.plan.condition()),
                    met: progress.and_then(|r| r.met),
                }
            });
        self.goals.borrow_mut().insert(id.to_owned(), check.clone());
        check
    }

    pub fn holds(&self, condition: &Condition, at: DateTime) -> Result<bool, String> {
        match condition {
            Condition::Goal { goal_id } => {
                // Only today's actual data is known. A future check will run
                // again on publication, resume or the next local day.
                if at.date() != self.now.date() {
                    return Err(missing("No reading yet.", "暂无读数。"));
                }
                self.goal(goal_id)
                    .and_then(|g| g.met)
                    .map(|v| !v)
                    .ok_or_else(|| {
                        missing("No reliable reading for this goal.", "目标暂无可靠读数。")
                    })
            }
            Condition::Compare { value, op, than } => {
                let than = decimal(than).ok_or("invalid_condition")?;
                Ok(op.holds(self.read(value, at)?, than))
            }
            Condition::All { of } => self.fold(of, at, false),
            Condition::Any { of } => self.fold(of, at, true),
            Condition::Streak { days, of } => {
                for back in 0..i64::from(*days) {
                    let day = at
                        .date()
                        .checked_sub(back.days())
                        .map_err(|e| e.to_string())?;
                    let at = if back == 0 { at } else { day.at(23, 59, 59, 0) };
                    if !self.holds(of, at)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
        }
    }

    fn fold(&self, of: &[Condition], at: DateTime, stop: bool) -> Result<bool, String> {
        let mut gap = None;
        for part in of {
            match self.holds(part, at) {
                Ok(v) if v == stop => return Ok(stop),
                Ok(_) => {}
                Err(reason) => gap = gap.or(Some(reason)),
            }
        }
        gap.map_or(Ok(!stop), Err)
    }

    /// Current figures behind a rule, computed here and never by the model.
    pub fn facts(&self, rule: &Rule, at: DateTime) -> Vec<(String, String)> {
        if let Some(id) = rule.goal_id() {
            return vec![match self.goal(id) {
                Some(g) => (g.label, g.reading),
                None => (
                    copy("Goal", "目标").into(),
                    copy("Inactive or unavailable", "已停用或不可用").into(),
                ),
            }];
        }
        let mut rows: Vec<(String, String)> = Vec::new();
        if let Some(condition) = &rule.condition {
            condition.visit(&mut |value, _, _| {
                let label = value.label();
                if !rows.iter().any(|(l, _)| *l == label) {
                    let shown = match self.read(value, at) {
                        Ok(v) => value.show(v),
                        Err(reason) => reason,
                    };
                    rows.push((label, shown));
                }
            });
        }
        rows
    }
}

#[cfg(test)]
impl Data {
    /// Synthetic facts for tests, without a database or a running clock.
    pub(super) fn sample(now: DateTime) -> Self {
        Self {
            now,
            entries: Arc::default(),
            checks: Arc::default(),
            plans: Arc::default(),
            archived: Arc::default(),
            accounts: Arc::default(),
            book: Arc::default(),
            rates: Arc::default(),
            budget: None,
            meals: Arc::default(),
            meal_logged: Vec::new(),
            weights: Arc::default(),
            wearables: Arc::default(),
            notes: Vec::new(),
            delivered: HashSet::new(),
            balances: RefCell::default(),
            positions: RefCell::default(),
            goals: RefCell::default(),
        }
    }
    pub(super) fn ledger(
        mut self,
        mut entries: Vec<Transaction>,
        checks: Vec<BalanceCheck>,
    ) -> Self {
        self.accounts = Arc::new(
            entries
                .iter()
                .flat_map(|t| t.postings.iter().map(|p| p.account.clone()))
                .chain(checks.iter().map(|c| c.account.clone()))
                .collect(),
        );
        entries.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
        self.entries = Arc::new(entries);
        self.checks = Arc::new(checks);
        self
    }
    pub(super) fn plans(
        mut self,
        plans: navi_finance::plans::Plans,
        archived: Vec<Account>,
    ) -> Self {
        self.plans = Arc::new(plans);
        self.archived = Arc::new(archived);
        self
    }
    pub(super) fn book(mut self, book: Book) -> Self {
        self.book = Arc::new(book);
        self
    }
    pub(super) fn meals(mut self, meals: Vec<(Meal, DateTime)>) -> Self {
        let (rows, logged): (Vec<_>, Vec<_>) = meals.into_iter().unzip();
        self.meals = Arc::new(rows);
        self.meal_logged = logged;
        self
    }
    pub(super) fn weights(mut self, days: &[Date]) -> Self {
        self.weights = Arc::new(
            days.iter()
                .map(|d| Weight {
                    day: Day(*d),
                    kg: 70.,
                    logged_at_ms: 0,
                    occurrence: Default::default(),
                })
                .collect(),
        );
        self
    }
}
