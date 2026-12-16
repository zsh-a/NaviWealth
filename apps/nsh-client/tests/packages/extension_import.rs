//! Owner-picked extension file parsing, ordinary exact review and durable
//! report recovery without the parsing package or its permission.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountPurpose, defaults},
    import::store,
    repository,
    statement::Provider,
};

const CSV: &[u8] = include_bytes!("../../../../crates/navi-extensions/examples/ccb-statement.csv");

fn pick(app: &mut Headless, name: &str, bytes: &[u8]) {
    let name = name.to_owned();
    let bytes = bytes.to_vec();
    app.on_pick(move |request| {
        let nsh_core::picker::Pick::Files(request) = request else {
            panic!("expected file picker");
        };
        if name == "ccb-statement.csv" {
            assert_eq!(
                request.size_limit(),
                navi_finance::statement::MAX_FILE_BYTES as u64
            );
        }
        vec![PickedFile::new(
            name.clone(),
            "application/octet-stream",
            ImageData::new(bytes.clone()),
        )]
    });
}

fn extensions(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    Ok(())
}

fn enter(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Records")?;
    app.press_records_utility("statement-import")?;
    Ok(())
}

#[test]
fn optional_reader_needs_permission_and_an_explicit_file() -> Result<(), String> {
    let fixture = json!({
        "manifest":{"id":"transit-reader","name":"Transit reader","version":"1.0.0","api":"3","slots":[],
                    "permissions":["import-file"],"importer":{"extensions":["csv"]}},
        "script":r#"export function parseStatement({text}){
            const [header,day,minor]=text.trim().split(",");
            if(header!=="fare" || !/^[1-9]\d*$/.test(minor))throw new Error("Expected a transit fare");
            return {rows:[{line:1,date:day,kind:"expense",amount_minor:"-"+minor,currency:"CNY",payee:"Bus"}],issues:[],candidate_count:1};
        }"#
    });
    let package =
        navi_extensions::Package::from_source_json(&serde_json::to_vec(&fixture).unwrap()).unwrap();
    let source = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(source.path()), Vec::new(), None);
    pick_signed_extension(&mut app, "transit.nshpkg", package.bytes(), package.root());
    extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:Parse files you pick into statement drafts")?;
    app.back()?;
    app.wait_for("label:Import from file")?;
    assert!(!app.shows("id:extension-transit-reader"));
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    let db = rusqlite::Connection::open(database_in(source.path())).unwrap();
    let parse_count = || {
        db.query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='transit-reader' AND event='statement-parsed'",
            [], |r| r.get::<_, i64>(0)).unwrap()
    };
    assert_eq!(parse_count(), 0);
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-transit-reader")?;
    assert_eq!(parse_count(), 0, "sample checks never run on a live file");
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    enter(&mut app)?;
    app.press_ready("id:choose-reader")?;
    app.wait_for("label:Choose Transit reader")?;
    // Merely entering the import page does not pick or parse anything.
    assert!(store::active(&db).unwrap().is_none());
    assert_eq!(parse_count(), 0);
    pick(
        &mut app,
        "fare.csv",
        &vec![b'a'; navi_extensions::importer::MAX_IMPORT_FILE_BYTES + 4],
    );
    app.press_ready("label:Choose Transit reader")?;
    app.wait_for("text:The statement file exceeds the reader's size limit.")?;
    assert_eq!(parse_count(), 0);
    assert!(store::active(&db).unwrap().is_none());
    // The first real native invocation throws on a mismatched header. A
    // second request must reuse the linked module without retaining a result
    // or a draft from the rejected file.
    pick(&mut app, "fare.csv", b"other,columns\n1,2\n");
    app.press_ready("label:Choose Transit reader")?;
    app.wait_for("text:/^The selected extension could not parse this file/")?;
    assert_eq!(parse_count(), 0);
    assert!(store::active(&db).unwrap().is_none());
    pick(&mut app, "fare.csv", b"fare,2026-12-01,300");
    app.press_ready("label:Choose Transit reader")?;
    let provenance = "text:Parsed locally by extension Transit reader · 1.0.0";
    app.wait_for(provenance)?;
    assert_eq!(parse_count(), 1);
    let draft = store::active(&db).unwrap().unwrap();
    assert_eq!(draft.report().provider.key(), "ext:transit-reader");
    assert!(serde_json::to_value(&draft).unwrap().get("text").is_none());
    app.press_ready("label:Back")?;
    extensions(&mut app)?;
    app.press_ready("text:Transit reader")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Parse files you pick into statement drafts")?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='transit-reader' AND permission='import-file'",[],|r|r.get::<_,bool>(0)).unwrap());
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Uninstall and keep data".into()));
    app.open_extension_section("Package & versions")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("id:extension-transit-reader", GONE)?;
    drop(app);
    let (mut app, _) = start_in(Some(source.path()), Vec::new(), None);
    enter(&mut app)?;
    app.wait_for(provenance)?;
    assert_eq!(store::active(&db).unwrap().unwrap(), draft);
    assert_eq!(parse_count(), 1);
    Ok(())
}

