//! Portfolio ownership through the real UI, exact cash coupling and recovery.
mod common;
use common::*;
use navi_finance::{
    account::Account,
    holdings::{self, store},
    journal, repository,
};
use nsh_core::geometry::{Points, Size};
use nsh_testing::DialogAnswer;

fn add_holding(app: &mut Headless, name: &str, qty: &str, cost: &str) -> Result<(), String> {
    app.press("label:Assets")?;
    app.press("label:Manage")?;
    app.press("Add holding")?;
    app.press("Enter manually")?;
    app.type_text("label:Name or code", name)?;
    app.type_text("label:Quantity", qty)?;
    app.type_text("label:Cost per unit", cost)?;
    app.press("Save holding")?;
    app.wait_for("Record trade")?;
    Ok(())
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
    app.press("label:Assets")?;
    let holding = "label:/^Ultra QQQ, USD 75[.]98, Tencent price/";
    app.wait_for(holding)?;
    assert!(!app.shows("text:/Tencent price/"));

    app.press(holding)?;
    app.wait_for("text:/Tencent price · 2026-11-18 05:00/")?;
    assert!(!app.shows("text:/Earlier quote/"));

    // Beijing is still on November 18 when the market date advances.
    app.set_system_time(system_time("2026-11-18T05:01:00Z"))?;
    app.fast_forward(Duration::from_secs(30))?;
    app.wait_for("text:/Tencent price .* Earlier quote/")?;
    app.back()?;
    app.wait_for("text:/Tencent price/")?;
    Ok(())
}

#[test]
fn detail_prioritizes_trade_and_keeps_price_and_listing_actions_readable() -> Result<(), String> {
    use nsh_core::{
        ApproxTextEngine, TextEngine,
        platform::{Locale, LocaleSettings},
    };
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Assets")?;
    app.press("Add holding")?;
    app.press("Enter manually")?;
    app.type_text("label:Name or code", "Fund")?;
    app.type_text("label:Quantity", "1000")?;
    app.type_text("label:Cost per unit", "4.125")?;
    app.press("Save holding")?;
    app.wait_for("label:Record trade")?;
    app.wait_for("text:¥4.125")?;
    app.wait_for("text:1000 × ¥4.125")?;
    app.press("label:Update price")?;
    app.type_text("label:Price", "6.25")?;
    app.press("text:Update price")?;
    app.wait_for("Price updated")?;
    assert_eq!(app.screen().count("text:¥6.25")?, 1);
    assert!(!app.shows("id:trend-inspector"));
    assert!(
        !app.shows("id:trend-period-more"),
        "an unlinked single-price holding omits dead chart period controls"
    );
    app.press("Price history")?;
    app.wait_for("text:¥6.25")?;
    app.wait_for("text:/Manual/")?;
    app.press("Daily closes")?;
    app.wait_for("No daily closes yet")?;
    app.press("label:Back")?;
    for tag in ["en", "zh-CN"] {
        let locale = Locale::parse(tag).unwrap();
        app.set_environment("language", |e| {
            e.locale = locale;
            e.locale_settings = LocaleSettings::of(locale);
        })?;
        let labels = if tag == "en" {
            ["Trade", "Link code", "Price history"]
        } else {
            ["记录交易", "关联代码", "价格记录"]
        };
        for width in [360.0, 390.0] {
            app.set_viewport(Size::new(Points(width), Points(640.0)))?;
            for scale in [1.0, 1.8] {
                app.set_environment("font scale", |e| e.font_scale = scale)?;
                let nodes = app.screen().layout_nodes();
                let mut buttons = Vec::new();
                for label in labels {
                    let node = nodes
                        .iter()
                        .find(|n| n.text.as_ref().is_some_and(|t| t.text.text == label))
                        .unwrap_or_else(|| panic!("missing {label} at {tag}/{width}/{scale}"));
                    let button = nodes.iter().find(|n| n.id == node.parent).unwrap();
                    assert!(button.bounds.size.height.0 >= 48.0);
                    assert!(button.bounds.origin.x.0 >= 19.5);
                    assert!(button.bounds.origin.x.0 + button.bounds.size.width.0 <= width - 19.5);
                    let content = node.text.as_ref().unwrap();
                    let mut written = (*content.text).clone();
                    written.max_lines = 0;
                    let measured = ApproxTextEngine.measure(
                        &ApproxTextEngine.prepare(&written),
                        Some(content.content.size.width),
                    );
                    assert!(
                        measured.height.0 <= content.content.size.height.0 + 0.5,
                        "{label} fits at {width}/{scale}"
                    );
                    buttons.push(button.bounds);
                }
                let [trade, link, history] = buttons.as_slice() else {
                    unreachable!()
                };
                assert!(trade.origin.y.0 + trade.size.height.0 < 180.0);
                assert!(trade.origin.y.0 + trade.size.height.0 <= link.origin.y.0);
                assert!(link.origin.y.0 + link.size.height.0 <= history.origin.y.0);
                assert!(
                    !app.shows("id:trend-inspector"),
                    "one quote has no price trend"
                );
                let gain = nodes
                    .iter()
                    .find(|n| {
                        n.text
                            .as_ref()
                            .is_some_and(|t| t.text.text == "+¥2,125.00 · +51.5%")
                    })
                    .expect("position result");
                assert!(
                    gain.bounds.origin.y.0 < link.origin.y.0,
                    "position result precedes price controls"
                );
            }
        }
    }
    Ok(())
}

