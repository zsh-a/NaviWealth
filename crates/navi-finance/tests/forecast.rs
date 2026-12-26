use jiff::civil::{Date, date};
use navi_finance::{
    account::Account,
    currency::Reporting,
    forecast::{Fixed, Kind, Ledger, Source},
    journal::{self, Entry, Source as Origin},
    plans::{self, Plan, Terms},
};

fn entry(day: Date, id: &str) -> Entry {
    Entry {
        id: id.into(),
        at: day.at(12, 0, 0, 0),
        payee: String::new(),
        note: String::new(),
        source: Origin::Manual,
    }
}
fn monthly(name: &str, kind: Kind, due: Date, amount: i64, account: &Account) -> Fixed {
    Fixed {
        key: name.to_string(),
        name: name.to_string(),
        kind,
        account: Some(account.clone()),
        debt: None,
        first_amount: None,
        end: None,
        amount,
        months: 1,
        anchor: due.day(),
        due,
    }
}

#[test]
fn rent_then_card_before_salary_find_a_real_gap_without_pooling_wallets() {
    let bank = Account::parse("资产:工资卡").unwrap();
    let other = Account::parse("资产:储蓄").unwrap();
    let card = Account::parse("负债:卡").unwrap();
    let today = date(2027, 1, 1);
    let accounts = [bank.clone(), other.clone(), card.clone()];
    let mut entries = vec![
        journal::opening(entry(today, "cash"), &bank, 300_000).unwrap(),
        journal::opening(entry(today, "other"), &other, 500_000).unwrap(),
        journal::opening(entry(date(2026, 12, 20), "debt"), &card, -150_000).unwrap(),
    ];
    let available = plans::liquidity(
        &plans::Plans::new(),
        &entries,
        &[],
        &[],
        today,
        Reporting::cny(&[]),
    )
    .unwrap();
    assert_eq!(available.available, Some(800_000));
    let plans = [
        (
            card.clone(),
            Plan {
                funding: Some(bank.clone()),
                terms: Terms::Card {
                    statement_day: 31,
                    due_day: 8,
                },
            },
        ),
        (
            other.clone(),
            Plan {
                funding: None,
                terms: Terms::Reserve { minor: 40_000 },
            },
        ),
    ]
    .into_iter()
    .collect();
    let calculate = |entries: &[_], fixed: &[_], days| {
        Ledger {
            accounts: &accounts,
            archived: &[],
            checks: &[],
            entries,
            plans: &plans,
        }
        .forecast(today, days, fixed)
        .unwrap()
    };
    let rent = monthly("房租", Kind::Expense, date(2027, 1, 5), 250_000, &bank);
    let salary = monthly("工资", Kind::Income, date(2027, 1, 10), 600_000, &bank);
    let mut reminder = monthly(
        "信用卡还款",
        Kind::Repayment,
        date(2027, 1, 8),
        150_000,
        &bank,
    );
    reminder.debt = Some(card.clone());
    let fixed = [rent.clone(), salary.clone(), reminder.clone()];
    let week = calculate(&entries, &fixed, 7);
    assert_eq!(
        week.accounts[&bank].first_gap.unwrap().day,
        date(2027, 1, 8)
    );
    assert_eq!(week.series(&bank).len(), 8);
    let month = calculate(&entries, &fixed, 30);
    let row = &month.accounts[&bank];
    assert_eq!(row.closing, Some(500_000));
    assert_eq!(row.first_gap, row.low);
    let gap = row.first_gap.unwrap();
    assert_eq!((gap.day, gap.minor), (date(2027, 1, 8), -100_000));
    assert_eq!(month.covered, vec!["信用卡还款"]);
    let scenario = month
        .change_expense(&bank, rent.due, "房租", -50_000)
        .unwrap();
    assert_eq!((scenario.before, scenario.after), (250_000, 200_000));
    assert_eq!(scenario.projection.close_on(rent.due), Some(100_000));
    assert_eq!(scenario.projection.first_gap.unwrap().minor, -50_000);
    assert_eq!(scenario.projection.closing, Some(550_000));
    assert_eq!(row.close_on(rent.due), Some(50_000));
    assert_eq!(row.closing, Some(500_000));
    assert!(
        month
            .change_expense(&bank, rent.due, "房租", -250_001)
            .is_err()
    );
    assert!(
        month
            .change_expense(&other, rent.due, "房租", -50_000)
            .is_err()
    );
    assert!(
        month
            .change_expense(&bank, salary.due, "工资", -50_000)
            .is_err()
    );
    let mut second = rent.clone();
    second.key = "other-rent".into();
    let duplicate = calculate(&entries, &[rent.clone(), second], 30);
    assert_eq!(
        duplicate
            .change_expense(&bank, rent.due, "房租", -50_000)
            .err(),
        Some("ambiguous_expense")
    );
    let another = Fixed {
        key: "other".into(),
        debt: None,
        ..reminder.clone()
    };
    let separate = calculate(&entries, &[reminder.clone(), another], 7);
    assert_eq!(separate.covered, vec!["信用卡还款"]);
    assert_eq!(separate.accounts[&bank].closing, Some(0));
    assert_eq!(month.series(&bank)[7], gap);
    assert_eq!(month.series(&bank).len(), 31);
    assert_eq!(month.accounts[&other].closing, Some(500_000));
    assert_eq!(month.accounts[&other].reserved, 40_000);
    let early = monthly("工资", Kind::Income, date(2027, 1, 7), 600_000, &bank);
    let cleared = calculate(&entries, &[rent.clone(), early.clone()], 30);
    assert_eq!(cleared.accounts[&bank].first_gap, None);
    assert_eq!(cleared.accounts[&bank].closing, row.closing);
    let split = calculate(
        &entries,
        &[
            rent.clone(),
            Fixed {
                account: Some(other.clone()),
                ..early
            },
        ],
        30,
    );
    assert_eq!(split.accounts[&bank].first_gap, Some(gap));
    let mut same_day = salary;
    same_day.due = date(2027, 1, 8);
    assert_eq!(
        calculate(&entries, &[rent, same_day], 30).accounts[&bank].first_gap,
        None
    );
    entries.push(journal::repay(entry(today, "paid"), &bank, &card, 50_000, 0).unwrap());
    let partial = calculate(&entries, &fixed, 30);
    assert_eq!(partial.accounts[&bank].events[1].amount, Some(-100_000));
    assert_eq!(partial.accounts[&bank].closing, row.closing);
    entries.push(journal::repay(entry(today, "done"), &bank, &card, 100_000, 0).unwrap());
    let paid = calculate(&entries, &fixed, 30);
    assert_eq!(paid.accounts[&bank].events.len(), 2);
    assert_eq!(paid.accounts[&bank].closing, row.closing);
    entries.truncate(3);
    assert_eq!(
        calculate(&entries, &fixed, 30).series(&bank),
        month.series(&bank)
    );
}

