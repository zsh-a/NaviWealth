use jiff::civil::Date;
use navi_finance::{
    account::{Account, AccountPurpose, defaults},
    journal::{self, Entry, Source},
    plans::{self, Plan, Terms},
    repository,
};
use navi_storage::sqlite::Connection;

fn date(s: &str) -> Date {
    s.parse().unwrap()
}
fn entry(s: &str) -> Entry {
    Entry {
        id: s.into(),
        at: date(s).at(10, 0, 0, 0),
        payee: "".into(),
        note: "".into(),
        source: Source::Manual,
    }
}

#[test]
fn a_card_uses_the_closed_statement_not_new_spending() {
    let bank = Account::parse("资产:工资卡").unwrap();
    let card = Account::parse("负债:卡").unwrap();
    let plan = Plan {
        terms: Terms::Card {
            statement_day: 31,
            due_day: 8,
        },
        funding: Some(bank.clone()),
    };
    let today = date("2026-03-05");
    let unknown = plan.due(&card, &[], &[], today).unwrap();
    assert_eq!(unknown.amounts, None);
    assert_eq!(unknown.statement, Some(date("2026-02-28")));
    assert_eq!(unknown.day, date("2026-03-08"));
    let entries = vec![
        journal::opening(entry("2026-02-03"), &card, -10_000).unwrap(),
        journal::repay(entry("2026-03-02"), &bank, &card, 4_000, 0).unwrap(),
        journal::spend(
            entry("2026-03-03"),
            &card,
            &defaults::other_expense(),
            9_000,
        )
        .unwrap(),
    ];
    let due = plan
        .due(&card, &entries, &[], today)
        .unwrap()
        .amounts
        .unwrap();
    assert_eq!(
        (due.billed, due.paid, due.principal, due.upcoming),
        (10_000, 4000, 6000, 6000)
    );
    let next = plan.due(&card, &entries, &[], date("2026-03-31")).unwrap();
    assert_eq!(next.day, date("2026-04-08"));
    assert_eq!(next.amounts.unwrap().billed, 15_000);
}

#[test]
fn payments_advance_principal_only_and_preserve_end_of_month() {
    let bank = Account::parse("资产:银行").unwrap();
    let loan = Account::parse("负债:贷款").unwrap();
    let plan = Plan {
        terms: Terms::Loan {
            first_due: date("2026-01-31"),
            installments: 3,
            principal: 10_000,
            interest: 120,
        },
        funding: None,
    };
    let first = journal::repay(entry("2026-01-22"), &bank, &loan, 5000, 120).unwrap();
    first.validate().unwrap();
    assert_eq!(
        (
            first.amount_in(&bank),
            first.amount_in(&loan),
            first.amount_in(&defaults::expense("利息"))
        ),
        (-5120, 5000, 120)
    );
    let mut entries = vec![
        journal::opening(entry("2026-01-01"), &loan, -28000).unwrap(),
        first,
    ];
    let due = plan
        .due(&loan, &entries, &[], date("2026-01-29"))
        .unwrap()
        .amounts
        .unwrap();
    assert_eq!(
        (due.paid, due.principal, due.interest, due.upcoming),
        (5120, 5000, 0, 15120)
    );
    entries.push(journal::repay(entry("2026-01-30"), &bank, &loan, 5000, 0).unwrap());
    let second = plan.due(&loan, &entries, &[], date("2026-01-31")).unwrap();
    assert_eq!(
        (second.day, second.installments),
        (date("2026-02-28"), Some(2))
    );
    entries.push(journal::repay(entry("2026-02-23"), &bank, &loan, 10000, 120).unwrap());
    let last = plan.due(&loan, &entries, &[], date("2026-03-01")).unwrap();
    assert_eq!((last.day, last.installments), (date("2026-03-31"), Some(1)));
    assert_eq!(last.amounts.unwrap().upcoming, 8120);
    entries.push(journal::repay(entry("2026-03-18"), &bank, &loan, 8000, 120).unwrap());
    let done = plan.due(&loan, &entries, &[], date("2026-03-20")).unwrap();
    assert_eq!(
        (done.installments, done.amounts.unwrap().upcoming),
        (Some(0), 0)
    );
    assert!(journal::repay(entry("2026-02-23"), &bank, &loan, 10, -1).is_err());
    assert!(journal::repay(entry("2026-02-23"), &loan, &bank, 10, 0).is_err());
}

