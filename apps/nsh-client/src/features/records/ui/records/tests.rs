use super::*;
use navi_finance::journal;
use navi_health::{
    meal::{Meal, MealSlot},
    nutrition::{Food, FoodSource, Nutrients},
    wearable::WearableDay,
    weight::records::Weight,
};

fn day(text: &str) -> Day {
    text.parse().unwrap()
}

fn meal(id: &str, on: &str, at: i64, kcal: f64) -> Meal {
    Meal {
        id: id.into(),
        day: day(on),
        occurrence: Default::default(),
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
        model: None,
        prompt_version: None,
        extension_origin: None,
    }
}

fn weight(on: &str, kg: f64, at: i64) -> Weight {
    Weight {
        day: day(on),
        kg,
        occurrence: Default::default(),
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
    let sources = ConfirmedRecords {
        meals: Some(meals.into()),
        weights: Some(weights.into()),
        ..Default::default()
    };
    let zone = jiff::tz::TimeZone::UTC;
    let selected = sources.on(day("2026-11-13"), &zone);
    assert_eq!(selected.previous, Some(day("2026-11-12")));
    assert_eq!(selected.next, None);
    assert_eq!(selected.header.kcal, Some(700.0));
    assert!(matches!(&selected.entries[0], Entry::Meal(m) if m.id == "c"));
    assert!(matches!(&selected.entries[1], Entry::Meal(m) if m.id == "b"));
    assert_eq!(selected.entries.len(), 2);
    let rows = timeline::project(&selected);
    assert_eq!(rows.len(), 4);
    assert!(matches!(&rows[1], timeline::Row::Weight(w) if w.kg == 68.4));
    assert!(matches!(&rows[0], timeline::Row::Header(h) if h.kcal == Some(700.0)));
    let earlier = sources.on(day("2026-11-11"), &zone);
    assert_eq!(earlier.next, Some(day("2026-11-12")));
    assert_eq!(earlier.header.kcal, None);
    assert!(earlier.entries.is_empty());
    let weight_only = timeline::project(&earlier);
    assert_eq!(weight_only.len(), 2);
    assert!(matches!(&weight_only[1], timeline::Row::Weight(w) if w.kg == 68.9));

    let weights_only = ConfirmedRecords {
        weights: sources.weights,
        ..Default::default()
    };
    let empty = weights_only.on(day("2026-11-12"), &zone);
    assert_eq!(empty.previous, Some(day("2026-11-11")));
    assert_eq!(empty.next, Some(day("2026-11-13")));
    assert!(timeline::project(&empty).is_empty());
}

#[test]
fn recovery_keeps_exact_day_weight_and_wearable_rows() {
    let weights = vec![weight("2026-11-13", 68.4, 4)];
    let garmin = vec![
        garmin_day("2026-11-13", Some(27000), Some(9000)),
        garmin_day("2026-11-12", Some(25200), Some(8000)),
        garmin_day("2026-11-11", Some(26100), Some(7000)),
    ];
    let sources = ConfirmedRecords {
        weights: Some(weights.into()),
        garmin: Some(std::sync::Arc::new(garmin.into_iter().collect())),
        ..Default::default()
    };
    let rows = |date| timeline::project(&sources.on(day(date), &jiff::tz::TimeZone::UTC));
    let both = rows("2026-11-13");
    assert_eq!(both.len(), 3);
    assert!(matches!(&both[1], timeline::Row::Weight(w) if w.kg == 68.4));
    assert!(
        matches!(&both[2], timeline::Row::Garmin { day: on, after_weight: true, .. } if *on == day("2026-11-13"))
    );
    let garmin_only = rows("2026-11-12");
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
        let project = |transactions: Vec<journal::Transaction>| {
            ConfirmedRecords {
                transactions: Some(transactions.into()),
                ..Default::default()
            }
            .on(day("2026-11-13"), &jiff::tz::TimeZone::UTC)
        };
        let selected = project(transactions.clone());
        assert_eq!(selected.entries.len(), 4);
        assert_eq!(selected.header.spending, None);
        assert!(selected.header.foreign_spending.is_empty());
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
        let selected = project(transactions);
        if currency == Currency::CNY {
            assert_eq!(selected.header.spending, Some(3150));
            assert!(selected.header.foreign_spending.is_empty());
        } else {
            assert_eq!(selected.header.spending, None);
            assert_eq!(selected.header.foreign_spending, [(currency, 3150)]);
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
    let transactions = vec![income, expense, transfer];
    let zone = jiff::tz::TimeZone::fixed(jiff::tz::Offset::from_hours(8).unwrap());
    let selected = day("2026-11-13");
    let mut sources = ConfirmedRecords {
        transactions: Some(transactions.into()),
        ..Default::default()
    };
    let money = timeline::project(&sources.on(selected, &zone));
    assert_eq!(
        sources.on(day("2026-11-14"), &zone).previous,
        Some(selected)
    );
    assert_eq!(sources.on(day("2026-11-12"), &zone).next, Some(selected));
    assert_eq!(money.len(), 4);
    assert!(
        matches!(&money[0], timeline::Row::Header(h) if h.spending == Some(3150) && h.kcal.is_none())
    );
    assert_eq!(money[1].key(), "transaction:transfer");
    assert_eq!(money[2].key(), "transaction:expense");
    sources.meals = Some(meals.into());
    let all = sources.on(selected, &zone);
    assert!(matches!(&all.entries[0], Entry::Transaction(t) if t.id == "transfer"));
    assert!(matches!(&all.entries[1], Entry::Meal(m) if m.id == "lunch"));
    assert!(matches!(&all.entries[2], Entry::Transaction(t) if t.id == "expense"));
    let all_rows = timeline::project(&all);
    assert_eq!(all_rows.len(), 5);
    assert_eq!(all_rows[2].key(), "meal:lunch");
    assert!(
        matches!(&all_rows[0], timeline::Row::Header(h) if h.kcal == Some(300.0) && h.spending == Some(3150))
    );
}
