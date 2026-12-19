//! Aggregate only explicitly linked meals in the selected native currency.
//! Split over the whole bill before filtering: a second meal may be in a
//! different week. The ledger still reports gross postings on payment dates.
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use super::{Bill, db};
use crate::features::{finance::ledger, health::meals};
use navi_extensions::{ReviewDining, ReviewDiningDay, ReviewDiningGroup, ReviewDiningPeriod};
use navi_finance::{currency::Currency, journal::Transaction};
use navi_health::{
    meal::{Day, Meal, MealSlot},
    nutrition::Nutrients,
};

#[derive(Clone, PartialEq)]
pub(crate) struct Snapshot {
    meals: Arc<Vec<Meal>>,
    journal: Arc<Vec<Transaction>>,
    bills: BTreeMap<String, Bill>,
}

impl Snapshot {
    pub(crate) fn capture(from: Day, to: Day) -> Result<Self, String> {
        super::observe_changes();
        let bills = db::with(|c| -> rusqlite::Result<_> {
            let mut q = c.prepare(
                "SELECT b.transaction_id,b.diners,b.delivery,l.meal_id
                 FROM dining_bills b JOIN meal_payments l USING(transaction_id)
                 WHERE b.transaction_id IN (
                    SELECT p.transaction_id FROM meals m JOIN meal_payments p ON m.id=p.meal_id
                    WHERE m.day BETWEEN ?1 AND ?2)
                 ORDER BY b.transaction_id,l.meal_id",
            )?;
            let mut rows = q.query([from.to_string(), to.to_string()])?;
            let mut bills = BTreeMap::new();
            while let Some(row) = rows.next()? {
                let payment: String = row.get(0)?;
                let bill = bills.entry(payment.clone()).or_insert(Bill {
                    payment,
                    diners: row.get(1)?,
                    delivery: row.get(2)?,
                    meals: vec![],
                });
                bill.meals.push(row.get(3)?);
            }
            Ok(bills)
        })
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
        Ok(Self {
            bills,
            meals: meals::snapshot(),
            journal: ledger::transactions_snapshot(),
        })
    }

    pub(crate) fn review(
        &self,
        current: (Day, Day),
        previous: (Day, Day),
        currency: Currency,
    ) -> Option<ReviewDining> {
        if self.bills.is_empty() {
            return None;
        }
        let mut linked = HashMap::new();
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
                    linked.insert(id.as_str(), (cost, bill.delivery));
                }
            }
        }
        if linked.is_empty() {
            return None;
        }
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
            let Some(&(cost, delivery)) = linked.get(meal.id.as_str()) else {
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
            if active {
                daily.entry(meal.day).or_default().add(cost, total);
            }
        }
        if now.all.count == 0 && prior.all.count == 0 {
            return None;
        }
        Some(ReviewDining {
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
        let n = i128::from(self.count);
        ReviewDiningGroup {
            meals: self.count,
            minor: self.cost.to_string(),
            mean_minor: (n > 0).then(|| ((self.cost + n / 2) / n).to_string()),
            mean_kcal: (n > 0).then(|| self.nutrients.kcal / f64::from(self.count)),
            mean_protein_g: (n > 0).then(|| self.nutrients.protein / f64::from(self.count)),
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