fn check_large_cash_preview(app: &mut Headless, account_label: &str) -> Result<(), String> {
    use nsh_core::{ApproxTextEngine, TextEngine};
    app.set_viewport(Size::new(Points(320.0), Points(640.0)))?;
    app.set_environment("large trade text", |e| e.font_scale = 1.3)?;
    app.clear("label:Price per unit")?;
    app.type_text("label:Price per unit", "1234567890")?;
    let amount = "−¥1,851,851,835.00";
    app.wait_for(&format!("text:{amount}"))?;
    let nodes = app.screen().layout_nodes();
    let mut previous_bottom = 0.0;
    for label in [account_label, amount] {
        let node = nodes
            .iter()
            .find(|n| n.text.as_ref().is_some_and(|v| v.text.text == label))
            .unwrap();
        let frame = node.bounds;
        assert!(
            frame.origin.x.0 >= 19.5 && frame.origin.x.0 + frame.size.width.0 <= 300.5,
            "{frame:?}"
        );
        assert!(previous_bottom <= frame.origin.y.0 + 0.5);
        previous_bottom = frame.origin.y.0 + frame.size.height.0;
        let content = node.text.as_ref().unwrap();
        let mut written = (*content.text).clone();
        written.max_lines = 0;
        let measured = ApproxTextEngine.measure(
            &ApproxTextEngine.prepare(&written),
            Some(content.content.size.width),
        );
        assert!(
            measured.height.0 <= content.content.size.height.0 + 0.5,
            "{label} clipped"
        );
    }
    app.clear("label:Price per unit")?;
    app.type_text("label:Price per unit", "4.13")?;
    app.set_environment("default trade text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    Ok(())
}

#[test]
fn trade_cash_preview_matches_each_saved_posting_including_fees() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let settlement = "Brokerage settlement account 1234";
    for (name, purpose) in [
        (settlement, "Brokerage cash"),
        ("Bank", "Bank account"),
        ("Wallet", "Digital wallet"),
    ] {
        app.press("label:Assets")?;
        if name != settlement {
            app.press("label:Manage")?;
        }
        app.press("text:Add account")?;
        app.type_text("label:Account name", name)?;
        app.press("label:Account type, Bank account")?;
        app.press(&format!("text:{purpose}"))?;
        app.press("Create account")?;
        app.wait_for("Account added")?;
        app.wait_for_gone("task-sheet", GONE)?;
    }
    add_holding(&mut app, "Fund", "10", "4")?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let account = Account::parse(&format!("资产:{settlement}")).unwrap();
    let balance =
        || journal::balance_on(&repository::transactions(&db).unwrap(), &account, today().0);
    for (side, expected, minor) in [
        ("Buy", "−¥6.23", -623),
        ("Sell", "+¥6.17", 617),
        ("Dividend", "+¥2.21", 221),
    ] {
        let before = balance();
        app.press("Record trade")?;
        app.press(side)?;
        if side == "Buy" {
            let nodes = app.screen().layout_nodes();
            let account = nodes
                .iter()
                .find(|n| {
                    n.text
                        .as_ref()
                        .is_some_and(|t| t.text.text == "Settlement account")
                })
                .unwrap()
                .bounds;
            let actions = nodes
                .iter()
                .find(|n| n.test_id.as_deref() == Some("task-actions"))
                .unwrap()
                .bounds;
            assert!(
                account.origin.y.0 + account.size.height.0 <= actions.origin.y.0,
                "quantity, price and account should fit before the keyboard opens"
            );
        }
        if side == "Dividend" {
            app.wait_for("text:Cash in")?;
            app.type_text("label:Dividend amount", "2.33")?;
            app.wait_for("text:+¥2.33")?;
        } else {
            app.wait_for(if side == "Buy" {
                "text:Cash out"
            } else {
                "text:Cash in"
            })?;
            app.type_text("label:Quantity", "1.5")?;
            app.type_text("label:Price per unit", "4.13")?;
            app.wait_for(if side == "Buy" {
                "text:−¥6.20"
            } else {
                "text:+¥6.20"
            })?;
        }
        app.wait_for("text:Choose a settlement account")?;
        let direction = if side == "Buy" { "Cash out" } else { "Cash in" };
        if side == "Buy" {
            app.press("label:Settlement account")?;
            assert!(!app.shows("label:Wallet, Digital wallet · CNY"));
            let nodes = app.screen().layout_nodes();
            let row_y = |name: &str| {
                nodes
                    .iter()
                    .find(|n| n.text.as_ref().is_some_and(|v| v.text.text == name))
                    .unwrap()
                    .bounds
                    .origin
                    .y
                    .0
            };
            assert!(
                row_y(settlement) < row_y("Bank"),
                "brokerage cash should precede bank settlement"
            );
            app.press("label:Bank, Bank account · CNY")?;
            app.wait_for("Bank · Cash out")?;
        }
        app.press("label:Settlement account")?;
        app.press(&format!("text:{settlement}"))?;
        let account_label = format!("{settlement} · {direction}");
        app.wait_for(&account_label)?;
        if side == "Buy" {
            check_large_cash_preview(&mut app, &account_label)?;
        }
        app.press("Date and fee")?;
        if side == "Dividend" {
            app.type_text("label:Fee (optional)", "2.33")?;
            app.wait_for("The dividend must exceed the fee.")?;
            assert!(!app.shows("text:+¥2.33"));
            app.clear("label:Fee (optional)")?;
        }
        let fee = if side == "Dividend" { "0.12" } else { "0.03" };
        app.type_text("label:Fee (optional)", fee)?;
        app.wait_for(&format!("text:{expected}"))?;
        app.wait_for(&format!("Includes fee of ¥{fee}"))?;
        app.set_environment("fee keyboard", |e| e.keyboard_height = Points(280.0))?;
        let nodes = app.screen().layout_nodes();
        let actions = nodes
            .iter()
            .find(|n| n.test_id.as_deref() == Some("task-actions"))
            .unwrap()
            .bounds;
        let amount = nodes
            .iter()
            .find(|n| n.text.as_ref().is_some_and(|t| t.text.text == expected))
            .unwrap()
            .bounds;
        assert!(amount.origin.y.0 >= actions.origin.y.0);
        assert!(
            amount.origin.y.0 + amount.size.height.0 <= actions.origin.y.0 + actions.size.height.0
        );
        assert!(actions.origin.y.0 + actions.size.height.0 <= 360.5);
        app.set_environment("keyboard dismissed", |e| e.keyboard_height = Points(0.0))?;
        assert_eq!(balance(), before);
        app.press("Save trade")?;
        app.wait_for("Trade saved")?;
        assert_eq!(balance() - before, minor);
    }
    Ok(())
}
#[test]
fn opening_price_partial_sale_and_cash_survive_restart_without_double_counting()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Assets")?;
    app.press("text:Add account")?;
    app.type_text("label:Account name", "Broker cash")?;
    app.press("Create account")?;
    app.wait_for("Account added")?;
    add_holding(&mut app, "Index ETF", "100", "4")?;
    app.press("label:Update price")?;
    app.type_text("label:Price", "5")?;
    app.press("text:Update price")?;
    app.wait_for("Price updated")?;
    app.wait_for("label:¥500.00")?;
    app.press("Record trade")?;
    app.press("Sell")?;
    app.type_text("label:Quantity", "40")?;
    app.type_text("label:Price per unit", "5")?;
    app.press("Save trade")?;
    app.wait_for("Trade saved")?;
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let book = store::load(&c).unwrap();
    let s = &book.securities[0];
    let position = book.position(s, today().0).unwrap();
    assert_eq!(
        (position.quantity, position.cost, position.realized),
        (60_000_000, 24000, 4000)
    );
    let entries = repository::transactions(&c).unwrap();
    assert_eq!(
        journal::balance_on(
            &entries,
            &Account::parse("资产:Broker cash").unwrap(),
            today().0
        ),
        20000
    );
    assert_eq!(book.overview(&entries, today().0).unwrap().net, 50000);
    assert!(journal::spending(&entries, today().0, today().0).is_empty());
    app.press("label:Back")?;
    app.wait_for("label:¥500.00")?;
    assert!(
        !app.shows("text:/^持仓·/"),
        "internal cost accounts never become cash accounts"
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press("label:Assets")?;
    app.wait_for("label:¥500.00")?;
    app.press("label:/^Index ETF, ¥300.00, Manual ·/")?;
    app.wait_for("label:¥300.00")?;
    app.press("label:/^Sell, 40 /")?;
    app.on_dialog(|_| DialogAnswer::Press("Delete trade".into()));
    app.press("Delete trade")?;
    app.wait_for("Trade deleted")?;
    let book = store::load(&c).unwrap();
    assert_eq!(
        book.position(&book.securities[0], today().0)
            .unwrap()
            .quantity,
        100_000_000
    );
    assert_eq!(
        journal::balance_on(
            &repository::transactions(&c).unwrap(),
            &Account::parse("资产:Broker cash").unwrap(),
            today().0
        ),
        0
    );
    // Closing removes the holding from the overview, but keeps its history
    // reachable. Buying again returns it to the overview automatically.
    app.press("Record trade")?;
    app.press("Sell")?;
    app.type_text("label:Quantity", "100")?;
    app.type_text("label:Price per unit", "5")?;
    app.press("Save trade")?;
    app.wait_for("Trade saved")?;
    app.press("label:Back")?;
    app.wait_for("label:Manage")?;
    assert!(!app.shows("text:Index ETF"));
    app.wait_for("Book balances")?;
    app.press("label:Manage")?;
    app.wait_for("task-sheet >> text:1")?;
    app.press("text:Closed holdings")?;
    app.press("label:/^Index ETF, .*Position closed$/")?;
    app.press("Record trade")?;
    app.type_text("label:Quantity", "10")?;
    app.type_text("label:Price per unit", "4")?;
    app.press("Save trade")?;
    app.wait_for("Trade saved")?;
    app.press("label:Back")?;
    app.wait_for("No closed holdings")?;
    app.press("label:Back")?;
    app.wait_for("task-sheet >> Add holding")?;
    assert!(!app.shows("text:Closed holdings"));
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:/^Index ETF, ¥50.00/")?;
    app.press("label:Conversation")?;
    app.wait_for("label:Message")?;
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
    app.press("label:Assets")?;
    app.press("label:Manage")?;
    app.wait_for("task-sheet >> text:2")?;
    app.set_viewport(Size::new(Points(320.0), Points(690.0)))?;
    app.set_environment("larger menu labels", |e| e.font_scale = 1.8)?;
    let menu = app.screen().layout_nodes();
    let mut first_x = None;
    for title in [
        "Add account",
        "Add holding",
        "Prices & rates",
        "Closed holdings",
    ] {
        let bounds = menu
            .iter()
            .find(|node| node.text.as_ref().is_some_and(|t| t.text.text == title))
            .expect("management row title")
            .bounds;
        let aligned_x = *first_x.get_or_insert(bounds.origin.x.0);
        assert!((aligned_x - bounds.origin.x.0).abs() < 0.5, "{title}");
        assert!(bounds.origin.x.0 + bounds.size.width.0 <= 320.0, "{title}");
    }
    app.set_environment("default text size", |e| e.font_scale = 1.0)?;
    app.press("text:Closed holdings")?;
    app.wait_for("label:/^Zeta, .*Position closed$/")?;
    assert!(!app.shows("text:¥0.00"));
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
    app.press("label:Back")?;
    app.wait_for("task-sheet >> text:2")?;
    app.press("task-sheet >> Add holding")?;
    app.type_text("label:Code, name or pinyin", "saved")?;
    assert!(!app.shows("text:/No matching listings|Catalog unavailable|Loading listings/"));
    app.press("text:Saved fund")?;
    app.wait_for("Record trade")?;
    app.press("Record trade")?;
    app.type_text("label:Quantity", "3")?;
    app.type_text("label:Cost per unit", "2")?;
    app.press("Save trade")?;
    app.wait_for("Trade saved")?;
    let book = store::load(&db).unwrap();
    assert_eq!(book.securities.len(), 3);
    let fund = book
        .securities
        .iter()
        .find(|s| s.name == "Saved fund")
        .unwrap();
    assert_eq!(book.position(fund, day.0).unwrap().quantity, 3_000_000);
    Ok(())
}

