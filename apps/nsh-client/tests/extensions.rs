//! App extensions on NSH (feature `extensions`): the built-in 订阅追踪 runs on the extension host
//! thread over a grant-filtered ledger snapshot and contributes a Today card; a revoked grant
//! (persisted) keeps it away.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use navi_finance::{
    account::{Account, defaults},
    journal, repository,
};

/// Four monthly subscriptions (30 days apart) and one-off spending, in the last 90 days.
fn seed_subscriptions(dir: &std::path::Path) {
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    let card = Account::parse("资产:Checking").unwrap();
    let mut n = 0;
    let mut spend = |days_ago: i32, payee: &str, minor: i64| {
        n += 1;
        let entry = journal::Entry {
            id: format!("seed-{n}"),
            at: today().plus_days(-days_ago).0.at(9, 0, 0, 0),
            payee: payee.into(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &card, &defaults::other_expense(), minor).unwrap(),
        )
        .unwrap();
    };
    for (payee, minor) in [
        ("健身房月卡", 19900),
        ("Apple Music", 1100),
        ("iCloud+ 200GB", 2100),
        ("网易云音乐", 1500),
    ] {
        spend(61, payee, minor);
        spend(31, payee, minor);
    }
    spend(1, "健身房月卡", 19900);
    spend(20, "盒马鲜生", 15630);
    spend(12, "盒马鲜生", 8820);
}

#[test]
fn the_subscription_extension_contributes_a_today_card() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:订阅")?;
    app.wait_for("text:¥246.00")?;
    app.wait_for("text:4 个订阅 · 每月")?;
    app.wait_for("text:健身房月卡")?;
    app.wait_for("text:由扩展「订阅追踪」提供")?;
    Ok(())
}

#[test]
fn a_revoked_read_finance_grant_keeps_the_card_away_across_restarts() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:¥246.00")?;
    drop(app);
    // The owner revoked the grant (as the extension page will write it).
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO ext_grants (ext, permission, granted) VALUES ('subs', 'read-finance', 0)",
        [],
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:Today")?;
    app.wait(std::time::Duration::from_millis(500))?;
    assert!(
        !app.shows("text:¥246.00"),
        "no snapshot of transactions without the grant, so no card"
    );
    Ok(())
}

#[test]
fn without_subscriptions_there_is_no_card() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.wait_for("label:Today")?;
    app.wait(std::time::Duration::from_millis(500))?;
    assert!(!app.shows("text:由扩展「订阅追踪」提供"));
    Ok(())
}

#[test]
fn the_extensions_page_turns_one_off_and_revokes_a_permission() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:¥246.00")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.wait_for("id:extension-subs")?;
    // Off: its card leaves at once.
    app.press("id:extension-subs >> text:On")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    app.wait_for_gone("text:¥246.00", GONE)?;
    // On again, but without reading transactions: it has nothing to show.
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("id:extension-subs >> text:On")?;
    app.press("id:extension-subs >> text:Read transactions (recent days only)")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    app.wait(std::time::Duration::from_millis(500))?;
    assert!(!app.shows("text:¥246.00"));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let granted: bool = db
        .query_row(
            "SELECT granted FROM ext_grants WHERE ext='subs' AND permission='read-finance'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!granted, "the revocation is kept");
    Ok(())
}

#[test]
fn a_published_fact_can_be_cited_by_the_review_reading() -> Result<(), String> {
    use nsh_testing::DialogAnswer;
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path());
    let reply = json!({"model":"test-model","stop_reason":"tool_use","content":[{
        "type":"tool_use","id":"reading-ext","name":"emit_result",
        "input":{"reading":[{"text":"Subscriptions come to ","fact":null},
            {"text":null,"fact":"ext:subs.monthly"},{"text":" a month.","fact":null}],
            "highlights":[],"questions":[]}}]});
    let model = network(200, reply);
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.wait_for("text:¥246.00")?;
    app.on_dialog(|_| DialogAnswer::Press("Send".into()));
    app.press("label:Review")?;
    app.press("Last month")?;
    app.press("Generate reading")?;
    app.wait_for("text:Subscriptions come to ¥246.00 a month.")?;
    app.wait_for("text:订阅每月合计 · 订阅追踪 ¥246.00")?;
    Ok(())
}
