use jiff::civil::date;
use navi_finance::{
    account::{Account, AccountPurpose},
    assets,
    holdings::{self, Book, Error, Kind, Quote, Security, Trade, store},
    journal::{self, Entry, Source},
    repository,
};
fn db() -> navi_storage::sqlite::Connection {
    let c = navi_storage::memory(&[navi_finance::SCHEMA]).unwrap();
    repository::ensure_defaults(&c).unwrap();
    repository::create_account(&c, &cash()).unwrap();
    c
}
fn cash() -> Account {
    Account::parse("资产:券商现金").unwrap()
}
fn trade(id: &str, kind: Kind, q: &str, p: &str, fee: i64, day: i8) -> Trade {
    Trade {
        id: id.into(),
        security: "etf".into(),
        at: date(2026, 11, day).at(12, 0, 0, 0),
        kind,
        quantity: holdings::parse_units(q).unwrap(),
        price: holdings::parse_units(p).unwrap(),
        amount: 0,
        fee,
        cash: if kind == Kind::Opening {
            None
        } else {
            Some(cash())
        },
    }
}
#[test]
fn fractional_average_cost_partial_sale_dividend_and_full_close_are_exact() {
    let s = Security::new("etf", "指数ETF").unwrap();
    let mut trades = vec![
        trade("a", Kind::Buy, "10.5", "1.2345", 5, 1),
        trade("b", Kind::Buy, "4.5", "2", 0, 2),
        trade("c", Kind::Sell, "6", "2.1", 3, 3),
    ];
    let (p, _) = holdings::replay(&s, &trades, date(2026, 11, 3)).unwrap();
    assert_eq!(p.closed_at, None);
    assert_eq!((p.quantity, p.cost, p.realized), (9_000_000, 1321, 377));
    trades.push(Trade {
        amount: 250,
        quantity: 0,
        price: 0,
        ..trade("d", Kind::Dividend, "0", "0", 10, 4)
    });
    trades.push(trade("e", Kind::Sell, "9", "2.1", 2, 5));
    let (p, entries) = holdings::replay(&s, &trades, date(2026, 11, 5)).unwrap();
    assert_eq!(p.closed_at, Some(trades[4].at));
    trades.push(trade("f", Kind::Buy, "1", "2", 0, 6));
    trades.push(trade("g", Kind::Sell, "1", "2", 0, 8));
    assert_eq!(
        holdings::replay(&s, &trades, date(2026, 11, 7))
            .unwrap()
            .0
            .closed_at,
        None
    );
    assert_eq!(
        holdings::replay(&s, &trades, date(2026, 11, 8))
            .unwrap()
            .0
            .closed_at,
        Some(trades[6].at)
    );
    assert_eq!(
        (p.quantity, p.cost, p.realized, p.dividends),
        (0, 0, 944, 240)
    );
    assert!(entries.iter().all(|t| t.validate().is_ok()));
    assert!(holdings::parse_units("1.0000001").is_none());
    assert!(holdings::parse_units("1e2").is_none());
    assert_eq!(holdings::format_units(1_234_500), "1.2345");
}
#[test]
fn trades_and_cash_commit_together_and_unsafe_history_edits_roll_back() {
    let c = db();
    let s = Security::new("etf", "指数ETF").unwrap();
    let today = date(2026, 11, 15);
    c.execute_batch("CREATE TRIGGER fail_cost BEFORE INSERT ON finance_postings WHEN NEW.account LIKE '资产:持仓%' BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    assert!(
        store::add_trade(
            &c,
            Some(&s),
            &trade("buy", Kind::Buy, "100", "4", 5, 1),
            today
        )
        .is_err()
    );
    assert!(store::load(&c).unwrap().securities.is_empty());
    assert!(repository::transactions(&c).unwrap().is_empty());
    c.execute_batch("DROP TRIGGER fail_cost").unwrap();
    store::add_trade(
        &c,
        Some(&s),
        &trade("buy", Kind::Buy, "100", "4", 5, 1),
        today,
    )
    .unwrap();
    store::add_trade(&c, None, &trade("sell", Kind::Sell, "40", "5", 2, 3), today).unwrap();
    let before = repository::transactions(&c).unwrap();
    assert!(matches!(
        store::remove_trade(&c, "buy"),
        Err(Error::Oversell)
    ));
    assert!(matches!(
        store::add_trade(
            &c,
            None,
            &trade("early", Kind::Sell, "1", "5", 0, 1).with_early_time(),
            today
        ),
        Err(Error::Oversell)
    ));
    assert_eq!(repository::transactions(&c).unwrap(), before);
    let buy = before.iter().find(|entry| entry.id == "trade:buy").unwrap();
    assert!(repository::remove_confirmed(&c, buy).is_err());
    let fake = journal::opening(
        Entry {
            id: "fake".into(),
            at: today.at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        },
        &s.account,
        50,
    )
    .unwrap();
    assert!(repository::save(&c, &fake).is_err());
    repository::validate(&c).unwrap();
    let renamed = Account::parse("资产:证券现金").unwrap();
    let tx = c.unchecked_transaction().unwrap();
    repository::rename_account(&tx, &cash(), &renamed).unwrap();
    tx.commit().unwrap();
    repository::validate(&c).unwrap();
    assert!(
        store::load(&c)
            .unwrap()
            .trades
            .iter()
            .all(|t| t.cash.as_ref() == Some(&renamed))
    );
    store::remove_trade(&c, "sell").unwrap();
    assert_eq!(
        store::load(&c)
            .unwrap()
            .position(&s, today)
            .unwrap()
            .quantity,
        100_000_000
    );
}
trait Early {
    fn with_early_time(self) -> Self;
}

