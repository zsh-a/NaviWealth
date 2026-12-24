//! Acceptance of the bundled Assets semantic pages and their native editors.
use crate::common;
use common::*;
use jiff::{civil::date, tz::TimeZone};
use navi_finance::{
    account::{Account, defaults},
    currency::{self, Currency, FxRate},
    holdings::{self, Kind, Security, Trade, store},
    journal::{self, Entry, Source},
    repository,
};
use nsh_core::platform::{Locale, LocaleSettings};

fn start_fixed(
    dir: &Path,
    entries: Vec<(String, String)>,
) -> (Headless, std::sync::Arc<nsh_testing::MemoryStorage>) {
    let fixed = TimeZone::UTC
        .to_timestamp(date(2026, 12, 5).at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let (mut app, storage) =
        start_in_with_clock(Some(dir), entries, None, nsh_core::time::Clock::manual(now));
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })
    .unwrap();
    (app, storage)
}
fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}
fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    common::tab::press(app, "pane-assets", &format!("id:extension-action-{id}"))
}
fn visible_chart(app: &mut Headless, root_id: &str) -> Result<nsh_testing::LayoutNode, String> {
    let nodes = app.screen().layout_nodes();
    let root = nodes
        .iter()
        .find(|node| !node.hidden && node.test_id.as_deref() == Some(root_id))
        .ok_or_else(|| format!("visible page {root_id} missing"))?;
    nodes
        .iter()
        .find(|node| {
            if node.hidden || node.test_id.as_deref() != Some("trend-inspector") {
                return false;
            }
            let mut parent = node.parent;
            while let Some(ancestor) = nodes.iter().find(|ancestor| ancestor.id == parent) {
                if ancestor.id == root.id {
                    return true;
                }
                parent = ancestor.parent;
            }
            false
        })
        .cloned()
        .ok_or_else(|| format!("visible trend inspector missing in {root_id}"))
}
fn entry(id: &str, day: jiff::civil::Date) -> Entry {
    Entry {
        id: id.into(),
        at: day.at(9, 0, 0, 0),
        payee: id.into(),
        note: String::new(),
        source: Source::Manual,
    }
}

#[test]
fn narrow_portfolio_keeps_signed_foreign_balances_on_one_line() -> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    for (name, balance) in [
        ("资产:Local wallet", -128_456_789_005),
        ("资产/USD:Dollar account", 128_456_789_005),
        ("资产/HKD:Hong Kong account", -128_456_789_005),
    ] {
        let account = Account::parse(name).unwrap();
        repository::save(
            &db,
            &journal::opening(entry(name, date(2026, 12, 5)), &account, balance).unwrap(),
        )
        .unwrap();
    }
    let (mut app, _) = start_fixed(dir.path(), Vec::new());
    app.set_viewport(Size::new(Points(360.0), Points(780.0)))?;
    app.set_environment("large portfolio text", |e| e.font_scale = 1.3)?;
    app.press_ready("label:Assets")?;
    app.wait_for("label:CNY −1,284,567,890.05")?;
    for value in ["US$1,284,567,890.05", "−HK$1,284,567,890.05"] {
        let selector = format!("text:{value}");
        app.wait_for(&selector)?;
        let layout = app.screen().layout(&selector)?.unwrap();
        let bounds = layout.bounds;
        assert!(
            bounds.origin.x.0 >= 0.0
                && bounds.origin.x.0 + bounds.size.width.0 <= 360.1
                && bounds.size.height.0 <= 32.0,
            "{value}: {layout:?}"
        );
    }
    Ok(())
}

