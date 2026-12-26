//! Owner-confirmed statement imports and optional row enrichment share the
//! existing ledger review. Hooks only propose private extension storage changes.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, defaults},
    import::{Rules, store},
    journal, repository,
    statement::Provider,
};
use rusqlite::{Connection, OptionalExtension};

fn pick(app: &mut Headless, name: &str, bytes: &[u8]) {
    let name = name.to_owned();
    let bytes = bytes.to_vec();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            name.clone(),
            "application/octet-stream",
            ImageData::new(bytes.clone()),
        )]
    });
}

fn seed(db: &Connection) {
    let old = Account::parse("资产:Old wallet").unwrap();
    let new = Account::parse("资产:New wallet").unwrap();
    for days in [61, 31] {
        let entry = journal::Entry {
            id: format!("prior-{days}"),
            at: today().plus_days(-days).0.at(9, 0, 0, 0),
            payee: "Apple Music".into(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(
            db,
            &journal::spend(entry, &old, &defaults::other_expense(), 1100).unwrap(),
        )
        .unwrap();
    }
    repository::create_account(db, &new).unwrap();
    let mut rules = Rules::default();
    rules.remember_method(Provider::Alipay, "余额", new);
    repository::save_rules(db, &rules).unwrap();
}

fn csv(payee: &str, amount: &str) -> String {
    format!(
        "支付宝交易记录明细\n交易时间,交易分类,交易对方,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号\n{} 12:00:00,其他,{payee},购买,支出,{amount},余额,交易成功,new-1,order-one\n",
        today()
    )
}

fn extensions(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    Ok(())
}

fn open_import(app: &mut Headless, payee: &str, amount: &str) -> Result<(), String> {
    pick(app, "new.csv", csv(payee, amount).as_bytes());
    app.press_ready("label:Records")?;
    app.press_records_utility("statement-import")?;
    app.wait_for("Choose statement file")?;
    app.press_ready("Choose statement file")?;
    app.wait_for("text:/^new.csv · /")?;
    Ok(())
}
fn commit(app: &mut Headless) -> Result<(), String> {
    app.press_ready("id:import-summary >> text:Import 1")?;
    app.wait_for("task-sheet >> text:Import 1?")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("1 record saved")?;
    Ok(())
}
fn pending(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM ext_import_hook_batches", [], |r| {
        r.get(0)
    })
    .unwrap()
}
fn hook_runs(db: &Connection) -> i64 {
    db.query_row(
        "SELECT count(*) FROM ext_audit WHERE ext='subs' AND event='import-hook-ran'",
        [],
        |r| r.get(0),
    )
    .unwrap()
}
fn private(db: &Connection) -> Value {
    db.query_row("SELECT body FROM ext_storage WHERE ext='subs'", [], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .unwrap()
    .map_or(json!({}), |body| serde_json::from_str(&body).unwrap())
}

#[test]
fn subscription_hook_only_after_commit_undo_clears_and_restart_does_not_replay()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let db = prepared_db(dir.path());
    seed(&db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Fixed expenses")?;
    assert!(
        !db.query_row(
            "SELECT granted FROM ext_grants WHERE ext='subs' AND permission='import-hook'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap()
    );
    extensions(&mut app)?;
    app.press_ready("text:固定支出管理")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Check committed statement imports")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    open_import(&mut app, "Apple Music", "11.00")?;
    app.wait_for("id:import-summary >> text:Selected 1")?;
    assert_eq!(pending(&db), 0);
    assert_eq!(hook_runs(&db), 0);
    commit(&mut app)?;
    // The exact same source may be imported again after Undo, but the first
    // receipt and any delayed result cannot become a suggestion for it.
    app.press_ready("Undo import")?;
    app.wait_for("label:Records")?;
    assert_eq!(pending(&db), 0);
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    open_import(&mut app, "Apple Music", "11.00")?;
    commit(&mut app)?;
    app.press_ready("Done")?;
    app.press_ready("label:Today")?;
    app.wait_for("text:Did Apple Music change its payment account?")?;
    assert_eq!(pending(&db), 1);
    assert_eq!(private(&db), json!({}));
    let entries = repository::transactions(&db).unwrap();
    assert_eq!(entries.len(), 3);
    let runs = hook_runs(&db);
    assert!((1..=2).contains(&runs));
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Did Apple Music change its payment account?")?;
    assert_eq!(hook_runs(&db), runs, "restart must not replay the hook");
    let receipt: String = db
        .query_row("SELECT receipt FROM ext_import_hook_batches", [], |r| {
            r.get(0)
        })
        .unwrap();
    app.press_ready("id:today-import-check")?;
    app.wait_for("task-sheet >> text:Update")?;
    assert!(!app.shows("task-sheet >> id:today-insight"));
    assert_eq!(pending(&db), 1);
    app.press_ready(&format!("id:extension-hook-subs-{receipt} >> text:Update"))?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(pending(&db), 0, "private update failed: {:?}", private(&db));
    app.wait_for_gone("text:Did Apple Music change its payment account?", GONE)?;
    assert_eq!(pending(&db), 0);
    let metadata = private(&db);
    let patch = metadata
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .as_str()
        .unwrap();
    let patch: Value = serde_json::from_str(patch).unwrap();
    assert_eq!(patch["from"], "资产:Old wallet");
    assert_eq!(patch["to"], "资产:New wallet");
    assert_eq!(repository::transactions(&db).unwrap(), entries);
    app.press_ready("id:extension-action-subscription-page")?;
    app.wait_for("text:Plans")?;
    app.wait_for("text:/.*New wallet.*/")?;
    Ok(())
}

#[test]
fn revoked_import_hook_removes_pending_proposal_and_regrant_does_not_replay() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let db = prepared_db(dir.path());
    seed(&db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    extensions(&mut app)?;
    app.press_ready("text:固定支出管理")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Check committed statement imports")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    open_import(&mut app, "Apple Music", "11.00")?;
    commit(&mut app)?;
    app.press_ready("Done")?;
    app.press_ready("label:Today")?;
    app.wait_for("text:Did Apple Music change its payment account?")?;
    assert_eq!(pending(&db), 1);
    extensions(&mut app)?;
    app.press_ready("text:固定支出管理")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Check committed statement imports")?;
    assert_eq!(pending(&db), 0);
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Check committed statement imports")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.wait_for_gone("text:Did Apple Music change its payment account?", GONE)?;
    assert_eq!(hook_runs(&db), 1);
    assert_eq!(private(&db), json!({}));
    assert_eq!(repository::transactions(&db).unwrap().len(), 3);
    Ok(())
}

#[test]
fn enrichment_is_explicit_durable_draft_edit_and_preserves_exact_source() -> Result<(), String> {
    check_enrichment(None, "买菜日用")
}

#[test]
fn enrichment_previews_the_owners_remembered_category_for_a_matched_merchant() -> Result<(), String>
{
    check_enrichment(Some("购物"), "购物")
}

fn check_enrichment(remembered: Option<&str>, expected: &str) -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let new = Account::parse("资产:New wallet").unwrap();
    repository::create_account(&db, &new).unwrap();
    let mut rules = Rules::default();
    rules.remember_method(Provider::Alipay, "余额", new.clone());
    if let Some(category) = remembered {
        rules.remember_payee("Fresh Market", defaults::expense(category));
    }
    repository::save_rules(&db, &rules).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    pick_extension_source(
        &mut app,
        "enrichment-probe.nshpkg",
        include_bytes!("../fixtures/extensions/enrichment-probe.json"),
    );
    extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:Passed")?;
    app.press_ready("text:Suggest merchants and categories for statement rows")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-enrichment-probe")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    open_import(&mut app, "FRESH MARKET #0457", "82.50")?;
    app.press_ready("label:Review FRESH MARKET #0457")?;
    app.press_ready("text:Get extension suggestions")?;
    app.wait_for("text:Merchant → Fresh Market")?;
    if remembered.is_some() {
        app.wait_for("text:Category → Shopping")?;
    }
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert!(
        store::active(&db)
            .unwrap()
            .unwrap()
            .payee_overrides
            .is_empty()
    );
    app.press_ready("text:Apply suggestion")?;
    let draft = store::active(&db).unwrap().unwrap();
    assert_eq!(draft.payee_overrides.get(&0).unwrap(), "Fresh Market");
    assert!(repository::transactions(&db).unwrap().is_empty());
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Records")?;
    app.press_records_utility("statement-import")?;
    app.wait_for("label:Review Fresh Market")?;
    assert_eq!(store::active(&db).unwrap().unwrap(), draft);
    commit(&mut app)?;
    let entries = repository::transactions(&db).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, "alipay:new-1");
    assert_eq!(entries[0].payee, "Fresh Market");
    assert_eq!(entries[0].amount_in(&new), -8250);
    assert_eq!(entries[0].amount_in(&defaults::expense(expected)), 8250);
    Ok(())
}