impl Early for Trade {
    fn with_early_time(mut self) -> Self {
        self.at = self.at.date().at(8, 0, 0, 0);
        self
    }
}
#[test]
fn settlements_honor_current_purpose_and_archive_state_without_affecting_replay() {
    let db = db();

    repository::set_account_purpose(&db, &cash(), Some(AccountPurpose::Bank)).unwrap();
    let security = Security::new("etf", "ETF").unwrap();
    let today = date(2026, 11, 15);
    let buy = trade("buy", Kind::Buy, "10", "2", 0, 1);
    store::add_trade(&db, Some(&security), &buy, today).unwrap();
    let mut sell = trade("sell", Kind::Sell, "10", "3", 0, 2);
    for purpose in [AccountPurpose::Cash, AccountPurpose::Wallet] {
        repository::set_account_purpose(&db, &cash(), Some(purpose)).unwrap();
        assert!(matches!(
            store::add_trade(&db, None, &sell, today),
            Err(Error::Cash)
        ));
        assert_eq!(
            store::load(&db).unwrap().trades.as_slice(),
            std::slice::from_ref(&buy)
        );
    }
    repository::set_account_purpose(&db, &cash(), Some(AccountPurpose::Bank)).unwrap();
    repository::set_account_archived(&db, &cash(), true).unwrap();
    assert!(matches!(
        store::add_trade(&db, None, &sell, today),
        Err(Error::Cash)
    ));
    let broker = Account::parse("资产:证券资金账户").unwrap();
    repository::create_account(&db, &broker).unwrap();
    repository::set_account_purpose(&db, &broker, Some(AccountPurpose::Brokerage)).unwrap();
    sell.cash = Some(broker);
    store::add_trade(&db, None, &sell, today).unwrap();
    repository::validate(&db).unwrap();
    assert_eq!(store::load(&db).unwrap().trades, [buy, sell]);
}
#[test]
fn dated_prices_replace_cost_in_net_worth_and_never_backfill_the_past() {
    let c = db();
    let s = Security::new("etf", "指数ETF").unwrap();
    let today = date(2026, 11, 15);
    store::add_trade(
        &c,
        Some(&s),
        &trade("opening", Kind::Opening, "100", "4", 0, 1),
        today,
    )
    .unwrap();
    let marked = store::set_quote(
        &c,
        &Quote {
            security: s.id.clone(),
            day: date(2026, 11, 10),
            price: 5_000_000,
        },
        today,
    )
    .unwrap();
    assert_eq!(
        marked
            .book
            .overview_with_rates(&marked.entries, date(2026, 11, 9), &[])
            .unwrap()
            .snapshot
            .net,
        40000
    );
    assert_eq!(
        marked
            .book
            .overview_with_rates(&marked.entries, today, &[])
            .unwrap()
            .snapshot
            .net,
        50000
    );
    assert_eq!(assets::snapshot(&marked.entries, today).net, 40000);
    assert_eq!(
        marked.book.position(&s, today).unwrap().unrealized(),
        Some(10000)
    );
    let unpriced = Book {
        quotes: vec![],
        ..marked.book
    };
    assert_eq!(
        unpriced
            .overview_with_rates(&marked.entries, today, &[])
            .unwrap()
            .snapshot
            .net,
        40000
    );
    let zero = store::set_quote(
        &c,
        &Quote {
            security: s.id.clone(),
            day: today,
            price: 0,
        },
        today,
    )
    .unwrap();
    assert_eq!(
        zero.book
            .overview_with_rates(&zero.entries, today, &[])
            .unwrap()
            .snapshot
            .net,
        0
    );
    assert!(journal::spending(&zero.entries, date(2026, 11, 1), today).is_empty());
    repository::validate(&c).unwrap();
}