#[test]
fn estimated_history_exact_review_comparison_all_dates() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let cash = Account::parse("资产:Long-term cash").unwrap();
    let usd = Account::parse("资产/USD:Dollar account").unwrap();
    repository::save(
        &db,
        &journal::opening(entry("opening", date(2024, 1, 1)), &cash, 10_000).unwrap(),
    )
    .unwrap();
    repository::save(
        &db,
        &journal::opening(entry("usd", date(2026, 11, 1)), &usd, 10_000).unwrap(),
    )
    .unwrap();
    currency::save_rate(
        &db,
        &FxRate {
            currency: Currency::USD,
            day: date(2026, 11, 15),
            rate: 7_000_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    repository::save(
        &db,
        &journal::receive(
            entry("Income", date(2026, 12, 3)),
            &cash,
            &defaults::income("工资"),
            5_000,
        )
        .unwrap(),
    )
    .unwrap();
    let mut correction = entry("Correction", date(2026, 12, 4));
    correction.source = Source::BalanceCheck;
    repository::save(
        &db,
        &journal::adjustment(correction, &cash, -1_000).unwrap(),
    )
    .unwrap();
    let (mut app, _) = start_fixed(dir.path(), Vec::new());
    app.press_ready("label:Assets")?;
    app.wait_for("label:CNY 840.00")?;
    app.wait_for("id:extension-sparkline")?;
    assert!(!app.shows("id:extension-action-hero-week"));
    action(&mut app, "hero-full-history")?;
    app.wait_for("text:Asset analysis")?;
    ready(&mut app, "label:Period: Last 7 days")?;
    app.wait_for("text:8 of 8 days")?;
    app.wait_for("label:CNY 840.00")?;
    ready(&mut app, "label:Period: All")?;
    app.wait_for("text:/ of 1070 days/")?;
    app.wait_until("id:extension-control-history-period-all", GONE, |screen| {
        screen
            .accessibility(Some("id:extension-control-history-period-all"))
            .ok()
            .flatten()
            .is_some_and(|node| node.selected)
    })?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Review")?;
    common::review::choose(&mut app, "This week")?;
    common::review::selected(&mut app, "week-0")?;
    app.wait_for("text:Nov 30 – Dec 5")?;
    common::review::press(&mut app, "id:extension-action-open-finance")?;
    action(&mut app, "open-trend")?;
    app.wait_for("text:Asset analysis")?;
    app.wait_for("text:7 of 7 days")?;
    app.wait_for("text:/.*40[.]00.*/")?;
    action(&mut app, "source-adjustment")?;
    app.wait_for("text:/.*Correction.*/")?;
    app.wait_for("id:trend-inspector")?;
    let before = visible_chart(&mut app, "native-asset-history")?;
    ready(&mut app, "label:Period: All")?;
    app.wait_for("text:/ of 1070 days/")?;
    app.wait_for("id:extension-sparkline")?;
    let after_period = visible_chart(&mut app, "native-asset-history")?;
    assert_eq!(
        after_period.id, before.id,
        "period switch remounted the chart"
    );
    assert_eq!(after_period.bounds.size, before.bounds.size);
    action(&mut app, "history-daily")?;
    // The ninth day is on the second page.
    common::tab::scroll_until(
        &mut app,
        "id:history-days",
        "id:history-days >> text:Nov 27, 2026",
        nsh_core::geometry::Points(450.0),
        10,
    )?;
    let after_page = visible_chart(&mut app, "native-asset-history")?;
    assert_eq!(after_page.id, before.id, "pagination remounted the chart");
    assert_eq!(after_page.bounds.size, before.bounds.size);
    action(&mut app, "history-gap-0")?;
    app.wait_for("text:2026-11-01 — 2026-11-14")?;
    app.press_ready("label:Back")?;
    ready(&mut app, "label:Period: Year to date")?;
    app.wait_for("text:/ of 340 days/")?;
    assert!(!app.shows("id:extension-action-history-native"));
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    Ok(())
}

#[test]
fn archived_accounts_and_closed_holdings_follow_selected_assets_provider() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let cash = Account::parse("资产:Cash for sales").unwrap();
    repository::create_account(&db, &cash).unwrap();
    for i in 0..9 {
        let account = Account::parse(&format!("资产:Archived {i}")).unwrap();
        repository::create_account(&db, &account).unwrap();
        repository::set_account_archived(&db, &account, true).unwrap();
        let security = Security::new(&format!("closed-{i}"), &format!("Closed {i}")).unwrap();
        for (kind, day, name, cash_account) in [
            (Kind::Opening, date(2026, 11, 1), "open", None),
            (Kind::Sell, date(2026, 11, 2), "sell", Some(cash.clone())),
        ] {
            store::add_trade(
                &db,
                if kind == Kind::Opening {
                    Some(&security)
                } else {
                    None
                },
                &Trade {
                    id: format!("{name}-{i}"),
                    security: security.id.clone(),
                    at: day.at(10, i, 0, 0),
                    kind,
                    quantity: holdings::SCALE,
                    price: holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: cash_account,
                },
                date(2026, 12, 5),
            )
            .unwrap();
        }
    }
    let (mut app, _) = start_fixed(dir.path(), Vec::new());
    app.press_ready("label:Assets")?;
    app.press_ready("id:extension-control-asset-section-accounts")?;
    action(&mut app, "archived-accounts")?;
    app.wait_for("id:extension-action-archived-account-0 >> text:Archived 0")?;
    action(&mut app, "archived-accounts-more")?;
    app.wait_for("id:extension-action-archived-account-8 >> text:Archived 8")?;
    action(&mut app, "archived-account-8")?;
    action(&mut app, "account-edit-account")?;
    app.wait_for("Reactivate account")?;
    app.press_ready("Reactivate account")?;
    app.wait_for("id:extension-action-account-edit-account")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-action-archived-accounts >> text:8")?;
    app.wait_for_gone("id:extension-action-archived-account-8", GONE)?;
    assert!(
        !repository::archived_accounts(&db)
            .unwrap()
            .iter()
            .any(|a| a.name() == "Archived 8")
    );
    app.press_ready("id:extension-control-asset-section-holdings")?;
    action(&mut app, "closed-holdings")?;
    app.wait_for("id:extension-action-closed-holding-0 >> text:Closed 8")?;
    action(&mut app, "closed-holdings-more")?;
    app.wait_for("id:extension-action-closed-holding-8 >> text:Closed 0")?;
    action(&mut app, "closed-holding-8")?;
    app.wait_for("id:extension-action-holding-record")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-action-closed-holding-8")?;
    Ok(())
}

