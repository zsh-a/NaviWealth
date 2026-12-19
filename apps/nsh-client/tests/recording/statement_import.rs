//! File picker, durable review, confirmation and repeat imports.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountPurpose},
    import::{Rules, store},
    repository,
};
fn pick(app: &mut Headless, name: &str, text: &str) {
    let name = name.to_owned();
    let bytes = text.as_bytes().to_vec();
    app.on_pick(move |request| {
        assert!(matches!(request, nsh_core::picker::Pick::Files(_)));
        vec![PickedFile::new(
            name.clone(),
            "text/csv",
            ImageData::new(bytes.clone()),
        )]
    });
}
fn text() -> String {
    format!(
        "支付宝交易记录明细\n交易时间,交易分类,交易对方,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号\n{} 12:00:00,餐饮美食,Statement lunch,午餐,支出,31.50,余额,交易成功,id-one,order-one\n",
        today()
    )
}
fn enter(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Records")?;
    app.press_records_utility("statement-import")?;
    Ok(())
}
#[test]
fn reconciliation_excludes_matches_and_conflicts_and_saves_only_confirmed_links_and_rules()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let first = text()
        + &format!(
            "{} 13:00:00,餐饮美食,Statement lunch,咖啡,支出,18.00,余额,交易成功,id-two,order-two\n",
            today()
        );
    pick(&mut app, "first.csv", &first);
    enter(&mut app)?;
    app.press_ready("Choose statement file")?;
    app.press_ready("id:import-summary >> text:Choose payment account")?;
    app.type_ready("task-sheet >> label:Account name", "Import wallet")?;
    app.press_ready("task-sheet >> text:Use account")?;
    app.press_ready("id:import-summary >> text:Import 2")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("2 records saved")?;
    app.press_ready("Done")?;

    let second = first.replace("31.50", "30.50")
        + &format!(
            "{} 14:00:00,其他,Statement lunch,面包,支出,15.00,余额,交易成功,id-three,order-three\n{} 15:00:00,退款,Statement lunch,咖啡,收入,10.00,余额,退款成功,id-four,order-four\n",
            today(),
            today()
        );
    pick(&mut app, "second.csv", &second);
    enter(&mut app)?;
    app.press_ready("Choose statement file")?;
    app.wait_for("text:Unmatched 3")?;
    assert!(!app.shows("id:import-row-1"));
    assert!(
        !app.screen()
            .enabled("id:import-row-0 >> label:Select Statement lunch")?
    );
    app.press_ready("id:import-row-0 >> label:Review Statement lunch")?;
    app.wait_for("task-sheet >> text:Existing record")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.press_ready("id:import-row-3 >> label:Review Statement lunch")?;
    app.press_ready("task-sheet >> text:/18.00.*Dining/")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.press_ready("id:import-row-2 >> label:Review Statement lunch")?;
    app.press_ready("task-sheet >> text:Apply and remember category")?;
    app.press_ready("task-sheet >> label:Close")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(repository::rules(&db).unwrap().payees.is_empty());
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    app.press_ready("id:import-summary >> text:Import 2")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("2 records saved")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 4);
    assert_eq!(
        navi_finance::import::refunds::returned(&db).unwrap()["alipay:id-two"],
        1000
    );
    assert_eq!(
        repository::rules(&db).unwrap().payees["Statement lunch"],
        Account::parse("支出:餐饮").unwrap()
    );
    Ok(())
}

#[test]
fn saved_reconciliation_survives_restart_and_does_not_count_file_as_capture() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    pick(&mut app, "complete.csv", &text());
    enter(&mut app)?;
    app.press_ready("Choose statement file")?;
    app.press_ready("id:import-summary >> text:Choose payment account")?;
    app.type_ready("task-sheet >> label:Account name", "History wallet")?;
    app.press_ready("task-sheet >> text:Use account")?;
    app.press_ready("text:/^Matched .*Compare$/")?;
    app.press_ready("text:/Full export: check ledger/")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(
        navi_finance::import::audit::history::recent(&db, 1, None, 0)
            .unwrap()
            .is_empty()
    );
    app.press_ready("text:Save reconciliation")?;
    app.wait_for("text:/Saved in Auto-capture receipts/")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    app.press_ready("id:import-summary >> text:Import 1")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("1 record saved")?;
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "Auto-capture receipts")?;
    app.press_ready("text:Auto-capture receipts")?;
    app.press_ready("text:Alipay · History wallet")?;
    app.wait_for("text:Captured purchases 0/1 · No differences")?;
    app.wait_for("text:/Matched when checked 0.1/")?;
    app.wait_for("text:/Ledger changed since this check/")?;
    app.press_ready("text:Purchases without capture evidence · 1")?;
    app.press_ready("text:/No capture evidence · View record/")?;
    app.wait_for("text:Statement lunch")?;
    Ok(())
}