#[test]
fn foreign_trades_preserve_native_cost_and_reject_wrong_currency_atomically() {
    use navi_finance::currency::Currency;
    let c = db();
    let today = date(2026, 11, 15);
    for currency in [Currency::HKD, Currency::USD] {
        let native_cash = cash().in_currency(currency);
        repository::create_account(&c, &native_cash).unwrap();
        let s = Security::new_in(
            &format!("etf-{currency}"),
            &format!("ETF {currency}"),
            currency,
        )
        .unwrap();
        let make = |id: &str, kind, q, p, fee, day| Trade {
            id: format!("{currency}-{id}"),
            security: s.id.clone(),
            cash: Some(native_cash.clone()),
            ..trade(id, kind, q, p, fee, day)
        };
        let wrong = Trade {
            cash: Some(cash()),
            ..make("bad", Kind::Buy, "10", "20", 5, 1)
        };
        assert!(matches!(
            store::add_trade(&c, Some(&s), &wrong, today),
            Err(Error::Cash)
        ));
        assert!(!store::load(&c).unwrap().securities.contains(&s));
        store::add_trade(
            &c,
            Some(&s),
            &make("buy", Kind::Buy, "10", "20", 5, 1),
            today,
        )
        .unwrap();
        store::add_trade(&c, None, &make("sell", Kind::Sell, "5", "30", 2, 2), today).unwrap();
        let dividend = Trade {
            amount: 100,
            ..make("div", Kind::Dividend, "0", "0", 1, 3)
        };
        let saved = store::add_trade(&c, None, &dividend, today).unwrap();
        let p = saved.book.position(&s, today).unwrap();
        assert_eq!(
            (p.quantity, p.cost, p.realized, p.dividends),
            (5_000_000, 10002, 4995, 99)
        );
        for entry in saved.entries.iter().filter(|t| match &t.source {
            Source::Investment { trade_id } => trade_id.starts_with(currency.code()),
            _ => false,
        }) {
            assert!(
                entry
                    .postings
                    .iter()
                    .all(|p| p.account.currency() == currency)
            );
        }
        store::validate(&c).unwrap();
    }
}
#[test]
fn multi_currency_overview_converts_marks_and_exposes_dated_missing_rates() {
    use navi_finance::currency::{Currency, FxRate};
    let c = db();
    let day = date(2026, 11, 15);
    let s = Security::new_in("etf", "US ETF", Currency::USD).unwrap();
    let saved = store::add_trade(
        &c,
        Some(&s),
        &trade("opening", Kind::Opening, "10", "20", 0, 1),
        day,
    )
    .unwrap();
    let missing = saved
        .book
        .overview_with_rates(&saved.entries, day, &[])
        .unwrap();
    assert_eq!(missing.snapshot.net, 0);
    assert_eq!(missing.missing, vec![Currency::USD]);
    let rate = FxRate {
        currency: Currency::USD,
        day,
        rate: 7_000_000,
        source: "manual".into(),
    };
    let past = saved
        .book
        .overview_with_rates(
            &saved.entries,
            date(2026, 11, 14),
            std::slice::from_ref(&rate),
        )
        .unwrap();
    assert_eq!(past.missing, vec![Currency::USD]);
    let valued = store::set_quote(
        &c,
        &Quote {
            security: s.id.clone(),
            day,
            price: 30_000_000,
        },
        day,
    )
    .unwrap();
    let result = valued
        .book
        .overview_with_rates(&valued.entries, day, &[rate])
        .unwrap();
    assert_eq!(result.snapshot.net, 210000);
    assert!(result.missing.is_empty());
}

