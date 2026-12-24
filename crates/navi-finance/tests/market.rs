use jiff::{Timestamp, civil::date};
use navi_finance::{
    catalog::{self, SecurityBinding},
    history_provider,
    holdings::{self, Kind, Quote, Security, Trade, store},
    market::{self, MarketQuote},
    repository,
};
fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}
fn fixture() -> (navi_storage::sqlite::Connection, Security) {
    let c = navi_storage::memory(&[navi_finance::SCHEMA]).unwrap();
    repository::ensure_defaults(&c).unwrap();
    let s = Security::new("etf", "Index").unwrap();
    let t = Trade {
        id: "open".into(),
        security: s.id.clone(),
        at: date(2026, 11, 1).at(12, 0, 0, 0),
        kind: Kind::Opening,
        quantity: 100_000_000,
        price: 4_000_000,
        amount: 0,
        fee: 0,
        cash: None,
    };
    store::add_trade(&c, Some(&s), &t, date(2026, 11, 15)).unwrap();
    catalog::bind(
        &c,
        &SecurityBinding {
            security: s.id.clone(),
            market: "cn_a".into(),
            symbol: "510300".into(),
            currency: "CNY".into(),
        },
    )
    .unwrap();
    (c, s)
}
fn quote(day: i8, price: i64) -> MarketQuote {
    MarketQuote {
        security: "etf".into(),
        symbol: "510300.SH".into(),
        currency: "CNY".into(),
        provider: "tencent".into(),
        price,
        observed_at: ts(&format!("2026-11-{day:02}T07:00:00Z")),
        fetched_at: ts(&format!("2026-11-{day:02}T07:01:00Z")),
        previous_close_only: false,
    }
}
#[test]
fn quote_identity_and_async_freshness_are_enforced_without_ledger_changes() {
    let (c, _) = fixture();
    let before = repository::transactions(&c).unwrap();
    let now = ts("2026-11-15T10:00:00Z");
    assert!(market::save(&c, &quote(12, 5_000_000), now).unwrap());
    assert!(!market::save(&c, &quote(11, 8_000_000), now).unwrap());
    for bad in [
        MarketQuote {
            symbol: "510300.SZ".into(),
            ..quote(13, 5_000_000)
        },
        MarketQuote {
            currency: "USD".into(),
            ..quote(13, 5_000_000)
        },
        quote(13, 0),
        MarketQuote {
            security: "missing".into(),
            ..quote(13, 5_000_000)
        },
    ] {
        assert!(market::save(&c, &bad, now).is_err());
    }
    assert_eq!(repository::transactions(&c).unwrap(), before);
    assert_eq!(market::load(&c).unwrap().len(), 1);
}
#[test]
fn dated_network_marks_and_manual_ties_preserve_historical_values() {
    let (c, s) = fixture();
    let now = ts("2026-11-15T10:00:00Z");
    market::save(&c, &quote(10, 5_000_000), now).unwrap();
    store::set_quote(
        &c,
        &Quote {
            security: s.id.clone(),
            day: date(2026, 11, 10),
            price: 6_000_000,
        },
        date(2026, 11, 15),
    )
    .unwrap();
    let book = market::valued_book(&c, store::load(&c).unwrap()).unwrap();
    let journal = repository::transactions(&c).unwrap();
    assert_eq!(
        book.overview_with_rates(&journal, date(2026, 11, 9), &[])
            .unwrap()
            .snapshot
            .net,
        40000
    );
    assert_eq!(
        book.position(&s, date(2026, 11, 10)).unwrap().value,
        Some(60000)
    );
    market::save(&c, &quote(12, 7_000_000), now).unwrap();
    let book = market::valued_book(&c, store::load(&c).unwrap()).unwrap();
    assert_eq!(
        book.position(&s, date(2026, 11, 11)).unwrap().value,
        Some(60000)
    );
    assert_eq!(
        book.position(&s, date(2026, 11, 12)).unwrap().value,
        Some(70000)
    );
    assert_eq!(holdings::store::load(&c).unwrap().quotes.len(), 1);
}