#[test]
fn calendar_includes_today_and_clamps_recurrences_and_loan_without_drifting() {
    let bank = Account::parse("资产:Cash").unwrap();
    let loan = Account::parse("负债:Loan").unwrap();
    let today = date(2027, 1, 1);
    let first = date(2027, 1, 31);
    let entries = [
        journal::opening(entry(today, "cash"), &bank, 78_000).unwrap(),
        journal::opening(entry(today, "debt"), &loan, -30_000).unwrap(),
    ];
    let accounts = [bank.clone(), loan.clone()];
    let plans = [(
        loan.clone(),
        Plan {
            funding: Some(bank.clone()),
            terms: Terms::Loan {
                first_due: first,
                installments: 3,
                principal: 10_000,
                interest: 120,
            },
        },
    )]
    .into_iter()
    .collect();
    let fixed = [monthly("Music", Kind::Expense, first, 2000, &bank)];
    let data = Ledger {
        accounts: &accounts,
        archived: &[],
        checks: &[],
        entries: &entries,
        plans: &plans,
    };
    let before = today.yesterday().unwrap();
    let earlier = data.forecast(before, 30, &fixed).unwrap();
    assert!(earlier.accounts[&bank].events.is_empty());
    assert_eq!(
        plans[&loan]
            .due(&loan, &entries, &[], today)
            .unwrap()
            .amounts
            .unwrap()
            .upcoming,
        10_120
    );
    let end = data.forecast(today, 30, &fixed).unwrap();
    assert_eq!(end.accounts[&bank].closing, Some(65_880));
    let future = data.forecast(today, 90, &fixed).unwrap();
    assert_eq!(future.accounts[&bank].closing, Some(41_640));
    assert_eq!(
        future.accounts[&bank]
            .events
            .iter()
            .map(|e| e.day)
            .collect::<Vec<_>>(),
        vec![
            first,
            first,
            date(2027, 2, 28),
            date(2027, 2, 28),
            date(2027, 3, 31),
            date(2027, 3, 31)
        ]
    );
    assert_eq!(future.series(&bank).len(), 91);
    let overdue = data.forecast(date(2027, 2, 2), 7, &[]).unwrap();
    assert_eq!(overdue.series(&bank)[0].minor, 67_880);
    assert_eq!(overdue.accounts[&bank].events[0].day, first);
    assert!(data.forecast(today, 14, &[]).is_err());
}