#[test]
fn daily_range_matches_individual_valuations_across_changes_gaps_and_overflow() {
    use navi_finance::currency::{Currency, FxRate};
    let day = |d| date(2026, 11, d);
    let security = Security::new_in("etf", "US ETF", Currency::USD).unwrap();
    let book = Book {
        securities: vec![security.clone()],
        trades: vec![trade("opening", Kind::Opening, "10", "20", 0, 3)],
        // Input order is authoritative for equal-date quotes (manual mark last).
        quotes: [(9, 8), (4, 22), (9, 10_000)]
            .map(|(d, price)| Quote {
                security: security.id.clone(),
                day: day(d),
                price: price * holdings::SCALE,
            })
            .to_vec(),
    };
    let (_, mut entries) = holdings::replay(&security, &book.trades, day(20)).unwrap();
    let cash_entry = journal::opening(
        Entry {
            id: "cash".into(),
            at: day(12).at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        },
        &cash(),
        1000,
    )
    .unwrap();
    entries.insert(0, cash_entry);
    let rates = [
        (11, 6_000_000, "ecb"),
        (8, i64::MAX, "manual"),
        (5, 7_000_000, "manual"),
        (11, 7_000_001, "manual"),
        (5, -1, "invalid"),
    ]
    .map(|(d, rate, source)| FxRate {
        currency: Currency::USD,
        day: day(d),
        rate,
        source: source.into(),
    });
    let checks = std::cell::Cell::new(0);
    assert!(
        book.valuation_range_until(
            &entries,
            navi_finance::currency::Reporting::cny(&rates),
            day(1),
            day(15),
            || {
                let count = checks.get() + 1;
                checks.set(count);
                count > 16
            }
        )
        .is_none()
    );
    // Cover both first-entry clipping and the running balance at a mid-history start.
    for start in [1, 6, 10, 12] {
        let series = book.valuation_range(&entries, &rates, day(start), day(15));
        assert_eq!(series.first().unwrap().0, day(start.max(3)));
        assert_eq!(series.last().unwrap().0, day(15));
        for (at, actual) in series {
            let expected = book.overview_with_rates(&entries, at, &rates);
            assert_eq!(expected.is_err(), (9..=10).contains(&at.day()));
            assert_eq!(
                actual.map_err(|e| e.to_string()),
                expected.map_err(|e| e.to_string()),
                "{at}"
            );
        }
    }
}

/// The range and the validation move forward once; `position` replays from the
/// start. They must agree, including after a rejected or unrepresentable trade.
#[test]
fn moving_forward_matches_a_full_replay_for_random_books() {
    let mut state = 7_u64;
    let mut random = |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    let (mut valid, mut invalid) = (0, 0);
    for round in 0..300 {
        let mut book = Book::default();
        let mut entries = vec![];
        for id in ["a", "b", "c"] {
            let security = Security::new(id, id).unwrap();
            for index in 0..random(7) {
                let kind = [Kind::Buy, Kind::Buy, Kind::Sell, Kind::Dividend][random(4) as usize];
                let mut row = trade(
                    &format!("{id}{index}"),
                    kind,
                    &(1 + random(4)).to_string(),
                    "10",
                    0,
                    1 + random(20) as i8,
                );
                row.security = id.into();
                row.cash = Some(cash());
                if kind == Kind::Dividend {
                    (row.quantity, row.price, row.amount) = (0, 0, 100);
                }
                book.trades.push(row);
            }
            for _ in 0..random(9) {
                book.quotes.push(Quote {
                    security: id.into(),
                    day: date(2026, 11, 1 + random(20) as i8),
                    price: if round % 5 == 0 && random(6) == 0 {
                        i64::MAX
                    } else {
                        (1 + random(30) as i64) * holdings::SCALE
                    },
                });
            }
            if let Ok((_, generated)) =
                holdings::replay(&security, &book.trades, date(2026, 11, 30))
            {
                entries.extend(generated);
            }
            book.securities.push(security);
        }
        for (day, actual) in
            book.valuation_range(&entries, &[], date(2026, 11, 3), date(2026, 11, 22))
        {
            assert_eq!(
                actual.map_err(|e| e.to_string()),
                book.overview_with_rates(&entries, day, &[])
                    .map_err(|e| e.to_string()),
                "round {round}, {day}"
            );
        }
        let expected = book.securities.iter().try_for_each(|security| {
            (1..=20).try_for_each(|day| book.position(security, date(2026, 11, day)).map(|_| ()))
        });
        if expected.is_ok() {
            valid += 1;
        } else {
            invalid += 1;
        }
        assert_eq!(
            book.validate_values().map_err(|e| e.to_string()),
            expected.map_err(|e| e.to_string()),
            "round {round}"
        );
    }
    assert!(
        valid > 30 && invalid > 30,
        "{valid} valid, {invalid} invalid"
    );
}