#[test]
fn picker_review_resumes_and_confirmation_remembers_mapping_only_once() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let network = Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(network.clone()));
    pick(&mut app, "alipay.csv", &text());
    enter(&mut app)?;
    app.wait_for("Choose statement file")?;
    app.press_ready("Choose statement file")?;
    app.wait_for("text:/^alipay.csv · /")?;
    assert!(!app.shows("text:Import 0"));
    app.wait_for("id:import-row-0")?;
    assert!(!app.shows("id:import-row-0 >> text:Choose account"));
    app.press_ready("id:import-summary >> text:Choose payment account")?;
    // Balance is a wallet by default; the saved purpose remains explicit in the draft.
    app.wait_for("task-sheet >> label:Account type, Digital wallet")?;
    app.type_ready("label:Account name", "Import wallet")?;
    app.press_ready("Use account")?;
    app.wait_for("Import 1")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(repository::rules(&db).unwrap(), Rules::default());
    let wallet = Account::parse("资产:Import wallet").unwrap();
    assert!(!repository::accounts(&db).unwrap().contains(&wallet));
    assert_eq!(
        store::active(&db)
            .unwrap()
            .unwrap()
            .pending_purposes
            .get(&wallet),
        Some(&AccountPurpose::Wallet)
    );
    drop(db);
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(network.clone()));
    enter(&mut app)?;
    app.wait_for("text:/^alipay.csv · /")?;
    app.press_ready("id:import-summary >> text:Import 1")?;
    app.wait_for("task-sheet >> text:Import 1?")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(repository::rules(&db).unwrap(), Rules::default());
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("1 record saved")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    assert!(store::active(&db).unwrap().is_none());
    assert_eq!(
        repository::rules(&db).unwrap().methods["alipay"]["余额"],
        wallet
    );
    assert_eq!(
        repository::account_purposes(&db).unwrap().get(&wallet),
        Some(&AccountPurpose::Wallet)
    );
    app.press_ready("Done")?;
    pick(&mut app, "alipay.csv", &text());
    app.press_records_utility("statement-import")?;
    app.wait_for("Choose statement file")?;
    app.press_ready("Choose statement file")?;
    app.wait_for("text:/Already imported/")?;
    app.wait_for("id:import-summary >> text:No new transactions")?;
    assert!(
        !app.screen()
            .enabled("id:import-summary >> text:No new transactions")?
    );
    assert!(
        !app.screen()
            .enabled("id:import-row-0 >> label:Select Statement lunch")?
    );
    assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    assert!(network.requests().is_empty());
    Ok(())
}
#[test]
fn pdf_and_cancelled_picker_never_make_financial_drafts() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    enter(&mut app)?;
    app.on_pick(|_| Vec::new());
    app.wait_for("Choose statement file")?;
    app.press_ready("Choose statement file")?;
    app.wait_for("Choose statement file")?;
    pick(&mut app, "card.pdf", "%PDF-1.7");
    app.wait_for("Choose statement file")?;
    app.press_ready("Choose statement file")?;
    app.wait_for("text:/^Cannot read this statement/")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(store::active(&db).unwrap().is_none());
    assert!(repository::transactions(&db).unwrap().is_empty());
    Ok(())
}