#[test]
fn bundled_ccb_preserves_payment_evidence_across_share_picker_restore_and_undo()
-> Result<(), String> {
    use naviwealth_app::infrastructure::backup::{bundle::Bundle, format as backup};
    let source = tempfile::tempdir().unwrap();
    let network = Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    let (mut app, _) = start_in(Some(source.path()), Vec::new(), Some(network.clone()));
    app.wait_for("id:native-today-overview")?;
    app.press_ready("label:Records")?;
    app.wait_for("id:native-records-overview")?;
    let db = rusqlite::Connection::open(database_in(source.path())).unwrap();
    let incoming = source.path().join("naviwealth-incoming");
    std::fs::create_dir_all(&incoming).unwrap();
    let shared_file = incoming.join("ccb-share.csv");
    std::fs::write(&shared_file, CSV).unwrap();
    app.send_host_event(
        "share.received",
        json!({"files":[{"path":shared_file,"name":"shared-ccb.csv","mime":"text/csv"}]}),
    )?;
    let provenance = "text:CCB debit card statement";
    app.wait_for(provenance)?;
    app.wait_for("id:import-summary >> text:Pending review: 5")?;
    app.wait_for("id:import-summary >> text:Choose payment account")?;
    app.press_ready("label:Map 建设银行储蓄卡(0457)")?;
    app.wait_for("task-sheet >> label:Account type, Bank account")?;
    app.type_ready("task-sheet >> label:Account name", "CCB checking")?;
    app.press_ready("task-sheet >> text:Use account")?;
    app.wait_for("id:import-summary >> text:Selected 5")?;
    app.wait_for("id:import-summary >> text:Spending ¥806.40")?;
    app.wait_for("id:import-summary >> text:Income ¥12,003.12")?;
    let draft = store::active(&db).unwrap().unwrap();
    let report = draft.report();
    assert_eq!(report.provider.key(), "ccb");
    assert!(matches!(report.provider, Provider::Extension(_)));
    assert!(
        serde_json::to_value(&draft).unwrap().get("text").is_none(),
        "the raw file is not retained by extension imports"
    );
    assert_eq!(report.candidates, 6);
    let account = Account::parse("资产:CCB checking").unwrap();
    assert!(!repository::accounts(&db).unwrap().contains(&account));
    assert!(repository::transactions(&db).unwrap().is_empty());
    drop(app);
    let schema = db
        .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
        .unwrap();
    let database = navi_storage::snapshot(&db, &source.path().join("backup.sqlite")).unwrap();
    let passphrase = "statement import restore";
    let sealed = backup::seal(
        &Bundle {
            database,
            photos: vec![],
        },
        passphrase,
        schema,
        42,
    )
    .unwrap();
    drop(db);
    let target = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(target.path()), Vec::new(), Some(network.clone()));
    app.press_ready("label:Settings")?;
    app.wait_for("text:6/6 running")?;
    app.press_ready("label:/^Backup & restore, /")?;
    pick(&mut app, "statement.nwbk", &sealed);
    app.press_ready("Restore from file…")?;
    app.wait_for("label:Restore passphrase")?;
    app.type_ready("label:Restore passphrase", passphrase)?;
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    app.wait_for_within("text:/^Backup restored/", Duration::from_secs(30))?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    enter(&mut app)?;
    app.wait_for(provenance)?;
    app.wait_for("id:import-summary >> text:Selected 5")?;
    let db = rusqlite::Connection::open(database_in(target.path())).unwrap();
    assert_eq!(store::active(&db).unwrap().unwrap(), draft);
    app.press_ready("id:import-summary >> text:Import 5")?;
    app.wait_for("task-sheet >> text:Import 5?")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("5 records saved")?;
    let entries = repository::transactions(&db).unwrap();
    assert_eq!(entries.len(), 5);
    assert_eq!(
        entries.iter().map(|t| t.amount_in(&account)).sum::<i64>(),
        1119672
    );
    assert_eq!(
        entries
            .iter()
            .find(|t| t.id == "ccb:b2")
            .unwrap()
            .amount_in(&defaults::expense("居住")),
        32000
    );
    assert_eq!(
        repository::account_purposes(&db).unwrap().get(&account),
        Some(&AccountPurpose::Bank)
    );
    let rules = repository::rules(&db).unwrap();
    assert_eq!(rules.methods["ccb"]["建设银行储蓄卡(0457)"], account);
    app.press_ready("Undo import")?;
    app.wait_for("label:Records")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(repository::rules(&db).unwrap(), rules);
    enter(&mut app)?;
    app.press_ready("id:choose-reader")?;
    pick(&mut app, "ccb-statement.csv", CSV);
    app.press_ready("label:Choose CCB debit card statement")?;
    app.wait_for("id:import-summary >> text:Selected 5")?;
    let merged = store::active(&db).unwrap().unwrap().report();
    assert_eq!(merged, report);
    assert_eq!(report.rows[1].reference.as_deref(), Some("b2"));
    assert!(report.rows[1].has_time);
    assert_eq!(
        report.rows[1].payment_method.as_deref(),
        Some("建设银行储蓄卡(0457)")
    );
    assert!(
        matches!(&merged.provider, Provider::Extension(parser) if parser.id()=="statement-importers")
    );
    app.press_ready("id:import-summary >> text:Import 5")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("5 records saved")?;
    app.press_ready("Done")?;
    app.press_records_utility("statement-import")?;
    pick(&mut app, "ccb-statement.csv", CSV);
    app.press_ready("Choose statement file")?;
    app.wait_for("id:import-summary >> text:No new transactions")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 5);
    assert!(
        network.requests().is_empty(),
        "statement import never forwards file, draft or rows to a model"
    );
    Ok(())
}
