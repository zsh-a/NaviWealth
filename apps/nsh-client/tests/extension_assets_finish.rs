//! Acceptance of the final Assets semantic pages and unified provider preferences.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use jiff::{civil::date, tz::TimeZone};
use navi_finance::{
    account::{Account, defaults},
    currency::{self, Currency, FxRate},
    holdings::{self, Kind, Security, Trade, store},
    journal::{self, Entry, Source},
    repository,
};
use nsh_core::{
    geometry::Points,
    platform::{Locale, LocaleSettings},
};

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
fn manager(app: &mut Headless) -> Result<(), String> {
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press("text:Extensions")
}
fn home(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    Ok(())
}
fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |s| s.enabled(selector).unwrap_or(false))?;
    app.press(selector)
}
fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    ready(app, &format!("id:extension-action-{id}"))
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
fn estimated_history_exact_review_comparison_all_dates_and_native_recovery() -> Result<(), String> {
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
    let (mut app, storage) = start_fixed(dir.path(), Vec::new());
    manager(&mut app)?;
    app.on_pick(|_| {
        vec![PickedFile::new(
            "asset-history.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::ASSET_HISTORY.to_vec()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-asset-history")?;
    app.press("text:资产估算历史")?;
    app.press("Use for asset history")?;
    app.wait_for("Restore native asset history")?;
    assert!(storage.entries()["extension.providers.v3"].contains("asset-history"));
    home(&mut app)?;
    app.press("label:Assets")?;
    app.press("label:/^Asset changes/")?;
    app.wait_for("text:Asset changes")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    app.press("text:资产估算历史")?;
    app.press("text:/^Read full estimated asset history/")?;
    home(&mut app)?;
    review_finance(&mut app)?;
    app.press("Trend")?;
    app.wait_for("text:资产估算历史")?;
    app.wait_for("text:2026-11-29 — 2026-12-05")?;
    action(&mut app, "history-breakdown")?;
    app.wait_for("text:/.*40[.]00.*/")?;
    app.wait_for("text:/.*Correction.*/")?;
    action(&mut app, "breakdown-back")?;
    ready(&mut app, "label:期间: 全部")?;
    app.wait_for("text:2024-01-01 — 2026-12-05")?;
    app.wait_for("id:extension-sparkline")?;
    action(&mut app, "history-points-next")?;
    app.wait_for("id:extension-action-history-points-prev")?;
    action(&mut app, "history-gap-0")?;
    app.wait_for("text:2026-11-01 – 2026-11-14")?;
    app.press("label:Back")?;
    ready(&mut app, "label:期间: 今年以来")?;
    app.wait_for("text:2025-12-31 — 2026-12-05")?;
    action(&mut app, "history-native")?;
    app.wait_for("text:Asset changes")?;
    app.wait_for("id:trend-period-more >> text:YTD")?;
    app.press("label:Back")?;
    app.wait_for("text:2025-12-31 — 2026-12-05")?;
    app.press("label:Back")?;
    app.wait_for("text:Net worth change")?;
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
    let (mut app, storage) = start_fixed(dir.path(), Vec::new());
    app.wait_until("Assets provider ready", GONE, |_| {
        db.query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='asset-overview' AND event='contract-passed'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .is_ok_and(|count| count > 0)
    })?;
    manager(&mut app)?;
    app.press("text:资产概览")?;
    app.press("Use as main page · Assets")?;
    app.wait_for("Restore default page")?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    home(&mut app)?;
    app.press("label:Assets")?;
    assert!(storage.entries()["extension.providers.v3"].contains("asset-overview"));
    action(&mut app, "tool-archived-accounts")?;
    app.wait_for("text:Archived 0")?;
    action(&mut app, "archive-next")?;
    app.wait_for("text:Archived 8")?;
    app.press("Archived 8")?;
    app.wait_for("Reactivate account")?;
    app.press("Reactivate account")?;
    app.press("label:Back")?;
    app.wait_for_gone("text:Archived 8", GONE)?;
    assert!(
        !repository::archived_accounts(&db)
            .unwrap()
            .iter()
            .any(|a| a.name() == "Archived 8")
    );
    app.press("label:Back")?;
    action(&mut app, "tool-closed-holdings")?;
    app.wait_for("text:Closed 8")?;
    action(&mut app, "archive-next")?;
    app.wait_for("text:Closed 0")?;
    app.press("Closed 0")?;
    app.wait_for("label:Record trade")?;
    app.press("label:Back")?;
    action(&mut app, "archive-native")?;
    app.wait_for("text:Closed holdings")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    Ok(())
}