#[test]
fn review_filters_keep_original_row_selection_and_do_not_preselect_possible_duplicates()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    pick(&mut app, "first.csv", &text());
    enter(&mut app)?;
    app.wait_for("Choose statement file")?;
    app.press_ready("Choose statement file")?;
    app.wait_for("text:/^first.csv · /")?;
    app.press_ready("label:Map 余额")?;
    app.press_ready("task-sheet >> label:Account type, Digital wallet")?;
    app.press_ready("task-sheet >> label:Bank account")?;
    app.type_ready("task-sheet >> label:Account name", "Import bank")?;
    app.press_ready("task-sheet >> text:Use account")?;
    app.press_ready("id:import-summary >> text:Import 1")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("1 record saved")?;
    app.press_ready("Done")?;

    let second = text().replace("id-one,order-one", "id-other,order-other")
        + &format!(
            "{} 13:00:00,餐饮美食,Second lunch,午餐,支出,18.00,余额,交易成功,id-two,order-two\n{} 14:00:00,餐饮美食,Unmapped lunch,午餐,支出,20.00,另一张卡,交易成功,id-three,order-three\n",
            today(),
            today()
        );
    pick(&mut app, "second.csv", &second);
    enter(&mut app)?;
    app.wait_for("Choose statement file")?;
    app.press_ready("Choose statement file")?;
    app.wait_for("text:/^second.csv · /")?;
    app.wait_for("Import 1")?;
    app.press_ready("text:Duplicates 1")?;
    app.wait_for("id:import-row-0")?;
    assert!(!app.shows("id:import-row-1"));
    assert!(!app.shows("id:import-row-2"));
    let duplicate = "id:import-row-0 >> label:Select Statement lunch";
    assert_eq!(
        app.screen().accessibility_state(duplicate)?.checked,
        Some(nsh_core::Checked::False)
    );
    app.press_ready(duplicate)?;
    app.wait_for("task-sheet >> text:Existing records")?;
    app.wait_for("task-sheet >> text:Statement lunch")?;
    // Opening the match evidence does not select the possible duplicate.
    app.wait_for("id:import-summary >> text:Selected 1")?;
    app.press_ready("task-sheet >> text:Import anyway")?;
    app.wait_for("id:import-summary >> text:Import 2")?;
    app.press_ready("text:Pending 1")?;
    app.wait_for("id:import-row-2")?;
    assert!(!app.shows("id:import-row-0"));
    app.press_ready("text:All 3")?;
    assert_eq!(
        app.screen().accessibility_state(duplicate)?.checked,
        Some(nsh_core::Checked::True)
    );
    app.press_ready(duplicate)?;
    app.wait_for("id:import-summary >> text:Import 1")?;
    app.press_ready("text:Pending 1")?;
    app.press_ready("id:import-summary >> text:Import 1")?;
    app.wait_for("task-sheet >> text:Includes 1 selected records outside this filter.")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("1 record saved")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let saved = repository::transactions(&db).unwrap();
    assert_eq!(saved.len(), 2);
    assert!(saved.iter().any(|t| t.id == "alipay:id-two"));
    assert!(
        !saved
            .iter()
            .any(|t| t.id == "alipay:id-other" || t.id == "alipay:id-three")
    );
    Ok(())
}

#[test]
fn explicit_canonical_readers_keep_provider_identity_and_reject_a_wrong_reader()
-> Result<(), String> {
    use navi_finance::statement::Provider;
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    enter(&mut app)?;
    app.press_ready("id:choose-reader")?;
    for reader in [
        "Choose Alipay statement",
        "Choose WeChat Pay statement",
        "Choose CMB credit card statement",
    ] {
        app.wait_for(&format!("label:{reader}"))?;
    }
    pick(&mut app, "alipay.csv", &text());
    app.press_ready("label:Choose CMB credit card statement")?;
    app.wait_for("text:/^This file does not match the chosen statement reader/")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(store::active(&db).unwrap().is_none());
    app.press_ready("label:Choose Alipay statement")?;
    app.wait_for("text:/^alipay.csv · /")?;
    let draft = store::active(&db).unwrap().unwrap();
    let report = draft.report();
    assert_eq!(report.provider.key(), "alipay");
    assert!(matches!(&report.provider, Provider::Extension(parser)
        if parser.id() == "statement-importers"
        && parser.source == Some(navi_finance::statement::CanonicalSource::Alipay)));
    assert!(
        serde_json::to_value(&draft).unwrap().get("text").is_none(),
        "draft keeps the validated report, not the file"
    );
    assert!(repository::transactions(&db).unwrap().is_empty());
    Ok(())
}