#[test]
fn never_spend_unchecked_or_archived_funds_and_only_charge_credit_at_settlement() {
    let today = date(2027, 1, 4);
    let cash = Account::parse("资产:Cash").unwrap();
    let ignored = Account::parse("资产:Inactive").unwrap();
    let card = Account::parse("负债:Card").unwrap();
    let usd = Account::parse("资产/USD:Wallet").unwrap();
    let accounts = [cash.clone(), ignored.clone(), card.clone(), usd.clone()];
    let entries = [
        journal::opening(entry(date(2026, 12, 28), "card"), &card, -3_000).unwrap(),
        journal::opening(entry(today, "usd"), &usd, 10_000).unwrap(),
        journal::spend(
            entry(today, "fee"),
            &card,
            &navi_finance::account::defaults::other_expense(),
            1_200,
        )
        .unwrap(),
    ];
    let plans = [(
        card.clone(),
        Plan {
            funding: Some(cash.clone()),
            terms: Terms::Card {
                statement_day: 31,
                due_day: 8,
            },
        },
    )]
    .into_iter()
    .collect();
    let fixed = [
        monthly("Membership", Kind::Expense, date(2027, 1, 15), 2_500, &card),
        monthly("Bills", Kind::Expense, today, 5_000, &ignored),
    ];
    let data = Ledger {
        accounts: &accounts,
        archived: std::slice::from_ref(&ignored),
        entries: &entries,
        checks: &[],
        plans: &plans,
    };
    let future = data.forecast(today, 90, &fixed).unwrap();
    assert!(!future.accounts.contains_key(&ignored));
    assert_eq!(future.unassigned.len(), 4);
    assert_eq!(future.unassigned[3].day, date(2027, 4, 4));
    assert_eq!(future.accounts[&usd].closing, Some(10_000));
    assert_eq!(future.series(&usd).len(), 91);
    assert_eq!(future.accounts[&cash].first_gap, None);
    assert!(future.series(&cash).is_empty());
    let items = &future.accounts[&cash].events;
    assert_eq!(
        (items[0].day, items[0].amount),
        (date(2027, 1, 8), Some(-3_000))
    );
    assert!(matches!(
        items[1].source,
        Source::Debt {
            estimated_bill: true,
            ..
        }
    ));
    assert_eq!(
        (items[1].day, items[1].amount),
        (date(2027, 2, 8), Some(-1_200))
    );
    assert_eq!(
        (items[2].day, items[2].amount),
        (date(2027, 2, 8), Some(-2_500))
    );
    let monthly = data.forecast(today, 30, &fixed).unwrap();
    assert_eq!(monthly.accounts[&cash].events.len(), 1);
    assert_eq!(monthly.unassigned.len(), 1);
    let no_billing = Ledger {
        plans: &Default::default(),
        ..data
    };
    let pending = no_billing.forecast(today, 30, &fixed[..1]).unwrap();
    assert_eq!(pending.unassigned.len(), 1);
    assert!(
        matches!(&pending.unassigned[0].source, Source::CardPurchase { account, .. } if *account == card)
    );
    assert!(pending.accounts[&cash].events.is_empty());
    let foreign = Fixed {
        account: Some(usd),
        ..fixed[0].clone()
    };
    assert!(data.forecast(today, 7, &[foreign]).is_err());
}

#[test]
fn a_posted_payment_can_only_cover_one_plan_and_undo_restores_the_gap() {
    let today = date(2027, 5, 10);
    let bank = Account::parse("资产:Bank").unwrap();
    let card = Account::parse("负债:Credit").unwrap();
    let plans = plans::Plans::new();
    let accounts = [bank.clone(), card.clone()];
    let entries = [
        journal::opening(entry(today, "bank"), &bank, 15_000).unwrap(),
        journal::repay(entry(today, "charge"), &bank, &card, 10_000, 0).unwrap(),
    ];
    let due = date(2027, 5, 13);
    let mut fixed = [
        monthly("One", Kind::Repayment, due, 10_000, &bank),
        monthly("Two", Kind::Repayment, due, 10_000, &bank),
    ];
    for plan in &mut fixed {
        plan.debt = Some(card.clone());
    }
    let forecast = |entries: &[_]| {
        Ledger {
            accounts: &accounts,
            entries,
            checks: &[],
            archived: &[],
            plans: &plans,
        }
        .forecast(today, 7, &fixed)
        .unwrap()
    };
    let paid = forecast(&entries);
    assert_eq!(paid.covered, ["One"]);
    assert_eq!(paid.accounts[&bank].events.len(), 1);
    assert_eq!(paid.accounts[&bank].closing, Some(-5_000));
    let undone = forecast(&entries[..1]);
    assert!(undone.covered.is_empty());
    assert_eq!(undone.accounts[&bank].events.len(), 2);
    assert_eq!(
        undone.accounts[&bank].first_gap,
        paid.accounts[&bank].first_gap
    );
}

