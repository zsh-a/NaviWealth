use jiff::{Timestamp, civil::date};
use navi_finance::{
    currency::{self, Currency, FxRate},
    holdings::{self, Kind, Quote, Security, Trade, store},
    journal::ExpenseType,
    repository, valuation,
};
fn fixture() -> navi_storage::sqlite::Connection {
    let c = navi_storage::memory(&[navi_finance::SCHEMA]).unwrap();
    repository::ensure_defaults(&c).unwrap();
    c
}
fn instant() -> Timestamp {
    "2026-11-15T08:30:00Z".parse().unwrap()
}

#[test]
fn historical_and_labeled_entries_share_an_archive_but_keep_their_own_checksums() {
    let c = fixture();
    let old = include_str!("fixtures/valuation-1.0.8.json");
    c.execute(
        "INSERT INTO finance_valuation_snapshots(day,captured_at,body)
         VALUES('2026-12-19','2026-12-19T08:30:00Z',?1)",
        [old],
    )
    .unwrap();
    let first = valuation::detail(&c, 1).unwrap();
    let mut entry = first.body.entries[0].clone();
    assert_eq!(entry.expense_type, ExpenseType::Routine);
    assert!(!entry.category_corrected);
    let capture = || valuation::record_current(&c, first.body.day, first.body.captured_at).unwrap();
    repository::save(&c, &entry).unwrap();
    let second = capture();
    entry.expense_type = ExpenseType::Fixed;
    entry.category_corrected = true;
    repository::save(&c, &entry).unwrap();
    let third = capture();
    assert_eq!(third.body.entries, [entry]);
    assert_eq!(valuation::load(&c).unwrap(), [first, second, third]);

    // None of these changes affects the derived net worth. The input
    // checksums must still reject them, including adding default labels.
    for (id, path, value) in [
        (1, "$.entries[0].note", "changed"),
        (1, "$.entries[0].expense_type", "routine"),
        (2, "$.entries[0].expense_type", "fixed"),
        (3, "$.entries[0].expense_type", "routine"),
    ] {
        let tx = c.unchecked_transaction().unwrap();
        tx.execute(
            "UPDATE finance_valuation_snapshots SET body=json_set(body,?2,?3) WHERE id=?1",
            navi_storage::sqlite::params![id, path, value],
        )
        .unwrap();
        assert!(matches!(
            valuation::detail(&tx, id),
            Err(valuation::Error::Invalid)
        ));
        tx.rollback().unwrap();
    }
}

