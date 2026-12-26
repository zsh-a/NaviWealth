//! A test-only metadata observer never receives or saves the source
//! record value. An owner must review the private-table suggestion first.

use crate::common;
use common::{provider::*, *};
use navi_extensions::{PrivateDatabase, PrivateRow};
use rusqlite::Connection;

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}

fn extensions(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()
}

fn observed(db: &Connection) -> bool {
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext='foreground-probe' AND permission='observe-events'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

fn journal(db: &Connection) -> Vec<PrivateRow> {
    let body: String = db
        .query_row(
            "SELECT body FROM ext_private_data WHERE ext='foreground-probe'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let data: PrivateDatabase = serde_json::from_str(&body).unwrap();
    data.check().unwrap();
    data.tables["activity"].clone()
}

#[test]
fn foreground_observer_saves_only_reviewed_native_confirmation_metadata() -> Result<(), String> {
    const GRANT: &str = "text:/^Receive foreground activity notifications/";
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![propose(vec![json!({
        "kind":"weight", "day":today().to_string(), "weight_kg":68.4
    })])]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    pick_extension_source(
        &mut app,
        "foreground-probe.nshpkg",
        include_bytes!("../fixtures/extensions/foreground-probe.json"),
    );
    extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-foreground-probe")?;
    app.press_ready("text:Foreground probe")?;
    let db = Connection::open(database_in(dir.path())).unwrap();
    assert!(!observed(&db), "the observation grant defaults to off");
    assert!(journal(&db).is_empty());
    app.open_extension_section("Permissions")?;
    app.press_ready(GRANT)?;
    assert!(observed(&db));
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "I measured 68.4 kilograms today")?;
    wait_card(&mut app)?;
    app.wait_for("Confirm and save")?;
    assert!(stored_weights(dir.path()).is_empty());
    assert!(journal(&db).is_empty());
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 68.4)]);
    app.press_ready("label:Back")?;
    app.press_ready("label:Today")?;
    app.wait_for("text:Review record event")?;
    app.wait_for("text:1 records · weight")?;
    assert!(journal(&db).is_empty(), "a delivered event is not a write");

    ready(&mut app, "text:Review record event")?;
    app.wait_for("task-sheet >> Apply changes")?;
    assert!(journal(&db).is_empty(), "preview remains inert");
    ready(&mut app, "task-sheet >> Apply changes")?;
    app.wait_for_gone("text:Review record event", GONE)?;
    let rows = journal(&db);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id.len(), 32);
    assert!(
        rows[0]
            .id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    );
    assert_eq!(
        json!(rows[0].values),
        json!({"day":today().to_string(),"kind":"record-confirmed","count":1,"kinds":"weight"})
    );
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 68.4)]);
    assert_eq!(model.requests().len(), 1);

    // Revoking observation affects future deliveries, not the owner's
    // previously reviewed, extension-owned history.
    extensions(&mut app)?;
    app.press_ready("text:Foreground probe")?;
    app.open_extension_section("Permissions")?;
    app.press_ready(GRANT)?;
    assert!(!observed(&db));
    assert_eq!(journal(&db), rows);
    Ok(())
}

#[test]
fn import_activity_is_emitted_after_commit_and_undo_or_restart_never_replays() -> Result<(), String>
{
    use navi_finance::{
        account::Account, import::Rules, repository, statement::Provider as StatementProvider,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let bank = Account::parse("资产:Import wallet").unwrap();
    repository::create_account(&db, &bank).unwrap();
    let mut rules = Rules::default();
    rules.remember_method(StatementProvider::Alipay, "余额", bank);
    repository::save_rules(&db, &rules).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    pick_extension_source(
        &mut app,
        "foreground-probe.nshpkg",
        include_bytes!("../fixtures/extensions/foreground-probe.json"),
    );
    extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("text:/^Receive foreground activity notifications/")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-foreground-probe")?;
    assert!(observed(&db));
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    let csv = format!(
        "支付宝交易记录明细\n交易时间,交易分类,交易对方,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号\n{} 12:00:00,其他,Private merchant,购买,支出,23.45,余额,交易成功,activity-1,order-one\n",
        today()
    );
    let open_and_commit = |app: &mut Headless| -> Result<(), String> {
        let bytes = csv.as_bytes().to_vec();
        app.on_pick(move |_| {
            vec![PickedFile::new(
                "activity.csv",
                "text/csv",
                ImageData::new(bytes.clone()),
            )]
        });
        app.press_ready("label:Records")?;
        app.press_records_utility("statement-import")?;
        app.wait_for("Choose statement file")?;
        app.press_ready("Choose statement file")?;
        app.wait_for("text:/^activity.csv · /")?;
        assert!(journal(&db).is_empty());
        app.press_ready("id:import-summary >> text:Import 1")?;
        app.wait_for("task-sheet >> text:Import 1?")?;
        app.press_ready("task-sheet >> text:Confirm import")?;
        app.wait_for("1 record saved")
    };
    open_and_commit(&mut app)?;
    db.execute_batch(
        "
        INSERT INTO attachments(storage_key,media_type) VALUES('receipt.jpg','image');
        INSERT INTO record_attachments SELECT 'transaction',t.id,0,a.id
        FROM finance_transactions t CROSS JOIN attachments a WHERE a.storage_key='receipt.jpg';
    ",
    )
    .unwrap();
    app.press_ready("Undo import")?;
    app.wait_for("The records changed or could not be removed. No records were removed.")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    db.execute(
        "DELETE FROM record_attachments WHERE kind='transaction'",
        [],
    )
    .unwrap();
    app.press_ready("Undo import")?;
    app.wait_for("label:Records")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    app.press_ready("label:Today")?;
    app.wait_for_gone("text:Review import event", GONE)?;
    assert!(journal(&db).is_empty());
    open_and_commit(&mut app)?;
    app.press_ready("Done")?;
    app.press_ready("label:Today")?;
    app.wait_for("text:Review import event")?;
    assert!(journal(&db).is_empty());
    ready(&mut app, "text:Review import event")?;
    app.wait_for("task-sheet >> Apply changes")?;
    ready(&mut app, "task-sheet >> Apply changes")?;
    app.wait_for_gone("text:Review import event", GONE)?;
    let rows = journal(&db);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        json!(rows[0].values),
        json!({"day":today().to_string(),"kind":"import-committed","count":1,"kinds":null})
    );
    assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:Today")?;
    assert!(!app.shows("text:Review import event"));
    assert_eq!(journal(&db), rows);
    Ok(())
}
