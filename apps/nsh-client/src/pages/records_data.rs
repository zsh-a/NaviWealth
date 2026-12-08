use super::*;
use navi_finance::currency::Currency;
use navi_health::wearable::WearableDay;

pub(super) fn group(
    meals: Vec<Meal>,
    weights: Vec<Weight>,
    garmin: Vec<(Day, WearableDay)>,
    transactions: Vec<Transaction>,
    zone: &jiff::tz::TimeZone,
) -> Vec<DayRecords> {
    let mut days: BTreeMap<Day, DayRecords> = BTreeMap::new();
    fn at(days: &mut BTreeMap<Day, DayRecords>, day: Day) -> &mut DayRecords {
        days.entry(day).or_insert_with(|| DayRecords::empty(day))
    }
    for meal in meals {
        let d = at(&mut days, meal.day);
        d.kcal += meal.total().kcal;
        d.meals += 1;
        d.entries.push(Entry::Meal(Rc::new(meal)));
    }
    for weight in weights {
        at(&mut days, weight.day).weight = Some(weight);
    }
    for (day, summary) in garmin {
        if !summary.is_empty() {
            at(&mut days, day).garmin = Some(summary);
        }
    }
    let mut ledger_days = BTreeMap::<Day, Vec<Transaction>>::new();
    for transaction in transactions {
        ledger_days
            .entry(Day(transaction.at.date()))
            .or_default()
            .push(transaction);
    }
    for (day, rows) in ledger_days {
        let d = at(&mut days, day);
        for currency in Currency::ALL {
            let spend = navi_finance::review::spending_in(&rows, day.0, day.0, currency);
            if spend.records > 0 {
                if currency == Currency::CNY {
                    d.spending = Some(spend.total);
                } else {
                    d.foreign_spending.push((currency, spend.total));
                }
            }
        }
        d.entries
            .extend(rows.into_iter().map(Rc::new).map(Entry::Transaction));
    }
    days.into_values()
        .rev()
        .map(|mut d| {
            sort_entries(&mut d.entries, zone);
            d
        })
        .collect()
}

fn sort_entries(entries: &mut [Entry], zone: &jiff::tz::TimeZone) {
    entries.sort_by_key(|e| {
        std::cmp::Reverse(match e {
            Entry::Meal(m) => local_time(m.logged_at_ms, zone),
            Entry::Transaction(t) => t.at.time(),
            #[cfg(feature = "extensions")]
            Entry::Event(e) => local_time(e.at_ms, zone),
        })
    });
}

#[cfg(feature = "extensions")]
pub(super) fn merge_events(
    days: Vec<DayRecords>,
    events: Vec<crate::data::extensions::EventRecord>,
    zone: &jiff::tz::TimeZone,
) -> Vec<DayRecords> {
    let mut days: BTreeMap<Day, DayRecords> = days.into_iter().map(|d| (d.day, d)).collect();
    for event in events {
        days.entry(event.day)
            .or_insert_with(|| DayRecords::empty(event.day))
            .entries
            .push(Entry::Event(Rc::new(event)));
    }
    days.into_values()
        .rev()
        .map(|mut day| {
            sort_entries(&mut day.entries, zone);
            day
        })
        .collect()
}

