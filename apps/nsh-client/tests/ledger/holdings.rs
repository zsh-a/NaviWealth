//! Portfolio ownership through the real UI, exact cash coupling and recovery.
use crate::common;
use common::*;
use navi_finance::{
    account::Account,
    holdings::{self, store},
    journal, repository,
};
use nsh_core::geometry::{Points, Size};
use nsh_testing::DialogAnswer;

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    tab::press(app, "pane-assets", &selector)
}
fn holding(app: &mut Headless, name: &str) -> Result<(), String> {
    app.wait_until(name, GONE, |screen| screen.enabled(name).unwrap_or(false))?;
    tab::press(app, "pane-assets", name)?;
    app.wait_for("id:native-assets-holding")
}

#[test]
fn us_quote_status_advances_at_new_york_midnight() -> Result<(), String> {
    use jiff::{Timestamp, civil::date};
    use navi_finance::{
        catalog::SecurityBinding,
        currency::Currency,
        holdings::{Kind, Security, Trade},
        market::{self, MarketQuote},
    };
    use nsh_core::{
        platform::{Locale, TimeZone},
        time::Clock,
    };
    use std::time::SystemTime;

    let instant = |s: &str| s.parse::<Timestamp>().unwrap();
    let system_time =
        |s| SystemTime::UNIX_EPOCH + Duration::from_secs(instant(s).as_second() as u64);
    let start = system_time("2026-11-18T02:00:00Z");
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in_with_clock(Some(dir.path()), Vec::new(), None, Clock::manual(start));
    drop(app);

    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let security = Security::new_in("qld", "Ultra QQQ", Currency::USD).unwrap();
    let day = date(2026, 11, 17);
    let trade = Trade {
        id: "opening".into(),
        security: security.id.clone(),
        at: day.at(12, 0, 0, 0),
        kind: Kind::Opening,
        quantity: 1_000_000,
        price: 70_000_000,
        amount: 0,
        fee: 0,
        cash: None,
    };
    let binding = SecurityBinding {
        security: security.id.clone(),
        market: "us_stock".into(),
        symbol: "QLD".into(),
        currency: "USD".into(),
    };
    store::add_trade_bound(&db, Some(&security), &trade, day, Some(&binding)).unwrap();
    let quote = MarketQuote {
        security: security.id,
        symbol: "QLD.US".into(),
        currency: "USD".into(),
        provider: "tencent".into(),
        price: 75_980_000,
        observed_at: instant("2026-11-17T21:00:01Z"),
        fetched_at: instant("2026-11-18T01:00:00Z"),
        previous_close_only: false,
    };
    assert!(market::save(&db, &quote, instant("2026-11-18T02:00:00Z")).unwrap());
    drop(db);

    let (mut app, _) =
        start_in_with_clock(Some(dir.path()), Vec::new(), None, Clock::manual(start));
    app.set_environment("Shanghai time, English labels", |e| {
        e.locale = Locale::parse("en").unwrap();
        e.locale_settings.time_zone = TimeZone::parse("Asia/Shanghai").unwrap();
    })?;
    app.fast_forward(Duration::from_secs(30))?;
    app.press_ready("label:Assets")?;
    app.wait_for("id:extension-action-holding-0 >> text:US$75.98")?;
    holding(&mut app, "QLD")?;
    app.wait_for("id:native-assets-holding")?;
    assert!(!app.shows("text:Ultra QQQ"));
    action(&mut app, "holding-more")?;
    app.press_ready("id:extension-action-price-sources")?;
    app.wait_for("id:price-sources >> text:Ultra QQQ")?;
    app.wait_for("text:Tencent quote · Nov 17")?;
    assert!(!app.shows("text:/earlier quote/"));

    // Beijing is still on November 18 when the New York market date advances.
    // Advance elapsed time across midnight, rather than changing only the wall
    // clock: the foreground date scheduler waits on monotonic deadlines.
    app.fast_forward(Duration::from_secs(3 * 3600 + 60))?;
    app.wait_for("text:/Tencent quote .*earlier quote/")?;
    Ok(())
}