#[test]
fn failed_new_position_keeps_input_and_overselling_never_changes_the_ledger() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Assets")?;
    app.press("Add holding")?;
    app.press("Enter manually")?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.type_text("label:Name or code", "Fund")?;
    app.type_text("label:Quantity", "10.5")?;
    app.type_text("label:Cost per unit", "1.2345")?;
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    c.execute_batch("CREATE TRIGGER fail_trade BEFORE INSERT ON finance_trades BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press("Save holding")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    assert!(store::load(&c).unwrap().securities.is_empty());
    assert!(repository::transactions(&c).unwrap().is_empty());
    c.execute_batch("DROP TRIGGER fail_trade").unwrap();
    app.press("Save holding")?;
    app.wait_for("Record trade")?;
    let before = repository::transactions(&c).unwrap();
    app.press("Record trade")?;
    app.press("Sell")?;
    app.type_text("label:Quantity", "11")?;
    app.type_text("label:Price per unit", "2")?;
    app.press("Save trade")?;
    app.wait_for("This would sell more than was held. Correct later trades first.")?;
    assert_eq!(repository::transactions(&c).unwrap(), before);
    assert_eq!(
        holdings::format_units(
            store::load(&c)
                .unwrap()
                .position(&store::load(&c).unwrap().securities[0], today().0)
                .unwrap()
                .quantity
        ),
        "10.5"
    );
    Ok(())
}

