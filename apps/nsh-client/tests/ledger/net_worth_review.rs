//! Review's net-worth change: parts, drill-down, missing rates and the
//! ledger-only headline.
use crate::common;

use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    currency::Currency,
    holdings::{self, Kind, Quote, Security, Trade, store},
    journal::{self, Entry, Source},
    repository,
};

fn entry(id: &str, day: jiff::civil::Date, source: Source) -> Entry {
    Entry {
        id: id.into(),
        at: day.at(12, 0, 0, 0),
        payee: id.into(),
        note: String::new(),
        source,
    }
}

/// Starts once to create the database, lets `seed` write it, starts again.
fn seeded(seed: impl FnOnce(&rusqlite::Connection)) -> (Headless, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    seed(&db);
    drop(db);
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    (app, dir)
}

fn long_ago() -> jiff::civil::Date {
    today().plus_days(-40).0
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    app.press_ready(&selector)
}

fn current_finance(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Review")?;
    common::review::choose(app, "This week")?;
    common::review::press(app, "id:extension-action-open-finance")?;
    app.wait_for("text:Net worth change (CNY)")
}

fn history(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Assets")?;
    common::tab::press(app, "pane-assets", "id:extension-action-hero-full-history")?;
    app.wait_for("text:Asset analysis")
}

#[test]
fn recorded_parts_explain_the_change_and_corrections_open_their_entry() -> Result<(), String> {
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let (mut app, _dir) = seeded(|db| {
        let day = today().0;
        for t in [
            journal::opening(entry("Opening", long_ago(), Source::Manual), &cash, 100_000),
            journal::receive(
                entry("Salary", day, Source::Manual),
                &cash,
                &defaults::income("工资"),
                500_000,
            ),
            journal::spend(
                entry("Lunch", day, Source::Manual),
                &cash,
                &defaults::expense("餐饮"),
                3_150,
            ),
            journal::adjustment(entry("Check", day, Source::BalanceCheck), &cash, -2_000),
        ] {
            repository::save(db, &t.unwrap()).unwrap();
        }
    });
    current_finance(&mut app)?;
    app.wait_for("id:extension-action-open-spending-categories")?;
    app.wait_for("text:+¥4,948.50")?;
    app.wait_for("text:¥1,000.00 → ¥5,948.50")?;
    app.wait_for("text:Economic change +¥4,968.50")?;
    app.wait_for("text:Bookkeeping adjustments −¥20.00")?;
    app.wait_for("text:+¥5,000.00")?;
    app.wait_for("text:−¥31.50")?;
    action(&mut app, "open-adjustments")?;
    app.wait_for("text:Check")?;
    action(&mut app, "open-transaction-0")?;
    app.wait_for("text:Balance adjustment")?;
    Ok(())
}