#[test]
fn trade_update_restore_rename_and_quote_withdrawal_preserve_invariants() {
    use navi_finance::holdings::SCALE;
    let c = db();

    let today = date(2026, 11, 20);
    let sec = Security::new("etf", "CSI 300").unwrap();
    let other = Security::new("bond", "Treasury").unwrap();
    let buy = Trade {
        cash: Some(cash()),
        ..trade("buy-1", Kind::Buy, "100", "4", 100, 1)
    };
    let sell = Trade {
        cash: Some(cash()),
        ..trade("sell-1", Kind::Sell, "40", "5", 50, 5)
    };
    store::add_trade(&c, Some(&sec), &buy, today).unwrap();
    store::add_trade(&c, None, &sell, today).unwrap();
    store::add_trade(
        &c,
        Some(&other),
        &Trade {
            security: other.id.clone(),
            ..trade("open-2", Kind::Opening, "10", "10", 0, 1)
        },
        today,
    )
    .unwrap();

    // Editing a trade recalculates cost, realized gain and cash postings atomically.
    let edited_buy = Trade {
        quantity: 80 * SCALE,
        price: 4_500_000,
        ..buy.clone()
    };
    let saved = store::update_trade(&c, &edited_buy, today).unwrap();
    let pos = saved.book.position(&sec, today).unwrap();
    assert_eq!(pos.quantity, 40 * SCALE);
    assert_eq!(pos.cost, 18050);
    store::validate(&c).unwrap();

    // An edit that would cause a subsequent oversell is rejected without mutation.
    let bad_buy = Trade {
        quantity: 20 * SCALE,
        ..edited_buy.clone()
    };
    assert!(matches!(
        store::update_trade(&c, &bad_buy, today),
        Err(Error::Oversell)
    ));
    assert_eq!(
        store::load(&c)
            .unwrap()
            .position(&sec, today)
            .unwrap()
            .quantity,
        40 * SCALE
    );

    // Deleting and restoring a trade preserves exact history and rejects duplicate restore.
    let removed = store::remove_trade(&c, &sell.id).unwrap();
    assert_eq!(
        removed.book.position(&sec, today).unwrap().quantity,
        80 * SCALE
    );
    let restored = store::restore_trade(&c, &sell, today).unwrap();
    assert_eq!(
        restored.book.position(&sec, today).unwrap().quantity,
        40 * SCALE
    );
    assert!(matches!(
        store::restore_trade(&c, &sell, today),
        Err(Error::Duplicate)
    ));
    store::validate(&c).unwrap();

    // Renaming updates security name and generated journal payees while enforcing uniqueness.
    assert!(matches!(
        store::rename_security(&c, &sec.id, "treasury"),
        Err(Error::Duplicate)
    ));
    let renamed = store::rename_security(&c, &sec.id, "CSI 300 ETF").unwrap();
    let updated_sec = renamed
        .book
        .securities
        .iter()
        .find(|s| s.id == sec.id)
        .unwrap();
    assert_eq!(updated_sec.name, "CSI 300 ETF");
    assert!(
        renamed
            .entries
            .iter()
            .filter(|t| matches!(t.source, Source::Investment { ref trade_id } if trade_id == "buy-1" || trade_id == "sell-1"))
            .all(|t| t.payee == "CSI 300 ETF")
    );
    store::validate(&c).unwrap();

    // Withdrawing a manual quote removes it from active quotes and records an audit entry.
    let quote = Quote {
        security: sec.id.clone(),
        day: today,
        price: 5_200_000,
    };
    store::set_quote(&c, &quote, today).unwrap();
    assert_eq!(store::load(&c).unwrap().quotes.len(), 1);
    let retracted = store::remove_quote(&c, &quote).unwrap();
    assert!(retracted.book.quotes.is_empty());
    let changes: Vec<_> = navi_finance::history::audit(&c)
        .unwrap()
        .into_iter()
        .map(|r| r.price_change(&retracted.book.securities).unwrap())
        .collect();
    assert!(
        changes
            .iter()
            .any(|ch| ch.source.as_deref() == Some("manual_retracted") && ch.day == today)
    );
    store::validate(&c).unwrap();
}