#[test]
fn manual_hkd_holding_keeps_currency_when_recording_later_trades() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Assets")?;
    app.press("Add holding")?;
    app.press("Enter manually")?;
    app.press("text:HKD")?;
    app.type_text("label:Name or code", "Hong Kong fund")?;
    app.type_text("label:Quantity", "10")?;
    app.type_text("label:Cost per unit", "12")?;
    app.press("Save holding")?;
    app.wait_for("Record trade")?;
    app.wait_for("text:HKD 120.00")?;
    app.press("Record trade")?;
    app.wait_for("Hong Kong fund · HKD")?;
    app.type_text("label:Quantity", "1")?;
    app.type_text("label:Price per unit", "13")?;
    app.press("task-sheet >> text:Dividend")?;
    assert_eq!(app.screen().input_text("label:Dividend amount")?, Some(""));
    app.type_text("label:Dividend amount", "2.17")?;
    app.wait_for("text:+HKD 2.17")?;
    app.press("task-sheet >> text:Buy")?;
    assert_eq!(app.screen().input_text("label:Price per unit")?, Some("13"));
    assert_eq!(app.screen().input_text("label:Quantity")?, Some("1"));
    app.wait_for("text:−HKD 13.00")?;
    app.press("Date and fee")?;
    app.type_text("label:Fee (optional)", "0.10")?;
    app.press("Save trade")?;
    app.wait_for("New HKD settlement account")?;
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let updates = || store::load(&c).unwrap().trades.len();
    assert_eq!(updates(), 1);
    app.type_text("label:Account name", "Broker")?;
    app.press("task-sheet >> text:Back")?;
    app.wait_for("task-sheet >> Save trade")?;
    assert_eq!(
        app.screen().input_text("label:Fee (optional)")?,
        Some("0.10")
    );
    app.wait_for("text:−HKD 13.10")?;
    app.press("label:Settlement account")?;
    assert_eq!(
        app.screen().input_text("label:Account name")?,
        Some("Broker")
    );
    app.press("Create account")?;
    app.wait_for("Broker · Cash out")?;
    let account = Account::parse("资产/HKD:Broker").unwrap();
    assert!(repository::accounts(&c).unwrap().contains(&account));
    assert_eq!(
        repository::account_purposes(&c).unwrap().get(&account),
        Some(&navi_finance::account::AccountPurpose::Brokerage)
    );
    assert_eq!(updates(), 1);
    app.press("label:Settlement account")?;
    app.press("New HKD settlement account")?;
    app.type_text("label:Account name", "Broker")?;
    app.press("Create account")?;
    app.wait_for("An account with this name already exists.")?;
    app.press("task-sheet >> text:Back")?;
    app.press("text:Broker")?;
    app.press("task-sheet >> text:Dividend")?;
    assert_eq!(
        app.screen().input_text("label:Dividend amount")?,
        Some("2.17")
    );
    app.press("task-sheet >> text:Buy")?;
    app.press("Save trade")?;
    app.wait_for("Trade saved")?;
    let book = store::load(&c).unwrap();
    assert_eq!(book.trades.len(), 2);
    assert_eq!(book.trades.last().unwrap().cash.as_ref(), Some(&account));
    assert_eq!(
        journal::balance_on(&repository::transactions(&c).unwrap(), &account, today().0),
        -1310
    );
    app.press("Record trade")?;
    app.wait_for("text:Broker")?;
    // An amount on the inactive tab still belongs to the unsaved draft.
    app.press("task-sheet >> text:Dividend")?;
    app.type_text("label:Dividend amount", "6.50")?;
    app.press("task-sheet >> text:Buy")?;
    app.on_dialog(|_| DialogAnswer::Press("Keep editing".into()));
    app.press("task-sheet >> text:Cancel")?;
    app.wait_for("Save trade")?;
    app.press("task-sheet >> text:Dividend")?;
    assert_eq!(
        app.screen().input_text("label:Dividend amount")?,
        Some("6.50")
    );
    Ok(())
}