#[test]
fn one_refresh_keeps_good_quotes_when_another_is_stale_mismatched_or_overflowing() {
    let (c, _) = fixture();
    let other = Security::new("other", "Other").unwrap();
    let tx = c.unchecked_transaction().unwrap();
    store::insert_security(&tx, &other).unwrap();
    catalog::bind(
        &tx,
        &SecurityBinding {
            security: other.id.clone(),
            market: "cn_a".into(),
            symbol: "600519".into(),
            currency: "CNY".into(),
        },
    )
    .unwrap();
    tx.commit().unwrap();
    let now = ts("2026-11-15T10:00:00Z");
    let watched = |day, price| MarketQuote {
        security: other.id.clone(),
        symbol: "600519.SH".into(),
        ..quote(day, price)
    };
    let outcome = |quotes: &[MarketQuote]| {
        market::save_all(&c, quotes, now)
            .into_iter()
            .map(Result::ok)
            .collect::<Vec<_>>()
    };
    // Later rows see what the same refresh already saved.
    assert_eq!(
        outcome(&[
            quote(12, 5_000_000),
            quote(11, 4_000_000),
            quote(13, 0),
            watched(12, 9_000_000),
        ]),
        [Some(true), Some(false), None, Some(true)]
    );
    let cash = navi_finance::account::Account::parse("资产:Cash").unwrap();
    repository::create_account(&c, &cash).unwrap();
    let buy = Trade {
        id: "more".into(),
        security: "etf".into(),
        at: date(2026, 11, 12).at(12, 0, 0, 0),
        kind: Kind::Buy,
        quantity: 20_000_000_000,
        price: 4_000_000,
        amount: 0,
        fee: 0,
        cash: Some(cash),
    };
    store::add_trade(&c, None, &buy, date(2026, 11, 15)).unwrap();
    // The held price overflows its position; the watched one still commits.
    assert_eq!(
        outcome(&[quote(13, i64::MAX), watched(13, 9_100_000)]),
        [None, Some(true)]
    );
    let saved: Vec<_> = market::load(&c)
        .unwrap()
        .into_iter()
        .map(|q| (q.security, q.price))
        .collect();
    assert_eq!(
        saved,
        [
            ("etf", 5_000_000),
            ("other", 9_000_000),
            ("other", 9_100_000)
        ]
        .map(|(id, price)| (id.to_owned(), price))
    );
    assert_eq!(market::save_all(&c, &[], now).len(), 0);
    market::validate(&c).unwrap();
}

#[test]
fn increasing_quantity_cannot_commit_an_overflowing_network_valuation() {
    let (c, _) = fixture();
    let now = ts("2026-11-15T10:00:00Z");
    market::save(&c, &quote(12, 9_000_000_000_000_000), now).unwrap();
    let cash = navi_finance::account::Account::parse("资产:Cash").unwrap();
    repository::create_account(&c, &cash).unwrap();
    let before_journal = repository::transactions(&c).unwrap();
    let before_book = store::load(&c).unwrap();
    let buy = Trade {
        id: "huge-quantity".into(),
        security: "etf".into(),
        at: date(2026, 11, 13).at(12, 0, 0, 0),
        kind: Kind::Buy,
        quantity: 1_000_000_000_000_000_000,
        price: 1,
        amount: 0,
        fee: 0,
        cash: Some(cash),
    };
    assert!(matches!(
        store::add_trade(&c, None, &buy, date(2026, 11, 15)),
        Err(holdings::Error::Overflow)
    ));
    assert_eq!(store::load(&c).unwrap(), before_book);
    assert_eq!(repository::transactions(&c).unwrap(), before_journal);
    market::validate(&c).unwrap();
}