#[test]
fn revisions_are_immutable_after_trade_quote_and_fx_changes() {
    let c = fixture();
    let day = date(2026, 11, 15);
    let security = Security::new_in("a", "Apple", Currency::USD).unwrap();
    let trade = Trade {
        id: "opening".into(),
        security: "a".into(),
        at: day.at(8, 0, 0, 0),
        kind: Kind::Opening,
        quantity: 10 * holdings::SCALE,
        price: 20 * holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: None,
    };
    store::add_trade(&c, Some(&security), &trade, day).unwrap();
    let first = valuation::record_current(&c, day, instant()).unwrap();
    assert_eq!(first.body.missing, vec![Currency::USD]);
    assert_eq!(valuation::recorded_trend(&c).unwrap(), [(day, None)]);
    assert_eq!(first.body.holdings[0].quantity, 10 * holdings::SCALE);
    currency::save_rate(
        &c,
        &FxRate {
            currency: Currency::USD,
            day,
            rate: 7_000_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    store::set_quote(
        &c,
        &Quote {
            security: "a".into(),
            day,
            price: 30 * holdings::SCALE,
        },
        day,
    )
    .unwrap();
    let second = valuation::record_current(&c, day, instant()).unwrap();
    assert_eq!(second.body.net, 210000);
    assert_eq!(
        valuation::recorded_trend(&c).unwrap(),
        [(day, Some(210000))]
    );
    assert!(second.body.missing.is_empty());
    assert_eq!(second.body.holdings[0].source, "manual");
    store::remove_trade(&c, "opening").unwrap();
    currency::save_rate(
        &c,
        &FxRate {
            currency: Currency::USD,
            day,
            rate: 8_000_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    let saved = valuation::load(&c).unwrap();
    assert_eq!(saved, vec![first, second]);
    assert_eq!(
        valuation::recorded_trend(&c).unwrap(),
        [(day, Some(210000))]
    );
}
#[test]
fn failed_insert_rolls_back_and_corrupt_totals_or_inputs_are_rejected() {
    let c = fixture();
    let day = date(2026, 11, 15);
    c.execute_batch("CREATE TRIGGER fail_snapshot BEFORE INSERT ON finance_valuation_snapshots BEGIN SELECT RAISE(ABORT,'disk full'); END;").unwrap();
    assert!(valuation::record_current(&c, day, instant()).is_err());
    assert!(valuation::load(&c).unwrap().is_empty());
    c.execute_batch("DROP TRIGGER fail_snapshot").unwrap();
    let saved = valuation::record_current(&c, day, instant()).unwrap();
    let mut bad = saved.body.clone();
    bad.net = 123;
    c.execute(
        "UPDATE finance_valuation_snapshots SET body=?1",
        [serde_json::to_string(&bad).unwrap()],
    )
    .unwrap();
    assert!(valuation::validate(&c).is_err());
    let mut bad = saved.body.clone();
    bad.ledger_fingerprint = "wrong".into();
    c.execute(
        "UPDATE finance_valuation_snapshots SET body=?1",
        [serde_json::to_string(&bad).unwrap()],
    )
    .unwrap();
    assert!(valuation::validate(&c).is_err());
}

#[test]
fn capture_rejects_fabricated_historical_day_and_allows_zero_manual_mark() {
    let c = fixture();
    let day = date(2026, 11, 15);
    assert!(valuation::record_current(&c, date(2026, 11, 1), instant()).is_err());
    let security = Security::new("zero", "Delisted").unwrap();
    let trade = Trade {
        id: "opening".into(),
        security: "zero".into(),
        at: day.at(8, 0, 0, 0),
        kind: Kind::Opening,
        quantity: holdings::SCALE,
        price: holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: None,
    };
    store::add_trade(&c, Some(&security), &trade, day).unwrap();
    store::set_quote(
        &c,
        &Quote {
            security: "zero".into(),
            day,
            price: 0,
        },
        day,
    )
    .unwrap();
    let saved = valuation::record_current(&c, day, instant()).unwrap();
    assert_eq!(saved.body.net, 0);
    assert_eq!(saved.body.holdings[0].price, Some(0));
    valuation::validate(&c).unwrap();
}

#[test]
fn migrated_snapshots_page_by_observation_time_and_id() {
    let c = fixture();
    let day = date(2026, 11, 15);
    let at = instant();
    let later = at.checked_add(jiff::Span::new().nanoseconds(1)).unwrap();
    assert!(valuation::record_if_absent(&c, day, at).unwrap());
    let newer = valuation::record_current(&c, day, later).unwrap();
    let tied = valuation::record_current(&c, day, later).unwrap();
    let backdated = valuation::record_current(&c, day, at).unwrap();

    assert!(!valuation::record_if_absent(&c, day, later).unwrap());
    let first = valuation::summaries(&c, day, day, None, 1).unwrap();
    assert_eq!(first[0].id, tied.id);
    let next = valuation::summaries(&c, day, day, Some(&first[0].cursor()), 2).unwrap();
    assert_eq!([next[0].id, next[1].id], [newer.id, backdated.id]);
    let last = valuation::summaries(&c, day, day, Some(&next[1].cursor()), 2).unwrap();
    assert_eq!(last.len(), 1);
    let offset = valuation::summary_page(&c, day, day, 1, 2).unwrap();
    assert_eq!(offset.total, 4);
    assert_eq!(offset.items, next);
    assert_eq!(offset.items[0].day, day);
    let exhausted = valuation::summary_page(&c, day, day, 4, 2).unwrap();
    assert_eq!(exhausted.total, 4);
    assert!(exhausted.items.is_empty());
    assert_eq!(valuation::detail(&c, newer.id).unwrap(), newer);
}

#[test]
fn latest_day_gaps_follow_insertion_revision_and_period_not_archive_time() {
    let c = fixture();

    let day = date(2026, 11, 15);
    let previous = day.yesterday().unwrap();
    let tomorrow = day.tomorrow().unwrap();
    let at = instant();
    let before = at.checked_sub(jiff::Span::new().hours(24)).unwrap();
    let after = at.checked_add(jiff::Span::new().hours(24)).unwrap();
    let complete = valuation::record_current(&c, previous, before).unwrap();
    assert_eq!(complete.body.net, 0);
    let add = |currency: Currency, id: &str| {
        let security = Security::new_in(id, id, currency).unwrap();
        store::add_trade(
            &c,
            Some(&security),
            &Trade {
                id: format!("opening-{id}"),
                security: id.into(),
                at: day.at(8, 0, 0, 0),
                kind: Kind::Opening,
                quantity: holdings::SCALE,
                price: 2 * holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            },
            day,
        )
        .unwrap();
    };
    add(Currency::USD, "dollar");
    let first = valuation::record_current(&c, day, at).unwrap();
    assert_eq!(first.body.missing, vec![Currency::USD]);
    currency::save_rate(
        &c,
        &FxRate {
            currency: Currency::USD,
            day,
            rate: 7_000_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    let later = at.checked_add(jiff::Span::new().nanoseconds(1)).unwrap();
    let second = valuation::record_current(&c, day, later).unwrap();
    assert!(second.body.missing.is_empty());
    add(Currency::HKD, "hk");
    let third = valuation::record_current(&c, day, at).unwrap();
    let fourth = valuation::record_current(&c, tomorrow, after).unwrap();
    assert_eq!(third.body.missing, vec![Currency::HKD]);
    assert_eq!(fourth.body.missing, vec![Currency::HKD]);
    assert_eq!(
        valuation::recorded_trend_between(&c, previous, tomorrow).unwrap(),
        [(previous, Some(0)), (day, None), (tomorrow, None)]
    );
    assert_eq!(valuation::recorded_trend(&c).unwrap().len(), 3);
    let page = valuation::summary_page(&c, day, tomorrow, 0, 3).unwrap();
    assert_eq!(page.total, 4);
    assert_eq!(
        page.items.iter().map(|row| row.id).collect::<Vec<_>>(),
        [fourth.id, second.id, third.id]
    );
    assert_eq!(page.items[2].net, third.body.net);
    let gaps = valuation::missing_day_page(&c, day, tomorrow, 0, 1).unwrap();
    assert_eq!(gaps.total, 2);
    assert_eq!(gaps.items[0].day, tomorrow);
    let gaps_next = valuation::missing_day_page(&c, day, tomorrow, 1, 1).unwrap();
    assert_eq!(gaps_next.total, 2);
    assert_eq!(gaps_next.items[0].day, day);
    assert_eq!(gaps_next.items[0].missing, [Currency::HKD]);
    assert_eq!(
        valuation::missing_day_page(&c, previous, previous, 0, 1)
            .unwrap()
            .total,
        0
    );
    assert_eq!(
        valuation::earliest_recorded_day(&c, day).unwrap(),
        Some(previous)
    );
    assert_eq!(
        valuation::earliest_recorded_day(&c, previous.yesterday().unwrap()).unwrap(),
        None
    );
    assert_eq!(valuation::detail(&c, first.id).unwrap(), first);
    assert_eq!(valuation::detail(&c, second.id).unwrap(), second);
}

#[test]
fn snapshot_keeps_rates_for_equal_assets_and_debt_but_not_unused_currencies() {
    use navi_finance::{
        account::Account,
        journal::{self, Entry, Source},
    };
    let c = fixture();
    let day = date(2026, 11, 15);
    let entry = Entry {
        id: "draw".into(),
        at: day.at(9, 0, 0, 0),
        payee: "Transfer".into(),
        note: String::new(),
        source: Source::Manual,
    };
    let debt = Account::parse("负债/USD:Credit").unwrap();
    let cash = Account::parse("资产/USD:Wallet").unwrap();
    repository::save(&c, &journal::transfer(entry, &debt, &cash, 100).unwrap()).unwrap();
    for currency in [Currency::HKD, Currency::USD] {
        currency::save_rate(
            &c,
            &FxRate {
                currency,
                day,
                rate: 7_000_000,
                source: "manual".into(),
            },
        )
        .unwrap();
    }
    let saved = valuation::record_current(&c, day, instant()).unwrap();
    let body = &saved.body;
    assert_eq!((body.assets, body.debt, body.net), (700, 700, 0));
    assert_eq!(body.rates.len(), 1);
    assert_eq!(body.rates[0].currency, Currency::USD);
    assert_eq!(valuation::load(&c).unwrap(), [saved]);
}