#[test]
fn suggested_name_preserves_distinct_listings_disambiguates_collisions_and_fits_length() {
    use navi_finance::currency::Currency;
    let qqq = Security::new_in("s-qqq", "Invesco QQQ Trust, Series 1", Currency::USD).unwrap();
    let tqqq = Security::new_in("s-tqqq", "ProShares UltraPro QQQ", Currency::USD).unwrap();
    let goog = Security::new_in("s-goog", "Alphabet Inc.", Currency::USD).unwrap();
    let existing = vec![qqq, tqqq, goog];

    assert_eq!(
        holdings::suggested_name("ProShares Ultra QQQ", "QLD", &existing),
        "ProShares Ultra QQQ"
    );
    assert_eq!(
        holdings::suggested_name("Alphabet Inc.", "GOOGL", &existing),
        "Alphabet Inc. (GOOGL)"
    );

    let long = holdings::suggested_name(
        "Defiance Nasdaq 100 LightningSpread Income ETF",
        "QLDY",
        &existing,
    );
    assert!(long.chars().count() <= Security::MAX_NAME);
    assert!(Security::new_in("s-qldy", &long, Currency::USD).is_ok());

    let book = Book {
        securities: existing,
        ..Book::default()
    };
    assert_eq!(
        book.find_by_name("  alphabet inc. ").map(|s| s.id.as_str()),
        Some("s-goog")
    );
    assert!(book.find_by_name("   ").is_none());
}

#[test]
fn only_the_identified_same_day_price_uses_pre_split_units() {
    use navi_finance::{performance, valuation};
    let c = db();
    let sec = Security::new("etf", "ETF").unwrap();
    let first = date(2026, 11, 1);
    let day = date(2026, 11, 2);
    store::add_trade(
        &c,
        Some(&sec),
        &trade("a", Kind::Opening, "1000", "4.125", 0, 1),
        day,
    )
    .unwrap();
    let mark = Quote {
        security: sec.id.clone(),
        day,
        price: 4_380_000,
    };
    for on in [first, day] {
        store::set_quote(
            &c,
            &Quote {
                day: on,
                ..mark.clone()
            },
            day,
        )
        .unwrap();
    }
    let split = Trade {
        cash: None,
        ..trade(
            "b",
            Kind::Shares {
                change: holdings::ShareChange::Split,
                prior_price: Some(mark.price),
            },
            "1000",
            "0",
            0,
            2,
        )
    };
    let saved = store::add_trade(&c, None, &split, day).unwrap();
    let book = store::load(&c).unwrap();
    let position = book.position(&sec, day).unwrap();
    assert_eq!(position.quote.as_ref(), Some(&mark));
    assert_eq!(position.valuation_price(), Some(2_190_000));
    assert_eq!(position.value, Some(438_000));
    assert_eq!(position.unrealized(), Some(25_500));
    assert_eq!(
        performance::calculate(&book, &[], first, day)
            .unwrap()
            .profit_minor,
        "0"
    );
    assert_eq!(
        book.overview_with_rates(&saved.entries, day, &[])
            .unwrap()
            .snapshot
            .net,
        438_000
    );
    let snap = valuation::record_current(&c, day, "2026-11-02T12:00:00Z".parse().unwrap()).unwrap();
    assert_eq!(snap.body.holdings[0].source, "share-adjusted");
    assert_eq!(snap.body.holdings[0].value, 438_000);
    // A corrected post-split mark on the very same date supersedes the basis.
    let corrected = store::set_quote(
        &c,
        &Quote {
            price: 2_200_000,
            ..mark
        },
        day,
    )
    .unwrap();
    let updated = corrected.book.position(&sec, day).unwrap();
    assert_eq!(updated.quote_quantity, None);
    assert_eq!(updated.value, Some(440_000));
    assert_eq!(updated.valuation_price(), Some(2_200_000));
    assert_eq!(valuation::detail(&c, snap.id).unwrap(), snap);
    assert_eq!(corrected.entries, saved.entries);
}