fn foreign_binding(hk: bool) -> SecurityBinding {
    SecurityBinding {
        security: "foreign".into(),
        market: if hk { "hk_stock" } else { "us_stock" }.into(),
        symbol: if hk { "00700" } else { "AAPL" }.into(),
        currency: if hk { "HKD" } else { "USD" }.into(),
    }
}
fn tencent_fields(hk: bool, id: &str) -> Vec<&str> {
    let mut fields = vec![""; 77];
    fields[0] = if hk { "100" } else { "200" };
    fields[2] = id;
    fields[3] = "386.600";
    fields[30] = if hk {
        "2026/11/13 16:08:22"
    } else {
        "2026-11-13 16:00:01"
    };
    fields[if hk { 75 } else { 35 }] = if hk { "HKD" } else { "USD" };
    fields
}
#[test]
fn foreign_provider_checks_identity_currency_time_and_exchange_day() {
    let fetched = ts("2026-11-14T02:00:00Z");
    for hk in [true, false] {
        let b = foreign_binding(hk);
        let request = if hk { "hk00700" } else { "usAAPL" };
        let fields = tencent_fields(hk, if hk { "00700" } else { "AAPL.OQ" });
        let raw = format!("v_{request}=\"{}\";", fields.join("~"));
        let q = market::parse_tencent(&b, &raw, fetched).unwrap();
        assert_eq!(q.price, 386600000);
        assert_eq!(q.day(), date(2026, 11, 13));
        assert_eq!(
            q.observed_at,
            ts(if hk {
                "2026-11-13T08:08:22Z"
            } else {
                "2026-11-13T21:00:01Z"
            })
        );
        for bad in [
            raw.replace(if hk { "hk00700" } else { "usAAPL" }, "usMSFT"),
            raw.replace(if hk { "HKD" } else { "USD" }, "CNY"),
            raw.replace("2026", "2027"),
            raw.replace("386.600", "NaN"),
        ] {
            assert!(market::parse_tencent(&b, &bad, fetched).is_err());
        }
    }
}

#[test]
fn tencent_us_quotes_and_daily_bars_validate_the_same_security_codes() {
    let now = ts("2026-11-14T02:00:00Z");
    let day = date(2026, 11, 12);
    for (symbol, id, accepted) in [
        ("QLD", "QLD.AM", true),
        ("DRAM", "DRAM.AM", true),
        ("AAPL", "AAPL.OQ", true),
        ("AAPL", "AAPL.A", true),
        ("AAPL", "AAPL.P", true),
        ("BRK.B", "BRK.B.N", true),
        ("DRAM", "DRAM", true),
        ("DRAM", "DRAM.AM.EXTRA", false),
        ("DRAM", "QLD.AM", false),
    ] {
        let binding = SecurityBinding {
            symbol: symbol.into(),
            ..foreign_binding(false)
        };
        let fields = tencent_fields(false, id);
        let quote = format!("v_us{symbol}=\"{}\";", fields.join("~"));
        let request = format!("us{id}");
        let history = serde_json::json!({
            "code": 0,
            "data": {
                (&request): {
                    "qt": { (&request): fields },
                    "day": [[day.to_string(), "72.40", "72.55", "73", "72", "100"]]
                }
            }
        });
        let quote_result = market::parse_tencent(&binding, &quote, now);
        let derived_request = history_provider::us_request_symbol(&binding, &quote);
        let bars =
            history_provider::tencent(&binding, &request, &history.to_string(), day, day, now);
        if accepted {
            let canonical = format!("{symbol}.US");
            assert_eq!(quote_result.unwrap().symbol, canonical);
            assert_eq!(derived_request.unwrap(), request);
            let bars = bars.unwrap();
            assert_eq!(bars.len(), 1);
            assert_eq!(bars[0].symbol, canonical);
            assert_eq!(bars[0].close, 72_550_000);
        } else {
            assert!(quote_result.is_err() && derived_request.is_err() && bars.is_err());
        }
    }
}

#[test]
fn fx_reference_rate_is_exact_dated_and_never_assumes_parity() {
    use navi_finance::currency::Currency;
    let today = date(2026, 11, 15);
    let raw = r#"[{"date":"2026-11-13","base":"HKD","quote":"CNY","rate":0.8503605}]"#;
    let r = market::parse_fx(raw, Currency::HKD, today).unwrap();
    assert_eq!(r.rate, 850361);
    assert_eq!(r.day, date(2026, 11, 13));
    assert_eq!(r.source, "frankfurter:ecb");
    for bad in [
        raw.replace("HKD", "USD"),
        raw.replace("CNY", "HKD"),
        raw.replace("2026-11-13", "2027-01-01"),
        raw.replace("0.8503605", "null"),
        raw.replace("0.8503605", "0"),
        "[]".into(),
    ] {
        assert!(market::parse_fx(&bad, Currency::HKD, today).is_err());
    }
}

#[test]
fn a_skipped_weekday_is_a_missing_session() {
    // 2026-11-13 is a Friday.
    let friday = date(2026, 11, 13);
    for (previous, next, adjacent) in [
        (friday, friday, true),
        (friday, date(2026, 11, 14), true),
        (friday, date(2026, 11, 16), true),
        (friday, date(2026, 11, 17), false),
        (date(2026, 11, 11), friday, false),
        (friday, date(2026, 11, 12), false),
    ] {
        assert_eq!(
            market::adjacent_sessions(previous, next),
            adjacent,
            "{previous} {next}"
        );
    }
}

