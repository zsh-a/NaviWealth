use jiff::{Timestamp, civil::date};
use navi_finance::{
    catalog::{self, SecurityBinding},
    holdings::{Kind, Quote, Security, Trade, store},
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

use navi_finance::history::{self, DailyBar};
fn bar(day: i8, close: i64) -> DailyBar {
    DailyBar {
        market: "cn_a".into(),
        symbol: "510300.SH".into(),
        currency: "CNY".into(),
        provider: "eastmoney".into(),
        day: date(2026, 11, day),
        open: 4_000_000,
        high: close.max(4_000_000),
        low: close.min(4_000_000),
        close,
        volume: Some(12_000),
        fetched_at: ts("2026-11-15T01:00:00Z"),
    }
}
#[test]
fn backfill_revision_retries_stale_results_and_binding_archive() {
    let (c, s) = fixture();
    let b = catalog::bindings(&c).unwrap().remove(0);
    let now = ts("2026-11-15T04:00:00Z");
    assert_eq!(
        history::save_bars(&c, &b, &[bar(12, 5_000_000), bar(2, 4_100_000)], now).unwrap(),
        2
    );
    assert_eq!(
        history::save_bars(&c, &b, &[bar(12, 5_000_000)], now).unwrap(),
        0
    );
    let mut revised = bar(12, 6_000_000);
    // Fractional precision must sort by the instant, not RFC3339 text.
    revised.fetched_at = ts("2026-11-15T01:00:00.001Z");
    assert_eq!(history::save_bars(&c, &b, &[revised], now).unwrap(), 1);
    assert_eq!(
        history::save_bars(&c, &b, &[bar(12, 5_000_000)], now).unwrap(),
        0
    );
    assert_eq!(
        history::revisions(&c, &b, date(2026, 11, 1), date(2026, 11, 14))
            .unwrap()
            .len(),
        3
    );
    let book = market::valued_book(&c, store::load(&c).unwrap()).unwrap();
    assert_eq!(
        book.position(&s, date(2026, 11, 12)).unwrap().value,
        Some(60000)
    );
    let day = date(2026, 11, 12);
    let closes = history::chart_closes(&c, &b, day, day).unwrap();
    assert_eq!(closes.len(), 1);
    assert_eq!(closes[0].latest.close, 6_000_000);
    let key = closes[0].latest.key();
    let versions = history::close_versions_page(&c, &s.id, &key, 0, 2).unwrap();
    assert_eq!(
        versions.items.iter().map(|r| r.close).collect::<Vec<_>>(),
        [6_000_000, 5_000_000]
    );
    catalog::bind(
        &c,
        &SecurityBinding {
            symbol: "510500".into(),
            ..b.clone()
        },
    )
    .unwrap();
    assert!(history::close_versions_page(&c, &s.id, &key, 0, 2).is_err());
    assert_eq!(history::revisions(&c, &b, day, day).unwrap().len(), 2);
    assert!(history::save_bars(&c, &b, &[bar(3, 4_100_000)], now).is_err());
    assert_eq!(
        history::bars(&c, &b, date(2026, 11, 1), date(2026, 11, 14))
            .unwrap()
            .len(),
        2
    );
    assert!(
        market::valued_book(&c, store::load(&c).unwrap())
            .unwrap()
            .quotes
            .is_empty()
    );
}
#[test]
fn bounded_archive_pages_select_actual_timestamp_and_revision_order() {
    let (c, security) = fixture();
    let binding = catalog::bindings(&c).unwrap().remove(0);
    let now = ts("2026-11-15T04:00:00Z");
    let earlier = bar(12, 5_000_000);
    let mut later = bar(12, 6_000_000);
    later.fetched_at = ts("2026-11-15T01:00:00.000000001Z");
    let tied = DailyBar {
        provider: "tencent".into(),
        close: 7_000_000,
        high: 7_000_000,
        ..later.clone()
    };
    for row in [bar(2, 4_100_000), earlier, later, tied] {
        assert_eq!(history::save_bars(&c, &binding, &[row], now).unwrap(), 1);
    }
    // Valid restored timestamps need not have the writer's canonical UTC
    // spelling. Actual instants and the revision key still decide ties.
    c.execute(
        "UPDATE finance_daily_bars SET fetched_at=?1 WHERE provider='tencent'",
        ["2026-11-15T09:00:00.000000001+08:00"],
    )
    .unwrap();
    let days = history::chart_closes(&c, &binding, jiff::civil::Date::MIN, jiff::civil::Date::MAX)
        .unwrap();
    assert_eq!(days.len(), 2);
    assert_eq!(days[0].latest.day, date(2026, 11, 2));
    let group = &days[1];
    assert_eq!(group.version_count, 3);
    assert_eq!(group.latest.close, 7_000_000);
    assert_eq!(
        group.latest.fetched_at,
        ts("2026-11-15T01:00:00.000000001Z")
    );
    let key = group.latest.key();
    let versions = history::close_versions_page(&c, &security.id, &key, 1, 2).unwrap();
    assert_eq!(versions.total, 3);
    assert_eq!(
        versions
            .items
            .iter()
            .map(|row| row.close)
            .collect::<Vec<_>>(),
        [6_000_000, 5_000_000]
    );
    assert!(history::close_versions_page(&c, &security.id, &key, 0, 0).is_err());
    catalog::bind(
        &c,
        &SecurityBinding {
            symbol: "510500".into(),
            ..binding
        },
    )
    .unwrap();
    assert!(history::close_versions_page(&c, &security.id, &key, 0, 2).is_err());
}

#[test]
fn invalid_batch_is_atomic_and_weekend_is_not_a_live_session() {
    let (c, _) = fixture();
    let b = catalog::bindings(&c).unwrap().remove(0);
    let now = ts("2026-11-15T04:00:00Z");
    assert!(history::save_bars(&c, &b, &[bar(2, 4_000_000), bar(15, 4_000_000)], now).is_err());
    assert!(
        history::revisions(&c, &b, date(2026, 11, 1), date(2026, 11, 15))
            .unwrap()
            .is_empty()
    );
}
#[test]
fn market_chart_requires_current_listing_and_manual_price_only_overrides_valuation() {
    let (c, s) = fixture();
    let b = catalog::bindings(&c).unwrap().remove(0);
    let day = date(2026, 11, 12);
    let quote = MarketQuote {
        security: s.id.clone(),
        symbol: "510300.SH".into(),
        currency: "CNY".into(),
        provider: "tencent".into(),
        price: 4_000_000,
        observed_at: ts("2026-11-12T07:00:00Z"),
        fetched_at: ts("2026-11-12T07:01:00Z"),
        previous_close_only: false,
    };
    market::save(&c, &quote, ts("2026-11-15T04:00:00Z")).unwrap();
    let other = SecurityBinding {
        symbol: "510500".into(),
        ..b.clone()
    };
    let marks = market::load(&c).unwrap();
    let prices =
        |binding: &SecurityBinding| history::chart::timeline(binding, day, vec![], &marks, None).0;
    assert!(prices(&other).is_empty());
    assert_eq!(prices(&b).len(), 1);
    let sampled = Quote {
        security: s.id.clone(),
        day,
        price: quote.price,
    };
    assert!(
        market::price_source(&c, &sampled, &[other], &marks)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        market::price_source(&c, &sampled, std::slice::from_ref(&b), &marks).unwrap(),
        Some(market::PriceSource::Sampled {
            previous_close: false,
            ..
        })
    ));
    let now = ts("2026-11-15T04:00:00Z");
    let snapshot_source = || {
        navi_finance::valuation::record_current(&c, date(2026, 11, 15), now)
            .unwrap()
            .body
            .holdings[0]
            .source
            .clone()
    };
    assert_eq!(snapshot_source(), "tencent");
    history::save_bars(&c, &b, &[bar(12, quote.price)], now).unwrap();
    assert_eq!(snapshot_source(), "eastmoney");
    let manual = Quote {
        security: s.id.clone(),
        day,
        price: quote.price + 1,
    };
    store::set_quote(&c, &manual, day).unwrap();
    assert!(history::has_manual_price(&c, &manual).unwrap());
    assert_eq!(snapshot_source(), "manual");
    let book = market::valued_book(&c, store::load(&c).unwrap()).unwrap();
    assert_eq!(book.dated_prices(&s, day)[&day], manual.price);
    assert_eq!(prices(&b)[&day], quote.price);
    c.execute("UPDATE finance_quotes SET day='2026-11-12T00:00:00+00'", [])
        .unwrap();
    assert_eq!(snapshot_source(), "manual");
}