fn local_time(ms: i64, zone: &jiff::tz::TimeZone) -> jiff::civil::Time {
    jiff::Timestamp::from_millisecond(ms)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(zone.clone())
        .time()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        meal::MealSlot,
        nutrition::{Food, FoodSource, Nutrients},
    };
    use navi_finance::journal;

    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }

    fn meal(id: &str, on: &str, at: i64, kcal: f64) -> Meal {
        Meal {
            id: id.into(),
            day: day(on),
            logged_at_ms: at,
            slot: MealSlot::Lunch,
            title: None,
            foods: vec![Food {
                id: 1,
                name: "Rice".into(),
                grams: 100.0,
                per_100g: Nutrients::new(kcal, 1.0, 1.0, 1.0),
                source: FoodSource::Manual,
                confidence: None,
                estimated_grams: None,
            }],
            photo: None,
            model: None,
            prompt_version: None,
            extension_origin: None,
        }
    }

    fn weight(on: &str, kg: f64, at: i64) -> Weight {
        Weight {
            day: day(on),
            kg,
            logged_at_ms: at,
        }
    }

    fn garmin_day(on: &str, sleep: Option<u32>, steps: Option<u32>) -> (Day, WearableDay) {
        (
            day(on),
            WearableDay {
                day: on.into(),
                sleep_seconds: sleep,
                steps,
                ..WearableDay::default()
            },
        )
    }

    #[test]
    fn recovery_keeps_weight_only_days_and_meal_totals() {
        let meals = vec![
            meal("a", "2026-11-12", 1, 300.0),
            meal("b", "2026-11-13", 3, 500.0),
            meal("c", "2026-11-13", 5, 200.0),
        ];
        let weights = vec![weight("2026-11-11", 68.9, 0), weight("2026-11-13", 68.4, 4)];
        let days = group(meals, weights, vec![], vec![], &jiff::tz::TimeZone::UTC);
        assert_eq!(
            days.iter().map(|d| d.day.to_string()).collect::<Vec<_>>(),
            ["2026-11-13", "2026-11-12", "2026-11-11"]
        );
        assert_eq!((days[0].kcal, days[0].meals), (700.0, 2));
        assert!(matches!(&days[0].entries[0], Entry::Meal(m) if m.id == "c"));
        assert!(matches!(&days[0].entries[1], Entry::Meal(m) if m.id == "b"));
        assert_eq!(days[0].entries.len(), 2);
        assert_eq!(days[0].weight.unwrap().kg, 68.4);
        assert!(days[2].entries.is_empty());
        assert_eq!(days[2].weight.unwrap().kg, 68.9);

        let rows = timeline::project(&days, Filter::All, Some(day("2026-11-13")));
        assert_eq!(rows.len(), 4);
        assert!(matches!(&rows[1], timeline::Row::Weight(w) if w.kg == 68.4));
        assert!(matches!(&rows[0], timeline::Row::Header(h) if h.kcal == Some(700.0)));
        let weight_only = timeline::project(&days, Filter::All, Some(day("2026-11-11")));
        assert_eq!(weight_only.len(), 2);
        assert!(matches!(&weight_only[1], timeline::Row::Weight(w) if w.kg == 68.9));
        assert!(timeline::project(&days, Filter::Transactions, Some(day("2026-11-13"))).is_empty());
    }

    #[test]
    fn recovery_keeps_exact_day_weight_and_wearable_rows() {
        let weights = vec![weight("2026-11-13", 68.4, 4)];
        let garmin = vec![
            garmin_day("2026-11-13", Some(27000), Some(9000)),
            garmin_day("2026-11-12", Some(25200), Some(8000)),
            garmin_day("2026-11-11", Some(26100), Some(7000)),
        ];
        let days = group(vec![], weights, garmin, vec![], &jiff::tz::TimeZone::UTC);
        assert_eq!(days.len(), 3);
        let both = timeline::project(&days, Filter::All, Some(day("2026-11-13")));
        assert_eq!(both.len(), 3);
        assert!(matches!(&both[1], timeline::Row::Weight(w) if w.kg == 68.4));
        assert!(
            matches!(&both[2], timeline::Row::Garmin { day: on, after_weight: true, .. } if *on == day("2026-11-13"))
        );
        let garmin_only = timeline::project(&days, Filter::All, Some(day("2026-11-12")));
        assert_eq!(garmin_only.len(), 2);
        assert!(
            matches!(&garmin_only[1], timeline::Row::Garmin { day: on, after_weight: false, .. } if *on == day("2026-11-12"))
        );
    }

    #[test]
    fn non_spending_days_keep_transactions_without_a_spending_summary() {
        use navi_finance::{
            account::{Account, AccountKind},
            currency::Currency,
            journal::{Entry as JournalEntry, Source},
        };
        for currency in Currency::ALL {
            let cash = Account::new_in(AccountKind::Assets, "Cash", currency).unwrap();
            let card = Account::new_in(AccountKind::Liabilities, "Card", currency).unwrap();
            let entry = |id: &str| JournalEntry {
                id: id.into(),
                at: "2026-11-13T12:00:00".parse().unwrap(),
                payee: String::new(),
                note: String::new(),
                source: Source::Manual,
            };
            let transactions = vec![
                journal::opening(entry("opening"), &cash, 500000).unwrap(),
                journal::adjustment(entry("adjustment"), &cash, -200).unwrap(),
                journal::transfer(entry("transfer"), &cash, &card, 80000).unwrap(),
                journal::receive(
                    entry("income"),
                    &cash,
                    &Account::new_in(AccountKind::Income, "Salary", currency).unwrap(),
                    100000,
                )
                .unwrap(),
            ];
            let days = group(
                vec![],
                vec![],
                vec![],
                transactions.clone(),
                &jiff::tz::TimeZone::UTC,
            );
            assert_eq!(days[0].entries.len(), 4);
            assert_eq!(days[0].spending, None);
            assert!(days[0].foreign_spending.is_empty());
            // Expense records retain their native currency, including on a
            // day whose only other entry is a transfer.
            let mut transactions = transactions;
            transactions.push(
                journal::spend(
                    entry("expense"),
                    &cash,
                    &Account::new_in(AccountKind::Expenses, "Dining", currency).unwrap(),
                    3150,
                )
                .unwrap(),
            );
            let days = group(
                vec![],
                vec![],
                vec![],
                transactions,
                &jiff::tz::TimeZone::UTC,
            );
            if currency == Currency::CNY {
                assert_eq!(days[0].spending, Some(3150));
                assert!(days[0].foreign_spending.is_empty());
            } else {
                assert_eq!(days[0].spending, None);
                assert_eq!(days[0].foreign_spending, [(currency, 3150)]);
            }
        }
    }

    #[test]
    fn mixed_days_sort_by_local_time_and_only_expense_postings_count_as_spending() {
        use navi_finance::{
            account::{Account, AccountKind, defaults},
            journal::{Entry as JournalEntry, Source},
        };
        let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
        let card = Account::new(AccountKind::Liabilities, "Card").unwrap();
        let entry = |id: &str, at: &str| JournalEntry {
            id: id.into(),
            at: at.parse().unwrap(),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        };
        let expense = journal::spend(
            entry("expense", "2026-11-13T12:00:00"),
            &cash,
            &defaults::expense("餐饮"),
            3150,
        )
        .unwrap();
        let income = journal::receive(
            entry("income", "2026-11-13T08:00:00"),
            &cash,
            &defaults::income("工资"),
            100000,
        )
        .unwrap();
        let transfer = journal::transfer(
            entry("transfer", "2026-11-13T17:00:00"),
            &cash,
            &card,
            80000,
        )
        .unwrap();
        // UTC 05:00 is 13:00 on this device, between expense and transfer.
        let meal_at = "2026-11-13T05:00:00Z"
            .parse::<jiff::Timestamp>()
            .unwrap()
            .as_millisecond();
        let meals = vec![meal("lunch", "2026-11-13", meal_at, 300.0)];
        let transactions = vec![expense, income, transfer];
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::Offset::from_hours(8).unwrap());
        let all = group(meals, vec![], vec![], transactions, &zone);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].spending, Some(3150));
        assert!(matches!(&all[0].entries[0], Entry::Transaction(t) if t.id == "transfer"));
        assert!(matches!(&all[0].entries[1], Entry::Meal(m) if m.id == "lunch"));
        assert!(matches!(&all[0].entries[2], Entry::Transaction(t) if t.id == "expense"));
        let selected = Some(day("2026-11-13"));
        let money = timeline::project(&all, Filter::Transactions, selected);
        assert_eq!(money.len(), 4);
        assert!(
            matches!(&money[0], timeline::Row::Header(h) if h.spending == Some(3150) && h.kcal.is_none())
        );
        assert_eq!(money[1].key(), "transaction:transfer");
        assert_eq!(money[2].key(), "transaction:expense");
        let all_rows = timeline::project(&all, Filter::All, selected);
        assert_eq!(all_rows.len(), 5);
        assert_eq!(all_rows[2].key(), "meal:lunch");
        assert!(
            matches!(&all_rows[0], timeline::Row::Header(h) if h.kcal == Some(300.0) && h.spending == Some(3150))
        );
    }
}