#[test]
fn a_card_is_identified_by_its_liability_not_by_the_amount_or_funding_account() {
    let today = date(2027, 1, 1);
    let bank = Account::parse("资产:工资卡").unwrap();
    let a = Account::parse("负债:甲卡").unwrap();
    let b = Account::parse("负债:乙卡").unwrap();
    let accounts = [bank.clone(), a.clone(), b.clone()];
    let entries = vec![
        journal::opening(entry(today, "cash"), &bank, 200_000).unwrap(),
        journal::opening(entry(date(2026, 12, 20), "a"), &a, -150_000).unwrap(),
        journal::opening(entry(date(2026, 12, 20), "b"), &b, -150_000).unwrap(),
    ];
    let plans = [(
        a.clone(),
        Plan {
            funding: Some(bank.clone()),
            terms: Terms::Card {
                statement_day: 31,
                due_day: 8,
            },
        },
    )]
    .into_iter()
    .collect();
    let ledger = Ledger {
        accounts: &accounts,
        archived: &[],
        entries: &entries,
        checks: &[],
        plans: &plans,
    };
    let mut reminder = monthly("还款", Kind::Repayment, date(2027, 1, 8), 150_000, &bank);
    for debt in [None, Some(b.clone())] {
        reminder.debt = debt;
        let forecast = ledger
            .forecast(today, 7, std::slice::from_ref(&reminder))
            .unwrap();
        assert!(forecast.covered.is_empty());
        assert_eq!(forecast.accounts[&bank].events.len(), 2);
        assert_eq!(forecast.accounts[&bank].first_gap.unwrap().minor, -100_000);
    }
    reminder.debt = Some(a.clone());
    reminder.amount = 120_000;
    let linked = ledger
        .forecast(today, 90, std::slice::from_ref(&reminder))
        .unwrap();
    assert_eq!(linked.accounts[&bank].closing, Some(50_000));
    assert_eq!(linked.covered, ["还款"]);
    let mut paid = entries.clone();
    paid.push(journal::repay(entry(date(2027, 1, 7), "paid"), &bank, &a, 150_000, 0).unwrap());
    reminder.amount = 150_000;
    reminder.debt = Some(b);
    let after = Ledger {
        entries: &paid,
        ..ledger
    }
    .forecast(date(2027, 1, 7), 7, &[reminder])
    .unwrap();
    assert!(after.covered.is_empty());
    assert_eq!(after.accounts[&bank].closing, Some(-100_000));
}

#[test]
fn an_override_affects_only_the_next_occurrence_and_end_date_is_inclusive() {
    let today = date(2027, 1, 1);
    let bank = Account::parse("资产:Bank").unwrap();
    let accounts = [bank.clone()];
    let entries = [journal::opening(entry(today, "cash"), &bank, 40_000).unwrap()];
    let ledger = Ledger {
        accounts: &accounts,
        entries: &entries,
        archived: &[],
        checks: &[],
        plans: &Default::default(),
    };
    let mut plan = monthly("Rent", Kind::Expense, date(2027, 1, 31), 15_000, &bank);
    plan.first_amount = Some(10_000);
    plan.end = Some(date(2027, 2, 28));
    let result = ledger
        .forecast(today, 90, std::slice::from_ref(&plan))
        .unwrap();
    let row = &result.accounts[&bank];
    assert_eq!(
        row.events
            .iter()
            .map(|e| (e.day, e.amount))
            .collect::<Vec<_>>(),
        [
            (date(2027, 1, 31), Some(-10_000)),
            (date(2027, 2, 28), Some(-15_000))
        ]
    );
    assert_eq!(row.closing, Some(15_000));
    plan.end = Some(today);
    assert!(ledger.forecast(today, 90, &[plan]).is_err());
}