#[test]
fn audit_is_transactional_manual_fx_and_rebinding_preserve_revisions() {
    use navi_finance::currency::{self, Currency, FxRate};
    let (c, _) = fixture();
    let day = date(2026, 11, 12);
    for price in [4_000_000, 5_000_000] {
        store::set_quote(
            &c,
            &Quote {
                security: "etf".into(),
                day,
                price,
            },
            day,
        )
        .unwrap();
    }
    for rate in [7_000_000, 7_100_000] {
        currency::save_rate(
            &c,
            &FxRate {
                currency: Currency::USD,
                day,
                rate,
                source: "manual".into(),
            },
        )
        .unwrap();
    }
    store::set_quote(
        &c,
        &Quote {
            security: "etf".into(),
            day,
            price: 5_000_000,
        },
        day,
    )
    .unwrap();
    currency::save_rate(
        &c,
        &FxRate {
            currency: Currency::USD,
            day,
            rate: 7_100_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    assert_eq!(history::audit(&c).unwrap().len(), 4);
    assert_eq!(history::audit_rows(&c, None, 1).unwrap().len(), 1);
    assert_eq!(history::audit_rows(&c, Some("etf"), 10).unwrap().len(), 2);
    assert!(history::audit_rows(&c, Some("USD"), 10).unwrap().is_empty());
    let rates = history::audit_page(&c, None, 0, 10).unwrap();
    assert_eq!(rates.total, 2);
    assert!(rates.items.iter().all(|row| row.kind == "fx_rate"));
    let scoped = history::audit_page(&c, Some("etf"), 1, 1).unwrap();
    assert_eq!(scoped.total, 2);
    let observed = scoped.items.into_iter().next().unwrap();
    assert_eq!(observed.id, 1);
    let projected = observed
        .price_change(&store::load(&c).unwrap().securities)
        .unwrap();
    assert_eq!(projected.id, 1);
    assert_eq!(projected.security.as_deref(), Some("etf"));
    c.execute_batch("CREATE TRIGGER reject_audit BEFORE INSERT ON finance_price_audit BEGIN SELECT RAISE(ABORT,'audit unavailable'); END;").unwrap();
    assert!(
        store::set_quote(
            &c,
            &Quote {
                security: "etf".into(),
                day,
                price: 6_000_000
            },
            day
        )
        .is_err()
    );
    assert_eq!(store::load(&c).unwrap().quotes[0].price, 5_000_000);
    c.execute_batch("DROP TRIGGER reject_audit").unwrap();
    assert_eq!(history::audit(&c).unwrap().len(), 4);
    let q = MarketQuote {
        security: "etf".into(),
        symbol: "510300.SH".into(),
        currency: "CNY".into(),
        provider: "tencent".into(),
        price: 4_000_000,
        observed_at: ts("2026-11-12T07:00:00Z"),
        fetched_at: ts("2026-11-12T07:01:00Z"),
        previous_close_only: false,
    };
    market::save(&c, &q, ts("2026-11-15T04:00:00Z")).unwrap();
    let b = catalog::bindings(&c).unwrap().remove(0);
    catalog::bind(
        &c,
        &SecurityBinding {
            symbol: "510500".into(),
            ..b
        },
    )
    .unwrap();
    assert!(market::load(&c).unwrap().is_empty());
    let securities = store::load(&c).unwrap().securities;
    let changed = history::audit(&c)
        .unwrap()
        .into_iter()
        .map(|row| row.price_change(&securities).unwrap())
        .collect::<Vec<_>>();
    let unbound = changed.iter().find(|r| r.previous_binding).unwrap();
    assert_eq!(unbound.symbol.as_deref(), Some("510300.SH"));
    assert_eq!(unbound.source.as_deref(), Some("tencent"));
    assert_eq!(unbound.value, q.price);
    assert_eq!(unbound.day, day);
    assert!(changed.iter().any(|r| r.instrument
        == history::Instrument::ExchangeRate(Currency::USD)
        && r.value == 7_100_000
        && r.source.as_deref() == Some("manual")));
}

#[test]
fn audit_projection_keeps_legacy_units_and_only_attributes_confirmed_sources() {
    use navi_finance::currency::Currency;
    let security = Security::new_in("fund", "US fund", Currency::USD).unwrap();
    let make = |kind: &str, key: &str, body: &str| history::AuditRevision {
        id: 1,
        kind: kind.into(),
        item_key: key.into(),
        day: "2026-11-10".into(),
        received_at: "2026-11-15T01:02:03Z".into(),
        body: body.into(),
    };
    let migrated = make(
        "manual_quote",
        "fund",
        r#"{"price":1234567,"baseline":true}"#,
    )
    .price_change(&[security])
    .unwrap();
    assert_eq!(
        migrated.instrument,
        history::Instrument::Security {
            name: "US fund".into(),
            currency: Some(Currency::USD),
        }
    );
    assert!(migrated.baseline);
    assert_eq!(migrated.source.as_deref(), Some("manual"));
    assert_eq!(migrated.day, date(2026, 11, 10));
    assert_eq!(migrated.received_at, ts("2026-11-15T01:02:03Z"));
    for (body, expected) in [
        (
            r#"{"rate":7000100,"source":"custom:reference"}"#,
            Some("custom:reference"),
        ),
        (r#"{"rate":7000100}"#, None),
    ] {
        let change = make("fx_rate", "USD", body).price_change(&[]).unwrap();
        assert_eq!(change.source.as_deref(), expected);
        assert_eq!(change.value, 7_000_100);
    }
    assert!(make("fx_rate", "USD", "invalid").price_change(&[]).is_err());
}

#[test]
fn restored_history_rejects_corrupt_audit_identity_and_received_time() {
    let (c, _) = fixture();
    let b = catalog::bindings(&c).unwrap().remove(0);
    let mut saved_bar = bar(12, 4_000_000);
    saved_bar.fetched_at = ts("2026-11-14T04:00:00Z");
    history::save_bars(&c, &b, &[saved_bar], Timestamp::now()).unwrap();
    store::set_quote(
        &c,
        &Quote {
            security: "etf".into(),
            day: date(2026, 11, 12),
            price: 5_000_000,
        },
        date(2026, 11, 15),
    )
    .unwrap();
    history::validate(&c).unwrap();
    for sql in [
        "UPDATE finance_price_audit SET item_key='other'",
        "UPDATE finance_price_audit SET kind='unknown'",
        "UPDATE finance_daily_bars SET symbol='510300.SZ'",
        "UPDATE finance_daily_bars SET currency='USD'",
        "UPDATE finance_price_audit SET body='{}'",
        "UPDATE finance_price_audit SET received_at='invalid'",
        "UPDATE finance_daily_bars SET received_at='2020-01-01T00:00:00Z'",
        "UPDATE finance_daily_bars SET fetched_at='2026-11-01T00:00:00Z'",
    ] {
        let tx = c.unchecked_transaction().unwrap();
        tx.execute_batch(sql).unwrap();
        assert!(history::validate(&tx).is_err(), "{sql}");
    }
    history::validate(&c).unwrap();
    let q = market::valued_book(&c, store::load(&c).unwrap())
        .unwrap()
        .quotes
        .into_iter()
        .last()
        .unwrap();
    assert!(matches!(
        market::price_source(&c, &q, &[b], &[]).unwrap(),
        Some(market::PriceSource::Manual)
    ));
}