#[test]
fn same_snapshot_drives_every_interval_until_the_published_close_arrives() {
    use navi_finance::history::{
        CloseGroup,
        chart::{Interval, candles, timeline},
    };
    let b = foreign_binding(false);
    let mut fields = tencent_fields(false, "AAPL.OQ");
    fields[5] = "385";
    fields[6] = "900.000";
    fields[33] = "390";
    fields[34] = "382";
    let snapshot = |f: &[&str]| {
        market::observation(
            &b,
            &format!("v_usAAPL=\"{}\";", f.join("~")),
            ts("2026-11-13T21:01:00Z"),
        )
        .unwrap()
    };
    let observation = snapshot(&fields);
    let day = date(2026, 11, 13);
    let marks = [observation.quote];
    let (line, bars) = timeline(&b, day, vec![], &marks, observation.live.clone());
    assert_eq!(line[&day], 386_600_000);
    for interval in [Interval::Day, Interval::Week, Interval::Month] {
        let candle = candles(&bars, interval).next().unwrap();
        assert_eq!(
            (
                candle.open,
                candle.high,
                candle.low,
                candle.close,
                candle.volume
            ),
            (385_000_000, 390_000_000, 382_000_000, line[&day], Some(900))
        );
        assert!(candle.partial);
    }
    let mut final_bar = observation.live.clone().unwrap();
    let published = ts("2026-11-13T21:05:00Z");
    assert!(final_bar.validate(&b, published).is_err());
    final_bar.provider = "tencent:raw".into();
    assert!(final_bar.validate(&b, published).is_err());
    final_bar.fetched_at = published;
    final_bar.close = 387_000_000;
    final_bar.validate(&b, published).unwrap();
    let (line, bars) = timeline(
        &b,
        day,
        vec![CloseGroup {
            latest: final_bar,
            version_count: 1,
        }],
        &marks,
        observation.live,
    );
    assert_eq!(bars.len(), 1);
    assert_eq!(line[&day], 387_000_000);
    assert_eq!(bars[0].version_count, 1);
    fields[33] = "381";
    assert!(snapshot(&fields).live.is_none());
}

#[test]
fn mainland_snapshot_and_previous_close_do_not_invent_opening_prices() {
    let binding = SecurityBinding {
        security: "fund".into(),
        market: "cn_a".into(),
        symbol: "510300".into(),
        currency: "CNY".into(),
    };
    let mut fields = vec![""; 35];
    fields[2] = "510300";
    fields[3] = "4.11";
    fields[4] = "4";
    fields[5] = "4.05";
    fields[30] = "20261113101010";
    fields[33] = "4.12";
    fields[34] = "4.01";
    let parse = |fields: &[&str]| {
        market::observation(
            &binding,
            &format!("v_sh510300=\"{}\";", fields.join("~")),
            ts("2026-11-13T02:11:00Z"),
        )
        .unwrap()
    };
    let o = parse(&fields);
    assert_eq!(o.quote.observed_at, ts("2026-11-13T02:10:10Z"));
    assert_eq!(o.live.unwrap().close, 4_110_000);
    fields[3] = "0";
    let o = parse(&fields);
    assert!(o.quote.previous_close_only && o.live.is_none());
    assert_eq!(o.quote.price, 4_000_000);
}

#[test]
fn publication_cutoff_tracks_exchange_dates_and_dst() {
    for (market, before, close) in [
        ("us_stock", "2026-03-06T21:04:59Z", "2026-03-06T21:05:00Z"),
        ("us_stock", "2026-03-09T20:04:59Z", "2026-03-09T20:05:00Z"),
        ("cn_a", "2026-03-09T07:04:59Z", "2026-03-09T07:05:00Z"),
        ("hk_stock", "2026-03-09T08:14:59Z", "2026-03-09T08:15:00Z"),
    ] {
        let session = market::Session::for_market(market).unwrap();
        assert_eq!(
            session.through(ts(before)).tomorrow().unwrap(),
            session.through(ts(close))
        );
    }
    let ny = market::Session::for_market("us_stock").unwrap();
    assert_eq!(ny.through(ts("2026-12-24T00:00:00Z")), date(2026, 12, 23));
}
