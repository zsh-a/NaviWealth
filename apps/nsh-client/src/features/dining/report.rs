//! Aggregate only explicitly linked meals in the selected native currency.
//! Split over the whole bill before filtering: a second meal may be in a
//! different week. The ledger still reports gross postings on payment dates.
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use super::Bill;
use crate::features::{finance::ledger, health::meals};
use navi_extensions::{ReviewDining, ReviewDiningDay, ReviewDiningGroup, ReviewDiningPeriod};
use navi_finance::{currency::Currency, journal::Transaction};
use navi_health::{
    meal::{Day, Meal, MealSlot},
    nutrition::Nutrients,
};

#[derive(Clone, PartialEq)]
pub(crate) struct Snapshot {
    days: std::ops::RangeInclusive<Day>,
    meals: Arc<Vec<Meal>>,
    journal: Arc<Vec<Transaction>>,
    bills: BTreeMap<String, Bill>,
}

impl Snapshot {
    pub(crate) fn capture(from: Day, to: Day) -> Result<Self, String> {
        super::observe_changes();
        let bills = super::bills_in_window(from, to)?;
        Ok(Self {
            days: from..=to,
            bills,
            meals: meals::snapshot(),
            journal: ledger::transactions_snapshot(),
        })
    }

    fn linked(&self, currency: Currency) -> HashMap<&str, (i64, bool, &str)> {
        let mut linked = HashMap::new();
        if self.bills.is_empty() {
            return linked;
        }
        for entry in self.journal.iter() {
            let Some(bill) = self.bills.get(&entry.id) else {
                continue;
            };
            let Some((unit, amount)) = entry.purchase() else {
                continue;
            };
            if unit != currency {
                continue;
            }
            for (i, id) in bill.meals.iter().enumerate() {
                if let Some(cost) =
                    navi_finance::money::shared_cost(amount, bill.diners, bill.meals.len(), i)
                {
                    linked.insert(id.as_str(), (cost, bill.delivery, entry.payee.trim()));
                }
            }
        }
        linked
    }

    /// Bills can fall in the window by payment date alone. Restrict the
    /// selection to meals actually eaten in it, after dividing the whole bill.
    fn visit(&self, currency: Currency, mut accept: impl FnMut(Day, Option<(i64, bool, &str)>)) {
        let linked = self.linked(currency);
        for meal in self.meals.iter().filter(|m| self.days.contains(&m.day)) {
            accept(meal.day, linked.get(meal.id.as_str()).copied());
        }
    }

    pub(crate) fn onsite_names(&self, currency: Currency) -> Vec<String> {
        let mut names = std::collections::BTreeSet::new();
        self.visit(currency, |_, link| {
            if let Some((_, false, name)) = link
                && !name.is_empty()
                && name.chars().count() <= 100
                && !name.chars().any(char::is_control)
            {
                names.insert(name.to_owned());
            }
        });
        names.into_iter().collect()
    }

    pub(crate) fn costs(&self, currency: Currency, onsite: Option<&str>) -> Costs {
        let mut total = Costs::default();
        self.visit(currency, |_, link| total.add(link, onsite));
        total
    }

    pub(crate) fn daily_costs(
        &self,
        currency: Currency,
        onsite: Option<&str>,
    ) -> BTreeMap<Day, Costs> {
        let mut days = BTreeMap::<Day, Costs>::new();
        self.visit(currency, |day, link| {
            days.entry(day).or_default().add(link, onsite)
        });
        days
    }

    /// Absent days have no linked meal, not a confirmed absence of delivery.
    pub(crate) fn delivery_days(&self, currency: Currency) -> BTreeMap<Day, (bool, i128)> {
        let linked = self.linked(currency);
        let mut days = BTreeMap::new();
        if linked.is_empty() {
            return days;
        }
        for meal in self.meals.iter() {
            if let Some(&(cost, delivery, _)) = linked.get(meal.id.as_str()) {
                let day = days.entry(meal.day).or_insert((false, 0));
                if delivery {
                    day.0 = true;
                    day.1 += i128::from(cost);
                }
            }
        }
        days
    }

    fn periods(
        &self,
        current: (Day, Day),
        previous: (Day, Day),
        currency: Currency,
        with_days: bool,
    ) -> (Period, Period, BTreeMap<Day, Group>) {
        let linked = self.linked(currency);
        let mut daily = BTreeMap::<Day, Group>::new();
        let mut now = Period::default();
        let mut prior = Period::default();
        for meal in self.meals.iter() {
            let active = (current.0..=current.1).contains(&meal.day);
            let period = if active {
                &mut now
            } else if (previous.0..=previous.1).contains(&meal.day) {
                &mut prior
            } else {
                continue;
            };
            period.logged += 1;
            let Some(&(cost, delivery, _)) = linked.get(meal.id.as_str()) else {
                continue;
            };
            let total = meal.total();
            period.all.add(cost, total);
            let weekend = meal.day.0.weekday().to_monday_zero_offset() >= 5;
            period.by_day[usize::from(weekend)].add(cost, total);
            if delivery {
                period.delivery.add(cost, total);
            }
            let slot = match meal.slot {
                MealSlot::Breakfast => 0,
                MealSlot::Lunch => 1,
                MealSlot::Dinner => 2,
                MealSlot::Snack => 3,
            };
            period.slots[slot].add(cost, total);
            if active && with_days {
                daily.entry(meal.day).or_default().add(cost, total);
            }
        }
        (now, prior, daily)
    }