#[test]
fn share_changes_sustain_value_without_a_journal_or_a_fabricated_quote() {
    use navi_finance::{performance, valuation};
    let c = db();
    let sec = Security::new("etf", "基金").unwrap();
    let d = |day| date(2026, 11, day);
    let today = d(9);
    store::add_trade(
        &c,
        Some(&sec),
        &trade("a", Kind::Opening, "10", "8", 0, 1),
        today,
    )
    .unwrap();
    let quote = Quote {
        security: sec.id.clone(),
        day: d(1),
        price: 15 * holdings::SCALE,
    };
    store::set_quote(&c, &quote, today).unwrap();
    let action = |id, kind, units, day| Trade {
        cash: None,
        ..trade(id, kind, units, "0", 0, day)
    };
    let split = action("b", holdings::ShareChange::Split.into(), "10", 2);
    let entries = repository::transactions(&c).unwrap();
    let after = store::add_trade(&c, None, &split, today).unwrap();
    assert_eq!(after.entries, entries);
    let p = after.book.position(&sec, today).unwrap();
    assert_eq!(
        (p.quantity, p.cost, p.average(), p.value),
        (20_000_000, 8000, Some(4_000_000), Some(15000))
    );
    assert_eq!(p.quote.as_ref(), Some(&quote));
    assert_eq!(p.valuation_price(), Some(7_500_000));
    let snap =
        valuation::record_current(&c, d(2), "2026-11-02T09:00:00Z".parse().unwrap()).unwrap();
    assert_eq!(snap.body.holdings[0].source, "share-adjusted");
    assert_eq!(snap.body.holdings[0].value, 15000);
    assert_eq!(snap.body.quotes, std::slice::from_ref(&quote));
    assert_eq!(valuation::detail(&c, snap.id).unwrap(), snap);
    let bonus = action("c", holdings::ShareChange::Bonus.into(), "3", 3);
    store::add_trade(&c, None, &bonus, today).unwrap();
    let reverse = action("d", holdings::ShareChange::Consolidation.into(), "18", 4);
    let adjusted = store::add_trade(&c, None, &reverse, today).unwrap();
    let book = &adjusted.book;
    assert_eq!(adjusted.entries, entries);
    assert_eq!(book.position(&sec, today).unwrap().value, Some(15000));
    assert_eq!(
        book.position(&sec, today).unwrap().average(),
        Some(16_000_000)
    );
    let perf = performance::calculate(book, &[], d(1), d(5)).unwrap();
    assert_eq!(perf.profit_minor, "0");
    for (day, v) in book.valuation_range(&entries, &[], d(1), d(5)) {
        assert_eq!(v.unwrap().snapshot.net, 15000, "{day}");
    }
    assert!(store::remove_trade(&c, "b").is_err());
    assert!(
        store::update_trade(
            &c,
            &action("d", holdings::ShareChange::Consolidation.into(), "23", 4),
            today
        )
        .is_err()
    );
    assert!(store::update_trade(&c, &trade("b", Kind::Buy, "10", "2", 0, 2), today).is_err());
    assert!(
        store::add_trade(
            &c,
            None,
            &Trade {
                cash: Some(cash()),
                ..action("e", holdings::ShareChange::Bonus.into(), "1", 6)
            },
            today
        )
        .is_err()
    );
    let newest = Quote {
        security: sec.id.clone(),
        day: d(4),
        price: 32_000_000,
    };
    let next = store::set_quote(&c, &newest, today).unwrap();
    let p = next.book.position(&sec, today).unwrap();
    assert_eq!(
        (p.quote.as_ref(), p.quote_quantity, p.value),
        (Some(&newest), None, Some(16000))
    );
    assert_eq!(
        performance::calculate(&next.book, &[], d(1), d(5))
            .unwrap()
            .profit_minor,
        "1000"
    );
    store::remove_trade(&c, "d").unwrap();
    store::restore_trade(&c, &reverse, today).unwrap();
    let sold =
        store::add_trade(&c, None, &trade("f", Kind::Sell, "2", "32", 10, 5), today).unwrap();
    let p = sold.book.position(&sec, today).unwrap();
    assert_eq!((p.cost, p.realized), (4800, 3190));
    store::validate(&c).unwrap();
}