#[test]
fn plan_integrity_and_renames_cover_both_accounts() {
    let mut c = Connection::open_in_memory().unwrap();
    c.execute_batch(navi_finance::SCHEMA).unwrap();
    let bank = Account::parse("资产:银行").unwrap();
    let loan = Account::parse("负债:贷款").unwrap();
    for a in [&bank, &loan] {
        repository::create_account(&c, a).unwrap();
    }
    repository::set_account_purpose(&c, &loan, Some(AccountPurpose::Loan)).unwrap();
    let mut plan = Plan {
        terms: Terms::Card {
            statement_day: 10,
            due_day: 28,
        },
        funding: Some(bank.clone()),
    };
    assert!(plans::save(&c, &loan, Some(&plan)).is_err());
    plan.terms = Terms::Loan {
        first_due: date("2026-01-31"),
        installments: 3,
        principal: 10_000,
        interest: 120,
    };
    plans::save(&c, &loan, Some(&plan)).unwrap();
    let reserve = Plan {
        terms: Terms::Reserve { minor: 1000 },
        funding: None,
    };
    plans::save(&c, &bank, Some(&reserve)).unwrap();
    let renamed = Account::parse("资产:新银行").unwrap();
    let tx = c.transaction().unwrap();
    repository::rename_account(&tx, &bank, &renamed).unwrap();
    tx.commit().unwrap();
    let saved = plans::load(&c).unwrap();
    assert_eq!(saved[&loan].funding.as_ref(), Some(&renamed));
    assert_eq!(saved[&renamed], reserve);
    assert!(repository::set_account_purpose(&c, &loan, Some(AccountPurpose::Credit)).is_err());
    plans::save(&c, &loan, None).unwrap();
    assert!(repository::set_account_purpose(&c, &loan, Some(AccountPurpose::Credit)).is_ok());
    c.execute_batch("UPDATE finance_account_plans SET terms='{}'")
        .unwrap();
    assert!(plans::load(&c).is_err());
}

#[test]
fn only_checked_operating_cash_less_reserves_and_real_obligations_is_liquid() {
    use navi_finance::currency::Reporting;
    let bank = Account::parse("资产:银行").unwrap();
    let other = Account::parse("资产:未核对").unwrap();
    let loan = Account::parse("负债:贷款").unwrap();
    let mut entries = vec![
        journal::opening(entry("2026-01-01"), &bank, 50_000).unwrap(),
        journal::opening(entry("2026-01-01"), &loan, -20_000).unwrap(),
        journal::spend(
            entry("2026-01-02"),
            &other,
            &defaults::other_expense(),
            7_000,
        )
        .unwrap(),
    ];
    let plans = [
        (
            bank.clone(),
            Plan {
                terms: Terms::Reserve { minor: 3_000 },
                funding: None,
            },
        ),
        (
            loan.clone(),
            Plan {
                terms: Terms::Loan {
                    first_due: date("2026-01-31"),
                    installments: 2,
                    principal: 10_000,
                    interest: 120,
                },
                funding: Some(bank.clone()),
            },
        ),
    ]
    .into_iter()
    .collect();
    let project = |entries: &[journal::Transaction]| {
        plans::liquidity(
            &plans,
            entries,
            &[],
            &[],
            date("2026-01-15"),
            Reporting::cny(&[]),
        )
        .unwrap()
    };
    let view = project(&entries);
    assert_eq!(
        (view.cash, view.reserved, view.upcoming, view.available),
        (Some(50_000), Some(3_000), Some(10_120), Some(36_880))
    );
    entries.push(journal::repay(entry("2026-01-13"), &bank, &loan, 10_000, 120).unwrap());
    let paid = project(&entries);
    assert_eq!((paid.upcoming, paid.available), (Some(0), view.available));
    assert_eq!(project(&entries[1..]).available, None);
    assert_eq!(project(&entries[0..1]).upcoming, None);
}