#[test]
fn signed_canonical_reports_preserve_native_corpus_rows_and_issues() -> Result<(), String> {
    use navi_finance::statement::Provider;
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../extensions/statement-importers/tests/review-corpus.json"
    ))
    .unwrap();
    let fixtures = [
        (
            "alipay_representative.csv",
            include_str!(
                "../../../../extensions/statement-importers/tests/fixtures/alipay_representative.csv"
            ),
        ),
        (
            "wechat_pay_representative.csv",
            include_str!(
                "../../../../extensions/statement-importers/tests/fixtures/wechat_pay_representative.csv"
            ),
        ),
        (
            "cmb_credit_card_representative.txt",
            include_str!(
                "../../../../extensions/statement-importers/tests/fixtures/cmb_credit_card_representative.txt"
            ),
        ),
    ];
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (name, text) in fixtures {
        let expected = &expected[format!("extensions/statement-importers/tests/fixtures/{name}")];
        pick(&mut app, name, text);
        enter(&mut app)?;
        app.press_ready("Choose statement file")?;
        app.wait_for(&format!("text:/^{name} · /"))?;
        let draft = store::active(&db).unwrap().unwrap();
        let report = draft.report();
        assert_eq!(report.provider.key(), expected["source"].as_str().unwrap());
        assert!(
            matches!(&report.provider, Provider::Extension(parser) if parser.id() == "statement-importers")
        );
        let rows = report.rows.iter().map(|row| {
            let kind = match row.kind {
                navi_finance::statement::Kind::Expense => "expense",
                navi_finance::statement::Kind::Income => "income",
                navi_finance::statement::Kind::Refund => "refund",
                navi_finance::statement::Kind::TransferIn => "transfer-in",
                navi_finance::statement::Kind::TransferOut => "transfer-out",
                navi_finance::statement::Kind::NeedsDirection => "needs-direction",
            };
            let mut raw = serde_json::json!({"line":row.line, "date":if row.has_time { row.at.to_string() } else { row.at.date().to_string() }, "kind":kind, "amount_minor":row.amount.to_string(), "currency":row.currency,"description":row.description,"payee":row.payee,"item":row.item,"provider_type":row.provider_type,"payment_method":row.payment_method,"category_hint":row.category_hint,"reference":row.reference});
            raw.as_object_mut().unwrap().retain(|_, value| !value.is_null());
            raw
        }).collect::<Vec<_>>();
        assert_eq!(
            serde_json::to_value(rows).unwrap(),
            expected["rows"],
            "{name}"
        );
        assert_eq!(
            serde_json::to_value(&report.issues).unwrap(),
            expected["issues"],
            "{name}"
        );
        assert_eq!(
            report.candidates as u64,
            expected["candidate_count"].as_u64().unwrap(),
            "{name}"
        );
        app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Discard".into()));
        app.press_ready("id:import-summary >> text:Discard")?;
        app.wait_for("label:Records")?;
        assert!(store::active(&db).unwrap().is_none());
    }
    Ok(())
}

#[test]
fn persisted_external_report_remains_reviewable_without_its_parser() -> Result<(), String> {
    use navi_finance::statement::{ExtensionProvider, Kind, Provider, Report, Row};
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    // An already validated report from a prior installation: no script, raw
    // file or grant for the removed parser is needed to resume it.
    let provider = Provider::Extension(
        ExtensionProvider::new("payroll", "Payroll reader".into(), "1.0.0".into()).unwrap(),
    );
    let report = Report {
        provider: provider.clone(),
        candidates: 1,
        issues: Vec::new(),
        rows: vec![Row {
            line: Some(2),
            at: "2026-12-01T09:00:00".parse().unwrap(),
            has_time: true,
            description: "工资".into(),
            payee: Some("工资".into()),
            item: None,
            provider_type: None,
            payment_method: Some("Payroll account".into()),
            amount: 1200000,
            currency: "CNY".into(),
            kind: Kind::Income,
            category_hint: Some("salary".into()),
            reference: Some("b1".into()),
        }],
    };
    let own = Account::parse("资产:Payroll checking").unwrap();
    let mut rules = Rules::default();
    rules.remember_method(provider, "Payroll account", own.clone());
    repository::save_rules(&db, &rules).unwrap();
    let mut prepared = store::read_parsed("payroll.csv", report, rules, Vec::new()).unwrap();
    store::keep_prepared(&db, &mut prepared).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    enter(&mut app)?;
    app.wait_for("text:Parsed locally by extension Payroll reader · 1.0.0")?;
    app.wait_for("id:import-summary >> text:Income ¥12,000.00")?;
    app.press_ready("id:import-summary >> text:Import 1")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("1 record saved")?;
    let entries = repository::transactions(&db).unwrap();
    assert_eq!(entries[0].id, "ext:payroll:b1");
    assert_eq!(entries[0].amount_in(&own), 1200000);
    app.press_ready("Undo import")?;
    app.wait_for("label:Records")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    Ok(())
}
