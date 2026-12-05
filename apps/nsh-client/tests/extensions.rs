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