#[test]
fn portfolio_period_analysis_and_position_order() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let start = date(2026, 11, 1);
    let today = date(2026, 12, 5);
    for (name, balance) in [
        ("资产:招商银行", 6873456),
        ("资产:日常钱包", 163482),
        ("资产/USD:美元账户", 140000),
        ("负债:信用卡", -381234),
    ] {
        let account = Account::parse(name).unwrap();
        repository::save(
            &db,
            &journal::opening(entry(name, start), &account, balance).unwrap(),
        )
        .unwrap();
    }
    currency::save_rate(
        &db,
        &FxRate {
            currency: Currency::USD,
            day: start,
            rate: 7130000,
            source: "manual".into(),
        },
    )
    .unwrap();
    let cash = Account::parse("资产:招商银行").unwrap();
    repository::save(
        &db,
        &journal::receive(
            entry("salary", date(2026, 12, 2)),
            &cash,
            &defaults::income("工资"),
            820000,
        )
        .unwrap(),
    )
    .unwrap();
    for (id, name, price, qty) in [
        ("broad", "沪深 300", 42, 1000),
        ("gold", "黄金 ETF", 18, 1500),
    ] {
        let security = Security::new(id, name).unwrap();
        store::add_trade(
            &db,
            Some(&security),
            &Trade {
                id: format!("open-{id}"),
                security: id.into(),
                at: start.at(9, 0, 0, 0),
                kind: Kind::Opening,
                quantity: qty * holdings::SCALE,
                price: price * holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            },
            today,
        )
        .unwrap();
        for i in [0, 4, 30, 34] {
            let day = start.checked_add(jiff::Span::new().days(i)).unwrap();
            let step = if id == "gold" { 3 } else { -1 };
            store::set_quote(
                &db,
                &holdings::Quote {
                    security: id.into(),
                    day,
                    price: price * holdings::SCALE
                        + (i * step + (i * 31) % 17 + (i * 7) % 23 - 20) * 23000,
                },
                today,
            )
            .unwrap();
        }
    }
    let (mut app, storage) = start_fixed(dir.path(), Vec::new());
    app.press_ready("label:Assets")?;
    app.press_ready("id:asset-display-unit")?;
    app.press_ready("id:asset-unit-USD")?;
    app.wait_for("id:asset-display-unit >> text:USD")?;
    app.press_ready("id:asset-display-unit")?;
    app.press_ready("id:asset-unit-CNY")?;
    app.wait_for("id:asset-display-unit >> text:CNY")?;
    action(&mut app, "hero-full-history")?;
    app.wait_for("text:Sources of change")?;
    app.press_ready("id:extension-control-analysis-allocation")?;
    app.press_ready("id:extension-control-allocation-mode-member")?;
    app.wait_for("text:/黄金 ETF · CNY/")?;
    app.press_ready("label:Back")?;
    action(&mut app, "hide-amounts")?;
    app.wait_for_gone("id:extension-action-hero-full-history", GONE)?;
    assert!(!app.shows("id:asset-balance-sheet"));
    assert!(!app.shows("id:trend-inspector"));
    action(&mut app, "show-amounts")?;
    common::tab::press(
        &mut app,
        "pane-assets",
        "id:extension-control-asset-section-holdings",
    )?;
    app.wait_for("id:extension-action-holding-0 >> text:沪深 300")?;
    for (metric, first) in [
        ("value", "黄金 ETF"),
        ("value", "沪深 300"),
        ("gain", "黄金 ETF"),
        ("gain", "沪深 300"),
        ("return", "黄金 ETF"),
        ("return", "沪深 300"),
    ] {
        common::tab::press(
            &mut app,
            "pane-assets",
            &format!("id:extension-control-holding-order-{metric}"),
        )?;
        app.wait_for(&format!("id:extension-action-holding-0 >> text:{first}"))?;
    }
    app.press_ready("id:extension-action-asset-add")?;
    app.press_ready("id:extension-action-tool-buy")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Record a purchase of ")
    );
    app.press_ready("label:Back")?;
    app.wait_for("id:holding-metrics-toggle")?;
    app.press_ready("id:holding-metrics-toggle")?;
    app.wait_for("label:Show position gains and losses")?;
    drop(app);
    let (mut app, _) = start_fixed(dir.path(), storage.entries().into_iter().collect());
    app.press_ready("label:Assets")?;
    for selector in [
        "id:extension-control-asset-section-holdings",
        "id:extension-control-holding-order-return",
    ] {
        app.wait_until(selector, GONE, |screen| {
            screen
                .accessibility(Some(selector))
                .ok()
                .flatten()
                .is_some_and(|node| node.selected)
        })?;
    }
    app.wait_for("label:Show position gains and losses")?;
    app.wait_for("id:extension-action-holding-0 >> text:沪深 300")?;
    common::tab::press(
        &mut app,
        "pane-assets",
        "id:extension-control-hero-period-week",
    )?;
    action(&mut app, "asset-tools")?;
    assert!(!app.shows("id:extension-action-event-2026-12-02"));
    app.press_ready("id:extension-action-ask-asset-change")?;
    app.wait_for("label:Message")?;
    let screen = app.screen();
    let question = screen.input_text("label:Message")?.unwrap_or_default();
    assert!(
        question.contains("2026-11-28") && question.contains("2026-12-05"),
        "{question}"
    );
    Ok(())
}