#[test]
fn security_search_back_preserves_values_query_and_one_fixed_task_viewport() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_catalog(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Assets")?;
    app.press("Add holding")?;
    app.press("Enter manually")?;
    app.type_text("label:Quantity", "2")?;
    app.type_text("label:Cost per unit", "100")?;
    let sheet = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("task-sheet"))
        .unwrap()
        .id;
    app.press("label:Search securities")?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("search with IME", |e| {
        e.font_scale = 1.3;
        e.keyboard_height = Points(280.0);
    })?;
    app.type_text("security-search", "aapl")?;
    app.wait_for("label:/^Apple Inc., United States · AAPL/")?;
    assert_eq!(app.screen().count("task-sheet")?, 1);
    let search = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("security-search"))
        .unwrap();
    let search_frame = search.bounds;
    for id in ["task-header", "task-actions"] {
        let node = app
            .screen()
            .layout_nodes()
            .into_iter()
            .find(|n| n.test_id.as_deref() == Some(id))
            .unwrap();
        assert!(node.bounds.origin.y.0 >= 0.0);
        assert!(
            node.bounds.origin.y.0 + node.bounds.size.height.0 <= 360.5,
            "{id} stays above the IME: {:?}",
            node.bounds
        );
    }
    app.clear("security-search")?;
    app.wait_for_gone("label:/^Apple Inc., United States · AAPL/", GONE)?;
    app.type_text("security-search", "600000")?;
    app.wait_for("label:/^浦发银行, Mainland China · 600000/")?;
    let after = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("security-search"))
        .unwrap();
    assert_eq!(
        (after.id, after.bounds),
        (search.id, search_frame),
        "search field stays fixed while only results change"
    );
    app.back()?;
    app.wait_for("Save holding")?;
    assert_eq!(app.screen().input_text("label:Quantity")?, Some("2"));
    assert_eq!(app.screen().input_text("label:Cost per unit")?, Some("100"));
    app.press("label:Search securities")?;
    assert_eq!(app.screen().input_text("security-search")?, Some("600000"));
    app.clear("security-search")?;
    app.type_text("security-search", "aapl")?;
    app.wait_for("label:/^Apple Inc., United States · AAPL/")?;
    app.press("label:/^Apple Inc., United States · AAPL/")?;
    app.set_environment("IME dismissed", |e| {
        e.keyboard_height = Points(0.0);
        e.font_scale = 1.0;
    })?;
    app.wait_for("United States · AAPL · USD")?;
    assert_eq!(
        app.screen()
            .layout_nodes()
            .into_iter()
            .find(|n| n.test_id.as_deref() == Some("task-sheet"))
            .unwrap()
            .id,
        sheet
    );
    assert_eq!(app.screen().input_text("label:Quantity")?, Some("2"));
    app.press("Save holding")?;
    app.wait_for("Record trade")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let book = store::load(&db).unwrap();
    assert_eq!(
        book.securities[0].currency(),
        navi_finance::currency::Currency::USD
    );
    assert_eq!(
        book.position(&book.securities[0], today().0).unwrap().cost,
        20000
    );
    assert_eq!(
        navi_finance::catalog::bindings(&db).unwrap()[0].symbol,
        "AAPL"
    );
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
    app.press("label:Assets")?;
    app.press("label:/^Index 300, ¥300.00/")?;
    app.wait_for("label:¥300.00")?;

    // 1. Linked holding allows manual price override and withdrawing back to provider close.
    app.press("label:Update price")?;
    app.type_text("label:Price", "6")?;
    app.press("text:Update price")?;
    app.wait_for("Price updated")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:¥360.00")?;
    app.press("label:Update price")?;
    app.press("label:Withdraw manual price")?;
    app.wait_for("Manual price withdrawn")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:¥300.00")?;
    assert!(store::load(&db).unwrap().quotes.is_empty());

    // 2. Edit an existing trade atomically (and reject an edit that causes oversell).
    app.press("label:/^Buy, 100 /")?;
    app.press("Edit trade")?;
    app.clear("label:Quantity")?;
    app.type_text("label:Quantity", "20")?;
    app.press("Save changes")?;
    app.wait_for("This would sell more than was held. Correct later trades first.")?;
    app.clear("label:Quantity")?;
    app.type_text("label:Quantity", "80")?;
    app.press("Save changes")?;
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

    // 3. Delete a trade and restore it via guarded Undo.
    app.press("label:/^Sell, 40 /")?;
    app.on_dialog(|_| DialogAnswer::Press("Delete trade".into()));
    app.press("Delete trade")?;
    app.wait_for("Trade deleted")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&sec, today().0)
            .unwrap()
            .quantity,
        80 * holdings::SCALE
    );
    app.press("Undo")?;
    app.wait_for("label:/^Sell, 40 /")?;
    assert_eq!(
        store::load(&db)
            .unwrap()
            .position(&sec, today().0)
            .unwrap()
            .quantity,
        40 * holdings::SCALE
    );

    // 4. Rename holding and unlink catalog code from Edit holding sheet.
    app.press("label:Edit holding")?;
    app.clear("label:Name or code")?;
    app.type_text("label:Name or code", "CSI 300 ETF")?;
    app.press("Save changes")?;
    app.wait_for("Holding updated")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:CSI 300 ETF")?;
    assert_eq!(store::load(&db).unwrap().securities[0].name, "CSI 300 ETF");
    store::validate(&db).unwrap();

    app.press("label:Edit holding")?;
    app.on_dialog(|_| DialogAnswer::Press("Unlink code".into()));
    app.press("Unlink code")?;
    app.wait_for("Code unlinked")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("Link code")?;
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
fn closed_holding_reopen_shared_catalog_names_and_conflict_recovery_work_cleanly()
-> Result<(), String> {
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

    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press("label:Assets")?;
    app.press("label:Manage")?;
    app.press("Add holding")?;

    // 1. Searching QLD surfaces the closed holding and selecting QLD from the
    //    catalog seamlessly records a new Buy on that existing security.
    app.type_text("security-search", "qld")?;
    app.wait_for("text:Your holdings")?;
    app.wait_for("text:Securities catalog")?;
    app.wait_for("label:/^ProShares Ultra QQQ, United States · QLD · USD/")?;
    app.press("label:/^ProShares Ultra QQQ, United States · QLD · USD/")?;
    app.wait_for("text:Recording into this existing holding")?;
    app.type_text("label:Quantity", "5")?;
    app.type_text("label:Price per unit", "90")?;
    app.press("Save trade")?;
    app.wait_for("Trade saved")?;
    let book = store::load(&db).unwrap();
    assert_eq!(book.securities.len(), 4);
    let qld = book.securities.iter().find(|s| s.id == "s-qld").unwrap();
    assert_eq!(
        book.position(qld, day.0).unwrap().quantity,
        5 * holdings::SCALE
    );

    // 2. Adding GOOGL when GOOG already uses "Alphabet Inc." disambiguates automatically.
    app.press("label:Back")?;
    app.press("label:Manage")?;
    app.press("Add holding")?;
    app.type_text("security-search", "googl")?;
    app.wait_for("label:/^Alphabet Inc., United States · GOOGL · USD/")?;
    app.press("label:/^Alphabet Inc., United States · GOOGL · USD/")?;
    assert_eq!(
        app.screen().input_text("label:Name or code")?,
        Some("Alphabet Inc. (GOOGL)")
    );
    app.type_text("label:Quantity", "2")?;
    app.type_text("label:Cost per unit", "180")?;
    app.press("Save holding")?;
    app.wait_for("Trade saved")?;
    let book = store::load(&db).unwrap();
    assert!(book.find_by_name("Alphabet Inc. (GOOGL)").is_some());
    assert!(
        catalog::bindings(&db)
            .unwrap()
            .iter()
            .any(|b| b.symbol == "GOOGL")
    );

    // 3. Long catalog name (>40 chars) trims safely and can be customized inline while keeping link.
    app.press("label:Back")?;
    app.press("label:Manage")?;
    app.press("Add holding")?;
    app.type_text("security-search", "qldy")?;
    app.wait_for("label:/^Defiance Nasdaq 100 LightningSpread Income ETF, United States · QLDY/")?;
    app.press("label:/^Defiance Nasdaq 100 LightningSpread Income ETF, United States · QLDY/")?;
    app.press("label:Customize holding name")?;
    app.clear("label:Name or code")?;
    app.type_text("label:Name or code", "QLDY")?;
    app.type_text("label:Quantity", "3")?;
    app.type_text("label:Cost per unit", "50")?;
    app.press("Save holding")?;
    app.wait_for("Trade saved")?;
    let book = store::load(&db).unwrap();
    let qldy = book.find_by_name("QLDY").expect("custom named QLDY");
    assert!(
        catalog::bindings(&db)
            .unwrap()
            .iter()
            .any(|b| b.security == qldy.id && b.symbol == "QLDY")
    );

    // 4. Manual entry colliding with an existing holding offers inline recovery preserving input.
    app.press("label:Back")?;
    app.press("label:Manage")?;
    app.press("Add holding")?;
    app.press("Enter manually")?;
    app.type_text("label:Name or code", "ProShares Ultra QQQ")?;
    app.type_text("label:Quantity", "1")?;
    app.type_text("label:Cost per unit", "95")?;
    app.wait_for("text:/already exists/")?;
    app.press("Record into it")?;
    app.wait_for("text:Recording into this existing holding")?;
    assert_eq!(app.screen().input_text("label:Quantity")?, Some("1"));
    assert_eq!(app.screen().input_text("label:Price per unit")?, Some("95"));
    app.press("Save trade")?;
    app.wait_for("Trade saved")?;
    let book = store::load(&db).unwrap();
    let qld = book.securities.iter().find(|s| s.id == "s-qld").unwrap();
    assert_eq!(
        book.position(qld, day.0).unwrap().quantity,
        6 * holdings::SCALE
    );

    // 5. Rename sheet catches duplicate names live before Save.
    app.press("label:Edit holding")?;
    app.clear("label:Name or code")?;
    app.type_text("label:Name or code", "Invesco QQQ Trust, Series 1")?;
    app.wait_for("text:/Conflicts with/")?;
    Ok(())
}