#[test]
fn detail_prioritizes_trade_and_keeps_price_and_listing_actions_readable() -> Result<(), String> {
    use nsh_core::platform::{Locale, LocaleSettings};
    let dir = tempfile::tempdir().unwrap();
    // An accepted opening-lot card for an unlinked fund.
    let db = prepared_db(dir.path());
    let fund = holdings::Security::new("fund", "Fund").unwrap();
    store::add_trade(
        &db,
        Some(&fund),
        &holdings::Trade {
            id: "open-fund".into(),
            security: fund.id.clone(),
            at: today().0.at(9, 0, 0, 0),
            kind: holdings::Kind::Opening,
            quantity: 1000 * holdings::SCALE,
            price: 4_125_000,
            amount: 0,
            fee: 0,
            cash: None,
        },
        today().0,
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    app.wait_for("Fund")?;
    action(&mut app, "holding-0")?;
    app.wait_for("text:¥4.125")?;
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-update-price")?;
    app.wait_for("label:Price")?;
    app.type_ready("label:Price", "6.25")?;
    app.press_ready("task-sheet >> text:Update price")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:¥6.25")?;
    app.wait_for("id:price-explorer")?;
    for tag in ["en", "zh-CN"] {
        let locale = Locale::parse(tag).unwrap();
        app.set_environment("language", |e| {
            e.locale = locale;
            e.locale_settings = LocaleSettings::of(locale);
        })?;
        for width in [360.0, 390.0] {
            app.set_viewport(Size::new(Points(width), Points(640.0)))?;
            for scale in [1.0, 1.3, 1.8] {
                app.set_environment("font scale", |e| e.font_scale = scale)?;
                for action in ["holding-record", "holding-more", "holding-bind-listing"] {
                    let selector = format!("id:extension-action-{action}");
                    app.wait_for(&selector)?;
                    let layout = app.screen().layout(&selector)?.unwrap();
                    assert!(
                        // Title-bar buttons are 40 with a hit slop around them.
                        layout.bounds.size.height.0
                            >= if action == "holding-more" { 40.0 } else { 44.0 },
                        "{action} at {scale}: {:?}",
                        layout.bounds
                    );
                    assert!(
                        layout.bounds.origin.x.0 >= 0.0
                            && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= width + 0.5
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn closed_history_orders_sales_and_a_security_without_trades_can_be_reused() -> Result<(), String> {
    use holdings::{Kind, Security, Trade};
    let dir = tempfile::tempdir().unwrap();
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::parse("资产:Broker").unwrap();
    repository::create_account(&db, &cash).unwrap();
    let day = today();
    for (id, name, days_ago) in [
        ("a", "Alpha", 8),
        ("z", "Zeta", 2),
        ("saved", "Saved fund", 0),
    ] {
        let sec = Security::new(id, name).unwrap();
        let opening = Trade {
            id: format!("open-{id}"),
            security: sec.id.clone(),
            at: day.plus_days(-12).0.at(12, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 1_000_000,
            price: 1_000_000,
            amount: 0,
            fee: 0,
            cash: None,
        };
        store::add_trade(&db, Some(&sec), &opening, day.0).unwrap();
        if name == "Saved fund" {
            store::remove_trade(&db, &opening.id).unwrap();
        } else {
            store::add_trade(
                &db,
                None,
                &Trade {
                    id: format!("close-{id}"),
                    at: day.plus_days(-days_ago).0.at(12, 0, 0, 0),
                    kind: Kind::Sell,
                    cash: Some(cash.clone()),
                    ..opening
                },
                day.0,
            )
            .unwrap();
        }
    }
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    app.press_ready("id:extension-control-asset-section-holdings")?;
    // Closed positions wait behind one row with their count; at a large text size on a
    // narrow screen the row stays within the width.
    app.wait_for("id:extension-action-asset-tools")?;
    app.set_viewport(Size::new(Points(320.0), Points(690.0)))?;
    app.set_environment("larger labels", |e| e.font_scale = 1.8)?;
    let closed = "id:extension-action-closed-holdings";
    app.wait_for(&format!("{closed} >> text:2"))?;
    let bounds = app.screen().layout(closed)?.unwrap().bounds;
    assert!(
        bounds.origin.x.0 + bounds.size.width.0 <= 320.0,
        "{bounds:?}"
    );
    app.set_environment("default text size", |e| e.font_scale = 1.0)?;
    action(&mut app, "closed-holdings")?;

    app.wait_for("Zeta")?;
    assert!(!app.shows("id:closed-holdings >> text:¥0.00"));
    assert!(!app.shows("text:Saved fund"));
    let nodes = app.screen().layout_nodes();
    let top = |name| {
        nodes
            .iter()
            .find(|node| node.text.as_ref().is_some_and(|t| t.text.text == name))
            .unwrap()
            .bounds
            .origin
            .y
            .0
    };
    assert!(top("Zeta") < top("Alpha"));
    Ok(())
}

#[test]
fn holding_rename_unbind_manual_price_override_and_trade_edit_undo_stay_atomic()
-> Result<(), String> {
    use navi_finance::{
        catalog::{self, SecurityBinding},
        history::{self, DailyBar},
        holdings::{Kind, Security, Trade},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::parse("资产:Broker cash").unwrap();
    repository::create_account(&db, &cash).unwrap();
    let sec = Security::new("etf-300", "Index 300").unwrap();
    let buy = Trade {
        id: "buy-1".into(),
        security: sec.id.clone(),
        at: today().plus_days(-4).0.at(10, 0, 0, 0),
        kind: Kind::Buy,
        quantity: 100 * holdings::SCALE,
        price: 4 * holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: Some(cash.clone()),
    };
    let sell = Trade {
        id: "sell-1".into(),
        security: sec.id.clone(),
        at: today().plus_days(-1).0.at(11, 0, 0, 0),
        kind: Kind::Sell,
        quantity: 40 * holdings::SCALE,
        price: 5 * holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: Some(cash.clone()),
    };
    store::add_trade(&db, Some(&sec), &buy, today().0).unwrap();
    store::add_trade(&db, None, &sell, today().0).unwrap();
    let binding = SecurityBinding {
        security: sec.id.clone(),
        market: "cn_a".into(),
        symbol: "510300".into(),
        currency: "CNY".into(),
    };
    catalog::bind(&db, &binding).unwrap();
    let now = jiff::Timestamp::now();
    history::save_bars(
        &db,
        &binding,
        &[DailyBar {
            market: "cn_a".into(),
            symbol: "510300.SH".into(),
            currency: "CNY".into(),
            provider: "tencent:raw".into(),
            day: today().plus_days(-1).0,
            open: 5 * holdings::SCALE,
            high: 5 * holdings::SCALE,
            low: 5 * holdings::SCALE,
            close: 5 * holdings::SCALE,
            volume: Some(100),
            fetched_at: now,
        }],
        now,
    )
    .unwrap();

    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    holding(&mut app, "Index 300")?;
    app.wait_for("label:CNY 300.00")?;

    // 1. Linked holding allows manual price override and withdrawing back to provider close.
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-update-price")?;
    app.wait_for("label:Price")?;
    app.clear_ready("label:Price")?;
    app.type_ready("label:Price", "6")?;
    app.press_ready("task-sheet >> text:Update price")?;
    app.wait_for("Price updated")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:CNY 360.00")?;
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-update-price")?;
    app.wait_for("label:Withdraw manual price")?;
    app.press_ready("label:Withdraw manual price")?;
    app.wait_for("Manual price withdrawn")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:CNY 300.00")?;
    assert!(store::load(&db).unwrap().quotes.is_empty());

    // 2. Edit an existing trade atomically (and reject an edit that causes oversell).
    action(&mut app, "holding-trade-1")?;
    app.wait_for("Edit trade")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Quantity")?;
    app.clear_ready("label:Quantity")?;
    app.type_ready("label:Quantity", "20")?;
    app.press_ready("Save changes")?;
    app.wait_for("This would sell more than was held. Correct later trades first.")?;
    app.clear_ready("label:Quantity")?;
    app.type_ready("label:Quantity", "80")?;
    app.press_ready("Save changes")?;
    app.wait_for("Trade updated")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&sec, today().0)
            .unwrap()
            .quantity,
        40 * holdings::SCALE
    );
    assert_eq!(
        journal::balance_on(&repository::transactions(&db).unwrap(), &cash, today().0),
        -12000
    );

    // 3. Undo restores both the journal entry and its ordered attachments.
    db.execute_batch("
        INSERT INTO attachments(storage_key,media_type) VALUES('trade-a.jpg','image'),('trade-b.jpg','image');
        INSERT INTO record_attachments SELECT 'transaction','trade:sell-1',
            CASE storage_key WHEN 'trade-b.jpg' THEN 0 ELSE 1 END,id FROM attachments
            WHERE storage_key IN ('trade-a.jpg','trade-b.jpg');
    ").unwrap();
    let images = || {
        db.prepare("SELECT storage_key FROM record_attachments r JOIN attachments a ON a.id=r.attachment_id
            WHERE kind='transaction' AND record_id='trade:sell-1' ORDER BY position")
            .unwrap().query_map([], |row| row.get::<_,String>(0)).unwrap()
            .collect::<rusqlite::Result<Vec<_>>>().unwrap()
    };
    action(&mut app, "holding-trade-0")?;
    app.wait_for("task-sheet >> label:Photo 2/2")?;
    app.press_ready("id:record-more")?;
    app.wait_for("Delete trade")?;
    app.on_dialog(|_| DialogAnswer::Press("Delete trade".into()));
    app.press_sheet_action("text:Delete trade")?;
    app.wait_for("Trade deleted")?;
    assert!(images().is_empty());
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&sec, today().0)
            .unwrap()
            .quantity,
        80 * holdings::SCALE
    );
    app.press_ready("Undo")?;
    app.wait_for("id:extension-action-holding-trade-0 >> text:Sell")?;
    assert_eq!(images(), ["trade-b.jpg", "trade-a.jpg"]);
    app.wait_for("id:extension-action-holding-trade-0 >> text:+¥200.00")?;
    app.wait_for("id:extension-action-holding-trade-1 >> text:−¥320.00")?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&sec, today().0)
            .unwrap()
            .quantity,
        40 * holdings::SCALE
    );

    // 4. Rename holding and unlink catalog code from Edit holding sheet.
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-edit")?;
    app.wait_for("label:Name or code")?;
    app.clear_ready("label:Name or code")?;
    app.type_ready("label:Name or code", "CSI 300 ETF")?;
    app.press_ready("Save changes")?;
    app.wait_for("Security updated")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:CSI 300 ETF")?;
    assert_eq!(store::load(&db).unwrap().securities[0].name, "CSI 300 ETF");
    store::validate(&db).unwrap();

    action(&mut app, "holding-more")?;
    action(&mut app, "holding-edit")?;
    app.wait_for("Unlink code")?;
    app.on_dialog(|_| DialogAnswer::Press("Unlink code".into()));
    app.press_ready("Unlink code")?;
    app.wait_for("Code unlinked")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("Linked security")?;
    assert!(catalog::bindings(&db).unwrap().is_empty());
    Ok(())
}

fn write_custom_catalog(dir: &std::path::Path, entries: &[(&str, &str, &str, &str, &str)]) {
    let mut rows: Vec<serde_json::Value> = entries
        .iter()
        .map(|(symbol, market, kind, currency, english)| {
            serde_json::json!({
                "c": currency,
                "m": market,
                "ne": english,
                "s": symbol,
                "t": kind,
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        (a["m"].as_str().unwrap_or(""), a["s"].as_str().unwrap_or(""))
            .cmp(&(b["m"].as_str().unwrap_or(""), b["s"].as_str().unwrap_or("")))
    });
    let mut hash = 0xcbf29ce484222325u64;
    let mut lines = Vec::with_capacity(rows.len() + 1);
    for (i, row) in rows.iter().enumerate() {
        let map = row.as_object().unwrap();
        let mut fields: Vec<_> = map.iter().collect();
        fields.sort_by_key(|(k, _)| *k);
        let canonical = format!(
            "{{{}}}",
            fields
                .into_iter()
                .map(|(k, v)| format!(
                    "{}: {}",
                    serde_json::to_string(k).unwrap(),
                    serde_json::to_string(v).unwrap()
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        if i > 0 {
            hash = (hash ^ 10).wrapping_mul(0x100000001b3);
        }
        for b in canonical.bytes() {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
        lines.push(serde_json::to_string(row).unwrap());
    }
    let header = serde_json::json!({
        "version": "v1.20261201",
        "checksum": format!("{hash:016x}"),
        "count": rows.len(),
    });
    let mut body = format!("{}\n", serde_json::to_string(&header).unwrap());
    for line in lines {
        body.push_str(&line);
        body.push('\n');
    }
    std::fs::write(dir.join("catalog-seed.ndjson"), body).unwrap();
}

#[test]
fn renaming_a_holding_catches_a_shared_name_before_save() -> Result<(), String> {
    use navi_finance::{
        catalog::{self, SecurityBinding},
        currency::Currency,
        holdings::{Kind, Security, Trade},
    };
    let dir = tempfile::tempdir().unwrap();
    write_custom_catalog(
        dir.path(),
        &[
            ("GOOG", "us_stock", "stock", "USD", "Alphabet Inc."),
            ("GOOGL", "us_stock", "stock", "USD", "Alphabet Inc."),
            ("QLD", "us_stock", "etf", "USD", "ProShares Ultra QQQ"),
            (
                "QLDY",
                "us_stock",
                "etf",
                "USD",
                "Defiance Nasdaq 100 LightningSpread Income ETF",
            ),
            (
                "QQQ",
                "us_stock",
                "etf",
                "USD",
                "Invesco QQQ Trust, Series 1",
            ),
            ("TQQQ", "us_stock", "etf", "USD", "ProShares UltraPro QQQ"),
        ],
    );
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let broker = Account::parse("资产/USD:IBKR").unwrap();
    repository::create_account(&db, &broker).unwrap();
    let day = today();

    // Seed open QQQ, open TQQQ, open GOOG, and a previously closed QLD.
    for (id, name, symbol, closed) in [
        ("s-qqq", "Invesco QQQ Trust, Series 1", "QQQ", false),
        ("s-tqqq", "ProShares UltraPro QQQ", "TQQQ", false),
        ("s-goog", "Alphabet Inc.", "GOOG", false),
        ("s-qld", "ProShares Ultra QQQ", "QLD", true),
    ] {
        let sec = Security::new_in(id, name, Currency::USD).unwrap();
        let opening = Trade {
            id: format!("open-{id}"),
            security: sec.id.clone(),
            at: day.plus_days(-10).0.at(10, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 10 * holdings::SCALE,
            price: 100 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        };
        store::add_trade(&db, Some(&sec), &opening, day.0).unwrap();
        catalog::bind(
            &db,
            &SecurityBinding {
                security: sec.id.clone(),
                market: "us_stock".into(),
                symbol: symbol.into(),
                currency: "USD".into(),
            },
        )
        .unwrap();
        if closed {
            store::add_trade(
                &db,
                None,
                &Trade {
                    id: format!("close-{id}"),
                    at: day.plus_days(-3).0.at(15, 0, 0, 0),
                    kind: Kind::Sell,
                    cash: Some(broker.clone()),
                    ..opening
                },
                day.0,
            )
            .unwrap();
        }
    }

    navi_finance::research::watch(&db, "s-qld").unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    // Compact list labels must not replace the saved name used for edits.
    app.press_ready("label:Assets")?;
    app.wait_for("text:QQQ")?;
    app.wait_for("text:TQQQ")?;
    assert!(!app.shows("id:watched-securities"));
    app.press_ready("id:extension-control-asset-section-watch")?;
    app.wait_for("id:watched-securities >> text:QLD")?;
    app.press_ready("id:extension-control-asset-section-holdings")?;
    app.wait_for("text:TQQQ")?;
    assert!(!app.shows("text:Invesco QQQ Trust, Series 1"));
    app.scroll("id:pane-assets", Points(260.0))?;
    holding(&mut app, "TQQQ")?;
    app.wait_for("id:native-assets-holding")?;
    app.wait_for("text:TQQQ")?;
    assert!(!app.shows("text:ProShares UltraPro QQQ"));
    // 5. Rename sheet catches duplicate names live before Save.
    action(&mut app, "holding-more")?;
    action(&mut app, "holding-edit")?;
    app.wait_for("label:Name or code")?;
    app.clear_ready("label:Name or code")?;
    app.type_ready("label:Name or code", "Invesco QQQ Trust, Series 1")?;
    app.wait_for("text:/Conflicts with/")?;
    Ok(())
}