#[test]
fn investments_open_per_holding() -> Result<(), String> {
    let (mut app, _dir) = seeded(|db| {
        let etf = Security::new("etf", "Test ETF").unwrap();
        let opening = Trade {
            id: "open".into(),
            security: "etf".into(),
            at: long_ago().at(10, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 100 * holdings::SCALE,
            price: 10 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        };
        store::add_trade(db, Some(&etf), &opening, today().0).unwrap();
        for (day, price) in [(long_ago(), 10), (today().0, 12)] {
            let quote = Quote {
                security: "etf".into(),
                day,
                price: price * holdings::SCALE,
            };
            store::set_quote(db, &quote, today().0).unwrap();
        }
    });
    current_finance(&mut app)?;
    app.wait_for("text:+¥200.00")?;
    action(&mut app, "open-investment")?;
    app.wait_for("text:Test ETF")?;
    Ok(())
}

#[test]
fn a_missing_rate_is_said_instead_of_a_partial_split() -> Result<(), String> {
    let usd = Account::new_in(AccountKind::Assets, "Broker cash", Currency::USD).unwrap();
    let (mut app, _dir) = seeded(|db| {
        let t = journal::opening(entry("USD", long_ago(), Source::Manual), &usd, 10_000);
        repository::save(db, &t.unwrap()).unwrap();
    });
    current_finance(&mut app)?;
    app.wait_for("text:Missing rates: USD")?;
    assert!(!app.shows("text:/^经济变化/"));
    assert!(!app.shows("text:/^CNY .* → CNY/"));
    Ok(())
}

#[test]
fn assets_explains_the_inspected_close_from_the_first_plotted_close() -> Result<(), String> {
    let cash = Account::parse("资产:Wallet").unwrap();
    let (mut app, _dir) = seeded(|db| {
        let day = today();
        for t in [
            journal::opening(
                entry("Baseline", day.plus_days(-2).0, Source::Manual),
                &cash,
                10000,
            ),
            journal::spend(
                entry("Bus", day.plus_days(-1).0, Source::Manual),
                &cash,
                &defaults::expense("交通"),
                250,
            ),
            journal::adjustment(
                entry("Correction", day.0, Source::BalanceCheck),
                &cash,
                -1000,
            ),
        ] {
            repository::save(db, &t.unwrap()).unwrap();
        }
    });
    history(&mut app)?;
    let start_day = today().plus_days(-2).0;
    app.wait_for(&format!(
        "text:vs {}: −¥12.50",
        comparison_date(start_day, today().0)
    ))?;
    app.wait_for("text:Sources of change")?;
    app.wait_for("text:−¥2.50")?;
    app.wait_for("text:−¥10.00")?;
    assert!(!app.shows("id:extension-action-breakdown-adjustment-0"));
    action(&mut app, "history-events")?;
    app.wait_for(&format!(
        "id:extension-action-event-{}",
        today().plus_days(-1).0
    ))?;
    action(&mut app, "history-events")?;
    action(&mut app, "source-adjustment")?;
    let correction = "id:extension-action-breakdown-adjustment-0";
    app.wait_for(&format!("{correction} >> text:Correction"))?;
    app.wait_for(&format!(
        "{correction} >> text:{}",
        today().0.strftime("%b %-d, %Y")
    ))?;
    app.wait_for(&format!("{correction} >> text:−¥10.00"))?;
    action(&mut app, "breakdown-adjustment-0")?;
    app.wait_for("text:Balance adjustment")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for(&format!("{correction} >> text:Correction"))?;
    // The sources follow the inspected day without leaving the page.
    // Three days are plotted; a tap in the middle reads yesterday.
    app.press_ready("id:trend-inspector")?;
    let day = today().plus_days(-1).0;
    app.wait_for(&format!("label:{day}"))?;
    app.wait_for(&format!(
        "label:Sources of change · {}",
        history_interval(start_day, day)
    ))?;
    app.wait_for_gone("text:Correction", GONE)?;
    app.wait_for("text:−¥2.50")?;
    Ok(())
}

#[test]
fn assets_does_not_shift_the_baseline_past_a_missing_dated_rate() -> Result<(), String> {
    use navi_finance::currency::{self, FxRate};
    let usd = Account::parse("资产/USD:Broker").unwrap();
    let (mut app, _dir) = seeded(|db| {
        repository::save(
            db,
            &journal::opening(
                entry("Opening", today().plus_days(-4).0, Source::Manual),
                &usd,
                10_000,
            )
            .unwrap(),
        )
        .unwrap();
        currency::save_rates(
            db,
            &[FxRate {
                currency: Currency::USD,
                day: today().0,
                rate: 7_000_000,
                source: "manual".into(),
            }],
        )
        .unwrap();
    });
    history(&mut app)?;
    app.wait_for("text:Missing USD rate")?;
    assert!(!app.shows("text:Rates"));
    Ok(())
}

#[test]
fn disjoint_missing_currency_ranges_open_their_own_dates() -> Result<(), String> {
    let usd = Account::parse("资产/USD:Broker").unwrap();
    let (mut app, _dir) = seeded(|db| {
        for (id, days, amount) in [
            ("Early", -10, 2_000),
            ("Settled", -8, -2_000),
            ("First", -6, 10_000),
            ("Closed", -4, -10_000),
            ("Second", -2, 3_000),
        ] {
            let txn = journal::adjustment(
                entry(id, today().plus_days(days).0, Source::Manual),
                &usd,
                amount,
            )
            .unwrap();
            repository::save(db, &txn).unwrap();
        }
    });
    history(&mut app)?;
    for (index, (from, to)) in [(-10, -9), (-6, -5), (-2, 0)].into_iter().enumerate() {
        let span = format!(
            "{} — {}",
            today().plus_days(from).0,
            today().plus_days(to).0
        );
        let gap = format!("id:extension-action-history-gap-{index}");
        app.wait_for(&format!("{gap} >> text:Missing USD rate"))?;
        app.wait_for(&format!(
            "{gap} >> text:{}",
            history_interval(today().plus_days(from).0, today().plus_days(to).0)
        ))?;
        action(&mut app, &format!("history-gap-{index}"))?;
        app.wait_for(&format!("text:Missing rate · {span}"))?;
        app.press_ready("label:Back")?;
        app.wait_for("text:Asset analysis")?;
    }
    Ok(())
}

#[test]
fn account_history_keeps_matched_checks_and_original_adjustments_after_backfills()
-> Result<(), String> {
    let own = Account::parse("负债:Card").unwrap();
    let (mut app, _dir) = seeded(|db| {
        let day = today().plus_days(-2).0;
        repository::create_account(db, &own).unwrap();
        repository::save(
            db,
            &journal::opening(
                entry("seed", day.yesterday().unwrap(), Source::Manual),
                &own,
                -10000,
            )
            .unwrap(),
        )
        .unwrap();
        for (id, hour, actual) in [("matched", 11, -10000), ("corrected", 12, -12500)] {
            repository::confirm_balance(
                db,
                &repository::BalanceCheck {
                    id: id.into(),
                    account: own.clone(),
                    day,
                    actual,
                    checked_at: today().0.at(hour, 0, 0, 0),
                },
                -10000,
            )
            .unwrap();
        }
        // A later entry about an older date must not advance the summary.
        repository::confirm_balance(
            db,
            &repository::BalanceCheck {
                id: "older-check".into(),
                account: own.clone(),
                day: today().plus_days(-4).0,
                actual: 0,
                checked_at: today().0.at(15, 0, 0, 0),
            },
            0,
        )
        .unwrap();
        repository::save(
            db,
            &journal::spend(
                entry("Backdated", day, Source::Manual),
                &own,
                &defaults::expense("餐饮"),
                2000,
            )
            .unwrap(),
        )
        .unwrap();
    });
    app.press_ready("label:Assets")?;
    app.wait_for("text:Card")?;
    common::tab::press(&mut app, "pane-assets", "id:extension-action-debt-0")?;
    app.wait_for("id:native-assets-account")?;
    app.wait_for("label:CNY 145.00")?;
    action(&mut app, "account-checks-toggle")?;
    app.wait_for("text:/.*Matched when checked/")?;
    app.wait_for("text:/.*¥100[.]00.*/")?;
    let check = "id:extension-action-account-check-correction-0";
    app.wait_for(&format!("{check} >> text:¥125.00"))?;
    app.wait_for(&format!("{check} >> text:Adjustment +¥25.00"))?;
    app.wait_for(&format!(
        "{check} >> text:/.*12:00:00 · Check entry created/"
    ))?;
    action(&mut app, "account-check-correction-0")?;
    app.wait_for("text:Balance adjustment")?;
    app.press_ready("id:record-more")?;
    app.wait_for("id:record-menu >> label:Revoke balance entry")?;
    app.press_ready("id:task-header >> label:Back")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:/.*Matched when checked/")?;
    Ok(())
}