    /// A date alone is not a match. Offer same-day dining purchases or a
    /// purchase close to a stated meal time, never an already divided bill.
    /// Cross-currency links count as settled even in another currency's report.
    pub(super) fn pending(
        &self,
        period: (Day, Day),
        currency: Currency,
    ) -> Vec<(&Meal, Vec<&Transaction>)> {
        let settled = self
            .bills
            .values()
            .flat_map(|b| b.meals.iter())
            .collect::<std::collections::HashSet<_>>();
        let dining = navi_finance::account::defaults::expense("餐饮").in_currency(currency);
        let mut result = vec![];
        for meal in self
            .meals
            .iter()
            .filter(|meal| (period.0..=period.1).contains(&meal.day) && !settled.contains(&meal.id))
        {
            // Logged time can be hours after the meal. Use only an explicit occurrence.
            let at = match meal.occurrence {
                navi_health::meal::Occurrence::At(t) => Some(t),
                _ => None,
            };
            let distance =
                |t: &Transaction| super::minutes_from(at, (!t.time_unknown).then(|| t.at.time()));
            let mut choices: Vec<_> = super::purchases(&self.journal, meal.day)
                .rev()
                .filter(|t| {
                    !self.bills.contains_key(&t.id)
                        && t.purchase().is_some_and(|(c, _)| c == currency)
                        && (t.amount_in(&dining) > 0 || distance(t) <= 15)
                })
                .collect();
            if !choices.is_empty() {
                choices.sort_by_key(|t| distance(t));
                result.push((meal, choices));
            }
        }
        result.sort_by_key(|(meal, _)| std::cmp::Reverse(meal.day));
        result
    }

    pub(crate) fn review(
        &self,
        current: (Day, Day),
        previous: (Day, Day),
        currency: Currency,
    ) -> Option<ReviewDining> {
        let (now, prior, daily) = self.periods(current, previous, currency, true);
        let pending_meals = self.pending(current, currency).len() as u32;
        if now.all.count == 0 && prior.all.count == 0 && pending_meals == 0 {
            return None;
        }
        Some(ReviewDining {
            pending_meals,
            current: now.finish(),
            previous: prior.finish(),
            days: daily
                .into_iter()
                .map(|(day, g)| ReviewDiningDay {
                    day: day.to_string(),
                    linked: g.finish(),
                })
                .collect(),
        })
    }
}

#[derive(Default)]
pub(crate) struct Costs {
    pub logged: u32,
    pub linked: u32,
    pub delivered: i128,
    pub matched: u32,
    pub amount: i128,
}

impl Costs {
    fn add(&mut self, link: Option<(i64, bool, &str)>, onsite: Option<&str>) {
        self.logged += 1;
        let Some((amount, delivery, merchant)) = link else {
            return;
        };
        self.linked += 1;
        if onsite.is_some_and(|name| delivery || name != merchant) {
            return;
        }
        self.matched += 1;
        self.amount += i128::from(amount);
        if delivery {
            self.delivered += i128::from(amount);
        }
    }
    pub fn mean(&self) -> Option<i128> {
        mean_cost(self.amount, self.matched)
    }
}

fn mean_cost(amount: i128, count: u32) -> Option<i128> {
    let n = i128::from(count);
    (n > 0).then(|| (amount + n / 2) / n)
}

#[derive(Default)]
struct Group {
    count: u32,
    cost: i128,
    nutrients: Nutrients,
}
impl Group {
    fn add(&mut self, cost: i64, total: Nutrients) {
        self.count += 1;
        self.cost += i128::from(cost);
        self.nutrients += total;
    }
    fn finish(self) -> ReviewDiningGroup {
        ReviewDiningGroup {
            meals: self.count,
            minor: self.cost.to_string(),
            mean_minor: mean_cost(self.cost, self.count).map(|n| n.to_string()),
            mean_kcal: (self.count > 0).then(|| self.nutrients.kcal / f64::from(self.count)),
            mean_protein_g: (self.count > 0)
                .then(|| self.nutrients.protein / f64::from(self.count)),
        }
    }
}

#[derive(Default)]
struct Period {
    logged: u32,
    all: Group,
    by_day: [Group; 2],
    delivery: Group,
    slots: [Group; 4],
}
impl Period {
    fn finish(self) -> ReviewDiningPeriod {
        let [weekdays, weekends] = self.by_day;
        ReviewDiningPeriod {
            logged_meals: self.logged,
            all: self.all.finish(),
            weekdays: weekdays.finish(),
            weekends: weekends.finish(),
            delivery: self.delivery.finish(),
            slots: self.slots.map(Group::finish),
        }
    }
}
