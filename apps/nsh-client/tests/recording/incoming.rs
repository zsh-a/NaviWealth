//! Content shared from other apps through the Android host: images and
//! text become an unsent conversation message, a statement
//! file opens its review, anything else is declined, and nothing outside the
//! share folder is read.
use crate::common;

use common::*;

/// A copy in the host's share folder under `dir`.
fn copy(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let folder = dir.join("naviwealth-incoming");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn share(text: &str, files: Vec<(&Path, &str, &str)>) -> (tempfile::TempDir, Headless) {
    let dir = tempfile::tempdir().unwrap();
    let app = share_in(dir.path(), text, files);
    (dir, app)
}

/// Starts the app keeping its data under `dir`, with one share queued.
fn share_in(dir: &Path, text: &str, files: Vec<(&Path, &str, &str)>) -> Headless {
    deliver(dir, text, files, false)
}

fn deliver(dir: &Path, text: &str, files: Vec<(&Path, &str, &str)>, opening: bool) -> Headless {
    let files: Vec<_> = files
        .into_iter()
        .map(|(path, name, mime)| json!({"path": path, "name": name, "mime": mime}))
        .collect();
    naviwealth_app::disable_live_market_data();
    naviwealth_app::use_host_model_transport();
    let network = Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    let mut config = mixed_config();
    config.data_dir = Some(dir.to_owned());
    config.storage = Some(MemoryStorage::new(account(true)));
    config.network = Some(network.clone());
    config
        .host
        .send(
            "share.received",
            json!({"text": text, "files": files, "opening": opening}),
        )
        .unwrap();
    let app = Headless::start(config).unwrap();
    assert!(
        network.requests().is_empty(),
        "nothing is sent before the owner does"
    );
    app
}

fn eventually_gone(path: &Path) {
    for _ in 0..100 {
        if !path.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{} was not removed", path.display());
}

#[test]
fn shared_images_and_text_open_an_unsent_conversation() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let first = copy(source.path(), "a1.png", &photo());
    let second = copy(source.path(), "a2.png", &photo());
    let (dir, mut app) = share(
        "  Lunch receipt  ",
        vec![
            (&first, "IMG_1.png", "image/png"),
            (&second, "IMG_2.png", "image/png"),
        ],
    );
    app.wait_for("label:Message")?;
    app.wait_for("label:Remove photo")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Lunch receipt")
    );
    for hidden in [
        "Review before saving",
        "Confirm and save",
        "Editing selected record",
    ] {
        assert!(
            !app.shows(hidden),
            "unsent share has no review control: {hidden}"
        );
    }
    assert_eq!(
        app.screen().count("label:Remove photo")?,
        2,
        "both images are staged, not sent"
    );
    eventually_gone(&first);
    eventually_gone(&second);
    // Back and reopening preserve unsent text/photos in the same conversation.
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Lunch receipt")
    );
    assert_eq!(app.screen().count("label:Remove photo")?, 2);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let session = common::provider::assistant_records(&db).remove(0);
    assert!(
        session["messages"]
            .as_array()
            .unwrap()
            .iter()
            .all(|message| message["role"] != "user"),
        "sharing does not submit a user turn"
    );
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn explicitly_shared_payment_receipt_queues_local_review_without_writing_ledger()
-> Result<(), String> {
    let text = format!(
        "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:10:03\n实付金额：¥38.50\n交易单号：receipt-001\n交易对方：示例餐厅\n支付方式：零钱",
        today()
    );
    let (dir, mut app) = share(&text, vec![]);
    app.wait_for("text:Receipt received. Not saved yet.")?;
    app.wait_for("id:extension-action-review-receipts")?;
    app.send_host_event("share.received", json!({"text":text,"files":[]}))?;
    app.wait_for("text:Duplicate receipt. Nothing added.")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(navi_finance::import::receipts::count(&db).unwrap(), 1);
    assert!(navi_finance::import::store::active(&db).unwrap().is_none());
    app.press_ready("label:Records")?;
    app.wait_for("text:Choose payment account")?;
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("task-sheet >> label:Account name")?;
    let mut draft = navi_finance::import::store::active(&db).unwrap().unwrap();
    let report = draft.report();
    assert_eq!(report.provider.key(), "wechat");
    assert_eq!(report.rows.len(), 1);
    assert_eq!(report.rows[0].amount, -3850);
    assert_eq!(report.rows[0].reference.as_deref(), Some("receipt-001"));
    assert!(draft.receipt_batch);
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    // The official file uses the same provider/reference identity. A receipt
    // confirmed first must not become a second purchase on later import.
    use navi_finance::{account::Account, import};
    draft.rules.remember_method(
        report.provider.clone(),
        "零钱",
        Account::parse("资产:零钱").unwrap(),
    );
    let entry = draft.review()[0].transaction.clone().unwrap();
    let mut official = (*draft.report()).clone();
    official.rows[0].line = Some(3);
    official.rows[0].description = "示例餐厅 · 午餐 · 商户消费 · 零钱".into();
    official.rows[0].item = Some("Lunch".into());
    assert_eq!(
        import::prepare(&official, &draft.rules, &[entry])[0].status,
        import::Status::Duplicate
    );
    Ok(())
}

#[test]
fn ambiguous_shared_payment_receipt_remains_unsent_text() -> Result<(), String> {
    let text = "支付宝\n实付金额：¥38.50\n实付金额：¥12.00";
    let (dir, mut app) = share(text, vec![]);
    app.wait_for("label:Message")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some(text));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(navi_finance::import::store::active(&db).unwrap().is_none());
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    Ok(())
}

#[test]
fn explicitly_shared_image_with_complete_local_ocr_queues_receipt() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let file = copy(
        source.path(),
        "ocr-receipt.png",
        include_bytes!("../../../../crates/navi-ocr/tests/fixtures/receipt-wechat.png"),
    );
    let (dir, mut app) = share("", vec![]);
    app.send_host_event(
        "share.received",
        json!({
            "files": [{"path": file, "name": "receipt.png", "mime": "image/png"}],
        }),
    )?;
    // Real inference runs on a blocking worker; debug CI builds are slower
    // than the size-optimized Android release.
    app.wait_for_within(
        "id:extension-action-review-receipts",
        Duration::from_secs(30),
    )?;
    eventually_gone(&file);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(navi_finance::import::receipts::count(&db).unwrap(), 1);
    let report = navi_finance::import::receipts::next_batch(&db)
        .unwrap()
        .unwrap();
    assert_eq!(report.rows[0].amount, -3850);
    assert_eq!(report.rows[0].reference.as_deref(), Some("example-001"));
    let source = navi_finance::import::receipts::ocr::pending(&db, &report)
        .unwrap()
        .unwrap();
    assert!(source.check_reference);
    let screenshot = dir.path().join("photos-v1").join(&source.image);
    let expected = image::load_from_memory(include_bytes!(
        "../../../../crates/navi-ocr/tests/fixtures/receipt-wechat.png"
    ))
    .unwrap()
    .to_rgb8();
    let actual = image::open(&screenshot).unwrap().to_rgb8();
    assert!(
        actual == expected,
        "The receipt must be legible without another model call."
    );
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("id:receipt-original")?;
    app.press_ready("label:Enlarge receipt")?;
    app.press_ready("label:Shrink receipt")?;
    app.clear_ready("task-sheet >> label:Amount paid")?;
    app.type_ready("task-sheet >> label:Amount paid", "38.505")?;
    app.press_ready("task-sheet >> text:Finish checking")?;
    app.wait_for("text:Enter a positive amount with at most two decimals.")?;
    app.clear_ready("task-sheet >> label:Amount paid")?;
    app.type_ready("task-sheet >> label:Amount paid", "38.80")?;
    app.clear_ready("task-sheet >> label:Transaction reference")?;
    app.type_ready("task-sheet >> label:Transaction reference", "Example-001")?;
    app.press_ready("task-sheet >> text:Finish checking")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:View and correct receipt")?;
    let corrected = navi_finance::import::store::active(&db).unwrap().unwrap();
    assert_eq!(corrected.parsed.rows[0].amount, -3880);
    assert_eq!(
        corrected.parsed.rows[0].reference.as_deref(),
        Some("Example-001")
    );
    assert_eq!(
        navi_finance::import::receipts::ocr::photo_names(&db).unwrap(),
        [source.image]
    );
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    Ok(())
}

#[test]
fn incomplete_local_ocr_keeps_original_image_in_unsent_composer() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let file = copy(
        source.path(),
        "ocr-incomplete.png",
        include_bytes!("../../../../crates/navi-ocr/tests/fixtures/receipt-incomplete.png"),
    );
    let (dir, mut app) = share("", vec![]);
    app.send_host_event(
        "share.received",
        json!({
            "files": [{"path": file, "name": "receipt.png", "mime": "image/png"}],
            // Old host-supplied recognized text cannot override image inference.
            "receipt_text": "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-12-08 12:10:03\n实付金额：¥38.50\n交易单号：not-in-image",
        }),
    )?;
    app.wait_for_within("label:Remove photo", Duration::from_secs(30))?;
    eventually_gone(&file);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(navi_finance::import::receipts::count(&db).unwrap(), 0);
    Ok(())
}

#[test]
fn a_receipt_image_with_a_note_is_not_queued_by_ocr() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let file = copy(
        source.path(),
        "receipt-with-note.png",
        include_bytes!("../../../../crates/navi-ocr/tests/fixtures/receipt-wechat.png"),
    );
    let (dir, mut app) = share(
        "Please check this",
        vec![(&file, "receipt.png", "image/png")],
    );
    app.wait_for("label:Remove photo")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Please check this")
    );
    eventually_gone(&file);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(navi_finance::import::receipts::count(&db).unwrap(), 0);
    Ok(())
}

#[test]
fn a_share_arriving_during_ocr_opens_after_the_receipt() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let file = copy(
        source.path(),
        "receipt-before-note.png",
        include_bytes!("../../../../crates/navi-ocr/tests/fixtures/receipt-wechat.png"),
    );
    let (dir, mut app) = share("", vec![]);
    app.send_host_event(
        "share.received",
        json!({"files": [{"path": file, "name": "receipt.png", "mime": "image/png"}]}),
    )?;
    app.send_host_event("share.received", json!({"text": "Next note"}))?;
    app.wait_for_within("label:Message", Duration::from_secs(30))?;
    assert_eq!(app.screen().input_text("label:Message")?, Some("Next note"));
    eventually_gone(&file);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(navi_finance::import::receipts::count(&db).unwrap(), 1);
    Ok(())
}

#[test]
fn a_shared_statement_opens_its_review_and_other_files_are_declined() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let csv = format!(
        "支付宝交易记录明细\n交易时间,交易分类,交易对方,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号\n{} 12:00:00,餐饮美食,Shared lunch,午餐,支出,31.50,余额,交易成功,id-one,order-one\n",
        today()
    );
    let statement = copy(source.path(), "s1", csv.as_bytes());
    let data = tempfile::tempdir().unwrap();
    let mut app = share_in(
        data.path(),
        "",
        vec![(&statement, "alipay.csv", "text/csv")],
    );
    app.wait_for("text:/^alipay.csv · /")?;
    eventually_gone(&statement);
    drop(app);

    // A review in progress is kept; the second file is declined and removed.
    let second = copy(source.path(), "s2", csv.as_bytes());
    let mut app = share_in(data.path(), "", vec![(&second, "second.csv", "text/csv")]);
    app.wait_for("text:/^Finish or discard the statement in review/")?;
    eventually_gone(&second);
    app.press_ready("label:Records")?;
    app.press_records_utility("statement-import")?;
    app.wait_for("text:/^alipay.csv · /")?;
    assert!(!app.shows("second.csv"));
    drop(app);

    let pdf = copy(source.path(), "p1", b"%PDF-1.7");
    let (_dir, mut app) = share("", vec![(&pdf, "bill.pdf", "application/pdf")]);
    app.wait_for("text:/^Can't open what was shared/")?;
    eventually_gone(&pdf);
    Ok(())
}

#[test]
fn statement_review_selects_exact_rows_confirms_and_undoes_only_the_batch() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountPurpose, defaults},
        import::Rules,
        journal::{self, Entry, Source},
        repository,
        statement::Provider,
    };
    let data = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let db = prepared_db(data.path());
    let wallet = Account::parse("资产:Wallet").unwrap();
    let credit = Account::parse("负债:Credit wallet").unwrap();
    let existing = journal::spend(
        Entry {
            id: "kept-purchase".into(),
            at: "2026-12-05T08:10:00".parse().unwrap(),
            payee: "Kept cafe".into(),
            note: String::new(),
            source: Source::Manual,
        },
        &wallet,
        &defaults::expense("餐饮"),
        3150,
    )
    .unwrap();
    repository::save(&db, &existing).unwrap();
    let mut rules = Rules::default();
    rules.remember_method(Provider::Alipay, "余额", wallet.clone());
    repository::save_rules(&db, &rules).unwrap();
    let file = copy(
        source.path(),
        "s1",
        include_bytes!("../fixtures/statement-review.csv"),
    );
    let mut app = share_in(data.path(), "", vec![(&file, "review.csv", "text/csv")]);
    app.wait_for("text:/^review.csv · /")?;
    app.wait_for("id:import-summary >> text:Selected 2")?;
    app.press_ready("text:Skipped 1")?;
    app.wait_for("Not completed / refunded purchase")?;
    app.press_ready("text:Duplicates 1")?;
    app.press_ready("label:Select Duplicate cafe")?;
    app.wait_for("task-sheet >> text:Same amount within two minutes")?;
    app.wait_for("task-sheet >> text:Link to saved payment")?;
    app.wait_for("task-sheet >> text:Kept cafe")?;
    app.press_ready("task-sheet >> text:Keep unselected")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:import-summary >> text:Selected 2")?;
    app.press_ready("label:Map 花呗")?;
    app.wait_for("task-sheet >> label:Account name")?;
    app.type_ready("task-sheet >> label:Account name", "Credit wallet")?;
    app.press_ready("task-sheet >> text:Use account")?;
    app.wait_for("id:import-summary >> text:Selected 3")?;
    assert_eq!(
        repository::transactions(&db).unwrap(),
        vec![existing.clone()]
    );
    assert!(!repository::accounts(&db).unwrap().contains(&credit));
    app.press_ready("text:All 6")?;
    app.press_ready("label:Review Fresh groceries")?;
    app.press_ready("task-sheet >> text:Remember category for this payee")?;
    app.press_ready("task-sheet >> text:Shopping")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.press_records_utility("statement-import")?;
    app.wait_for("id:import-summary >> text:Selected 3")?;
    app.press_ready("text:Duplicates 1")?;
    app.press_ready("label:Select Duplicate cafe")?;
    app.wait_for("task-sheet >> text:Kept cafe")?;
    app.press_ready("task-sheet >> text:Import anyway")?;
    app.wait_for("id:import-summary >> text:Selected 4")?;
    app.wait_for("id:import-summary >> text:Spending ¥156.80")?;
    app.wait_for("id:import-summary >> text:Income ¥100.00")?;
    app.press_ready("id:import-summary >> text:Import 4")?;
    app.wait_for("task-sheet >> text:Includes 3 selected records outside this filter.")?;
    assert_eq!(
        repository::transactions(&db).unwrap(),
        vec![existing.clone()]
    );
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("4 records saved")?;
    let saved = repository::transactions(&db).unwrap();
    assert_eq!(saved.len(), 5);
    assert_eq!(
        saved
            .iter()
            .find(|t| t.payee == "Fresh groceries")
            .unwrap()
            .amount_in(&defaults::expense("购物")),
        8250
    );
    assert_eq!(
        saved
            .iter()
            .find(|t| t.payee == "Credit lunch")
            .unwrap()
            .amount_in(&credit),
        -4280
    );
    assert_eq!(
        repository::account_purposes(&db).unwrap().get(&credit),
        Some(&AccountPurpose::Credit)
    );
    let kept_rules = repository::rules(&db).unwrap();
    assert_eq!(
        kept_rules.payees.get("Fresh groceries"),
        Some(&defaults::expense("购物"))
    );
    app.press_ready("Undo import")?;
    app.wait_for("label:Records")?;
    assert_eq!(repository::transactions(&db).unwrap(), vec![existing]);
    assert_eq!(repository::rules(&db).unwrap(), kept_rules);
    assert!(repository::accounts(&db).unwrap().contains(&credit));
    Ok(())
}

#[test]
fn credit_statement_uses_settled_values_and_reviews_repayment_as_transfer() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountPurpose, defaults},
        import::Rules,
        repository,
        statement::Provider,
    };
    let data = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let db = prepared_db(data.path());
    let bank = Account::parse("资产:Bank").unwrap();
    let card = Account::parse("负债:Card").unwrap();
    repository::create_account(&db, &bank).unwrap();
    repository::create_account(&db, &card).unwrap();
    repository::set_account_purpose(&db, &card, Some(AccountPurpose::Credit)).unwrap();
    let mut rules = Rules::default();
    rules.remember_method(
        Provider::CmbCreditCard,
        "招商银行信用卡(1234)",
        card.clone(),
    );
    repository::save_rules(&db, &rules).unwrap();
    let file = copy(
        source.path(),
        "s1",
        include_bytes!(
            "../../../../extensions/statement-importers/tests/fixtures/cmb_credit_card_representative.txt"
        ),
    );
    let mut app = share_in(data.path(), "", vec![(&file, "card.txt", "text/plain")]);
    app.wait_for("CMB credit card statement")?;
    app.wait_for("id:import-summary >> text:Selected 5")?;
    app.wait_for("id:import-summary >> text:Spending ¥376.10")?;
    app.press_ready("text:Pending 1")?;
    app.press_ready("label:Review 还款入账")?;
    app.press_ready("task-sheet >> text:Transfer into this account")?;
    app.wait_for("task-sheet >> label:/^Bank, /")?;
    app.press_ready("task-sheet >> label:/^Bank, /")?;
    app.wait_for("task-sheet >> label:Close")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for("id:import-summary >> text:Selected 6")?;
    app.wait_for("id:import-summary >> text:Spending ¥376.10")?;
    app.wait_for("id:import-summary >> text:1 transfers (not income or spending)")?;
    app.press_ready("id:import-summary >> text:Import 6")?;
    app.press_ready("task-sheet >> text:Confirm import")?;
    app.wait_for("6 records saved")?;
    let entries = repository::transactions(&db).unwrap();
    let foreign = entries.iter().find(|t| t.payee == "EXAMPLE STORE").unwrap();
    assert_eq!(foreign.amount_in(&card), -9120);
    assert_eq!(foreign.amount_in(&defaults::other_expense()), 9120);
    let repayment = entries.iter().find(|t| t.payee == "还款入账").unwrap();
    assert_eq!(repayment.amount_in(&card), 100000);
    assert_eq!(repayment.amount_in(&bank), -100000);
    assert_eq!(repayment.postings.len(), 2);
    Ok(())
}

#[test]
fn nothing_outside_the_share_folder_is_read_or_removed() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let outside = source.path().join("private.png");
    std::fs::write(&outside, photo()).unwrap();
    let (_dir, mut app) = share("", vec![(&outside, "private.png", "image/png")]);
    app.wait_for("text:/^Can't open what was shared/")?;
    assert!(outside.exists());
    assert_eq!(app.screen().count("label:Remove photo")?, 0);
    Ok(())
}

#[test]
fn shared_statement_waits_for_an_open_records_date_picker() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let csv = format!(
        "支付宝交易记录明细\n交易时间,交易分类,交易对方,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号\n{} 12:00:00,餐饮美食,Shared lunch,午餐,支出,31.50,余额,交易成功,id-one,order-one\n",
        today()
    );
    let statement = copy(source.path(), "waiting-statement", csv.as_bytes());
    naviwealth_app::disable_live_market_data();
    naviwealth_app::use_host_model_transport();
    let mut config = mixed_config();
    config.data_dir = Some(dir.path().to_owned());
    config.storage = Some(MemoryStorage::new(account(true)));
    config.network = Some(Arc::new(StubNetwork::new(
        Vec::<(String, StubResponse)>::new(),
    )));
    let mut app = Headless::start(config).map_err(|error| error.to_string())?;
    app.press_ready("label:Records")?;
    app.press_ready("id:extension-action-open-calendar")?;
    app.wait_for("task-sheet")?;
    app.send_host_event(
        "share.received",
        json!({"text":"","files":[{"path":statement,"name":"waiting.csv","mime":"text/csv"}]}),
    )?;
    // While the modal is open, the share is deliberately not rendered.
    // A screen-based wait only rechecks on mount batches and can time out
    // despite the file having been consumed and the draft saved. Advance
    // the app in bounded steps and observe the actual durable import draft.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let deadline = std::time::Instant::now() + GONE;
    let draft = loop {
        if let Some(draft) = navi_finance::import::store::active(&db).unwrap() {
            break draft;
        }
        if std::time::Instant::now() >= deadline {
            return Err("shared statement review was not staged".into());
        }
        app.wait(Duration::from_millis(50))?;
    };
    assert_eq!(draft.name, "waiting.csv");
    assert!(!statement.exists(), "the staged share copy was consumed");
    assert!(app.screen().matches("id:task-sheet")?);
    assert!(!app.screen().matches("text:/^waiting.csv · /")?);
    app.press_ready("task-header >> label:Close")?;
    app.wait_for("text:/^waiting.csv · /")?;
    assert!(!app.screen().matches("id:task-sheet")?);
    Ok(())
}

#[test]
fn remember_current_category_during_receipt_review_only_takes_effect_on_confirmation()
-> Result<(), String> {
    use navi_finance::{
        account::Account,
        import::{Rules, store},
        repository,
        statement::Provider,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let mut rules = Rules::default();
    rules.remember_method(
        Provider::WechatPay,
        "零钱",
        Account::parse("资产:Wallet").unwrap(),
    );
    repository::save_rules(&db, &rules).unwrap();
    db.execute("INSERT INTO device_auto_record VALUES(1)", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), account(true), None);
    let text = format!(
        "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:34:15\n实付金额：¥12.50\n交易单号：teach\n交易对方：Cafe\n支付方式：零钱",
        today()
    );
    app.send_host_event("share.received", json!({"text":text,"files":[]}))?;
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("task-sheet >> text:Cafe")?;
    app.press_ready("task-sheet >> text:Shopping")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("text:Remember category for this payee")?;
    let chosen = store::active(&db).unwrap().unwrap().rules.payees["Cafe"].clone();
    assert_eq!(chosen, navi_finance::account::defaults::expense("购物"));
    assert_eq!(repository::rules(&db).unwrap(), rules);
    app.press_ready("id:import-summary >> text:Confirm payment")?;
    app.wait_until("confirmed merchant", GONE, |_| {
        repository::rules(&db).unwrap().payees.get("Cafe") == Some(&chosen)
    })?;
    Ok(())
}

fn write_receipt(path: &Path, text: String) {
    std::fs::write(
        path,
        format!("NAVI-TRACE/1 33333333333333333333333333333333\n{text}"),
    )
    .unwrap();
}

#[test]
fn recent_capture_opens_the_selected_receipt_instead_of_the_first_provider() -> Result<(), String> {
    use navi_finance::import::{receipts, store};
    const TRACE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let spool = dir.path().join("naviwealth-auto-receipts-v1");
    std::fs::create_dir_all(&spool).unwrap();
    let mut config = mixed_config();
    config.data_dir = Some(dir.path().to_owned());
    config.host.handle("accessibility.status", |call| {
        call.resolve(json!({"available":true}))
    });
    config.host.handle("diagnostics.query",|call|call.resolve(json!({"dropped":0,"events":[{
        "schema_version":1,"ts_ms":1_798_000_000_000i64,"session_id":TRACE,"runtime":"rust","level":"INFO",
        "module":"payment.ingest","event":"queue.inserted","outcome":"success","trace_id":TRACE,"source":"wechat"
    }]})));
    let mut app = Headless::start(config).unwrap();
    let first = spool.join("alipay.txt");
    write_receipt(
        &first,
        format!(
            "支付宝\n交易类型：商户消费\n交易状态：支付成功\n通知时间：{} 12:34:56\n实付金额：¥18.50\n交易订单号：notice-0123456789abcdef0123456789abcdef\n交易对方：First",
            today()
        ),
    );
    app.send_host_event("accessibility.receipts", json!({"files":[{"path":first}]}))?;
    app.wait_until("first provider", GONE, |_| {
        receipts::count(&db).unwrap() == 1
    })?;
    let second = spool.join("wechat.txt");
    std::fs::write(&second,format!("NAVI-TRACE/1 {TRACE}\n微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:34:15\n实付金额：¥12.50\n交易单号：chosen\n交易对方：Cafe\n支付方式：零钱",today())).unwrap();
    app.send_host_event("accessibility.receipts", json!({"files":[{"path":second}]}))?;
    app.wait_until("second provider", GONE, |_| {
        receipts::count(&db).unwrap() == 2
    })?;
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "Auto-capture receipts")?;
    app.press_ready("text:Auto-capture receipts")?;
    app.wait_for("text:Recent receipt results")?;
    let stats = "label:Recording statistics, Last 30 days";
    app.wait_for(stats)?;
    assert!(!app.shows("text:/^Last 30 days · Auto-posted/"));
    app.press_ready(stats)?;
    app.wait_for("text:/^Last 30 days · Auto-posted/")?;
    app.press_ready(stats)?;
    app.wait_for_gone("text:/^Last 30 days · Auto-posted/", GONE)?;
    app.press_ready("text:/WeChat.*Review/")?;
    app.wait_for("task-sheet >> text:Cafe")?;
    let draft = store::active(&db).unwrap().unwrap();
    assert_eq!(draft.parsed.provider.key(), "wechat");
    assert_eq!(draft.parsed.rows.len(), 1);
    assert_eq!(receipts::count(&db).unwrap(), 2);
    Ok(())
}

#[test]
fn auto_record_only_new_known_captures_and_undo_to_review() -> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        import::{Rules, receipts},
        repository,
        statement::Provider,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let mut rules = Rules::default();
    rules.remember_method(
        Provider::WechatPay,
        "零钱",
        Account::parse("资产:Wallet").unwrap(),
    );
    rules.remember_payee("Lunch", defaults::expense("餐饮"));
    repository::save_rules(&db, &rules).unwrap();
    let spool = dir.path().join("naviwealth-auto-receipts-v1");
    std::fs::create_dir_all(&spool).unwrap();
    let text = |id: &str, amount: usize, payee: &str| {
        format!(
            "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:34:15\n实付金额：¥{amount}.50\n交易单号：{id}\n交易对方：{payee}\n支付方式：零钱",
            today()
        )
    };
    let file = |id: &str, amount, payee: &str| {
        let path = spool.join(format!("{id}.txt"));
        write_receipt(&path, text(id, amount, payee));
        json!({"path":path})
    };
    let storage = MemoryStorage::new(account(true));
    let start = || {
        let mut config = mixed_config();
        config.data_dir = Some(dir.path().to_owned());
        config.storage = Some(storage.clone());
        config.host.handle("accessibility.status", |call| {
            call.resolve(
                json!({"available":true,"enabled":true,"service_enabled":true,"connected":true}),
            )
        });
        Headless::start(config).unwrap()
    };
    let mut app = start();
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Auto-capture receipts, /")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Cancel".into()));
    app.press_ready("text:Auto-record known payments")?;
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[file("before", 12, "Lunch")]}),
    )?;
    app.wait_until("default review", GONE, |_| {
        receipts::count(&db).unwrap() == 1
    })?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Enable".into()));
    app.press_ready("text:Auto-record known payments")?;
    app.wait_for("text:/^Only confirmed accounts/")?;
    app.wait_for("text:Running")?;
    app.wait_for("text:Review captured receipts")?;
    drop(app);

    let mut app = start();
    app.send_host_event(
        "share.received",
        json!({"text":text("manual", 14, "Lunch"),"files":[]}),
    )?;
    app.wait_for("id:extension-action-review-receipts")?;
    app.wait_until("manual stays pending", GONE, |_| {
        receipts::count(&db).unwrap() == 2
    })?;
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[
            file("manual",14,"Lunch"), file("known",18,"Lunch"), file("unknown",19,"Cafe"),
            file("maybe1",21,"Lunch"),file("maybe2",21,"Lunch")
        ]}),
    )?;
    app.wait_for("text:Auto-recorded ¥18.50 · 3 receipts to review")?;
    let rows = repository::transactions(&db).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "wechat:known");
    assert_eq!(rows[0].own_postings().next().unwrap().amount, -1850);
    assert_eq!(receipts::count(&db).unwrap(), 5);
    app.press_ready("text:Undo")?;
    app.wait_for("text:Receipts returned to pending review")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(receipts::count(&db).unwrap(), 6);
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[file("known",18,"Lunch"),file("again",22,"Lunch")]}),
    )?;
    app.wait_for("text:Auto-recorded ¥22.50")?;
    assert_eq!(repository::transactions(&db).unwrap()[0].id, "wechat:again");
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Auto-capture receipts, /")?;
    app.press_ready("text:Auto-record known payments")?;
    app.wait_for("text:/^Review each payment/")?;
    app.press_ready("text:Undo last auto-record · 1")?;
    app.wait_for("text:Receipts returned to pending review")?;
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[file("disabled",24,"Lunch")]}),
    )?;
    app.wait_for("text:Captured 1 payment receipt for review")?;
    assert_eq!(receipts::count(&db).unwrap(), 8);
    assert!(repository::transactions(&db).unwrap().is_empty());
    Ok(())
}

#[test]
fn accessibility_spooled_receipts_queue_for_review_and_refuse_paths_outside_spool()
-> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let spool = source.path().join("naviwealth-auto-receipts-v1");
    std::fs::create_dir_all(&spool).unwrap();
    let receipt_file = spool.join("a1b2c3d4.txt");
    let receipt_text = format!(
        "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:34:56\n实付金额：¥42.50\n交易单号：auto-wx-result-1796703003-4250\n交易对方：麦当劳\n支付方式：零钱",
        today()
    );
    // The Android host carries an opaque diagnostic trace separately from
    // canonical receipt content; it must not change business parsing.
    std::fs::write(
        &receipt_file,
        format!("NAVI-TRACE/1 1234567890abcdef1234567890abcdef\n{receipt_text}"),
    )
    .unwrap();
    let duplicate = spool.join("variant.txt");
    let later = spool.join("later.txt");
    write_receipt(
        &duplicate,
        receipt_text
            .replace("12:34:56", "12:35:00")
            .replace("1796703003", "1796703007")
            .replace("麦当劳", "Updated merchant"),
    );
    std::fs::write(
        &later,
        format!(
            "NAVI-TRACE/1 22222222222222222222222222222222\n{}",
            receipt_text
                .replace("12:34:56", "12:35:06")
                .replace("1796703003", "1796703013")
        ),
    )
    .unwrap();
    let outside = source.path().join("outside.txt");
    std::fs::write(&outside, &receipt_text).unwrap();

    let (dir, mut app) = share("", vec![]);
    app.wait_for("id:native-today-overview")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER block_queue BEFORE INSERT ON finance_receipt_queue BEGIN SELECT RAISE(ABORT, 'full'); END;").unwrap();
    let malformed = spool.join("malformed.txt");
    std::fs::write(&malformed, "missing header").unwrap();
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[{"path":receipt_file},{"path":malformed}]}),
    )?;
    app.wait_until("invalid envelope discarded", GONE, |_| !malformed.exists())?;
    assert!(
        receipt_file.exists(),
        "failed enqueue must preserve the original"
    );
    assert_eq!(navi_finance::import::receipts::count(&db).unwrap(), 0);
    db.execute_batch("DROP TRIGGER block_queue").unwrap();
    app.send_host_event(
        "accessibility.receipts",
        json!({
            "files": [
                {"path": outside},
                {"path": receipt_file},
            ]
        }),
    )?;
    // A second host delivery may overlap with the first parser invocation.
    app.send_host_event(
        "accessibility.receipts",
        json!({"files": [
            {"path": receipt_file}, {"path": duplicate}, {"path": later},
        ]}),
    )?;
    app.wait_for("id:extension-action-review-receipts")?;
    eventually_gone(&receipt_file);
    assert!(
        outside.exists(),
        "files outside the spool folder are never read or removed"
    );

    app.wait_until("two distinct payment results", GONE, |_| {
        !later.exists() && navi_finance::import::receipts::count(&db).unwrap() >= 2
    })?;
    assert!(!duplicate.exists());
    assert_eq!(navi_finance::import::receipts::count(&db).unwrap(), 2);
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty(),
        "auto-capture never writes ledger entries without explicit confirmation"
    );

    // Tapping a local capture notification opens the pending receipt review.
    app.send_host_event("accessibility.openReceipts", json!({}))?;
    app.wait_for("text:/^Pending receipts · /")?;
    let report = navi_finance::import::store::active(&db)
        .unwrap()
        .unwrap()
        .report();
    assert_eq!(report.rows.len(), 2);
    assert_eq!(
        report.rows[0].reference.as_deref(),
        Some("auto-wx-result-1796703003-4250")
    );
    assert_eq!(
        report.rows[1].reference.as_deref(),
        Some("auto-wx-result-1796703013-4250")
    );
    assert_eq!(
        navi_finance::import::receipts::trace_ids(&db, &report.provider, &report.rows).unwrap(),
        [
            "1234567890abcdef1234567890abcdef",
            "22222222222222222222222222222222"
        ]
    );
    Ok(())
}

fn bank_sms_receipt(reference: &str, amount: &str) -> String {
    format!(
        "银行短信\n银行：招商银行\n卡种：信用卡\n尾号：1234\n交易类型：消费\n交易时间：{} 12:34:00\n实付金额：¥{amount}\n凭证编号：{reference}",
        today()
    )
}

#[test]
fn ambiguous_sms_shows_both_saved_payments_before_mapping_without_offering_a_link()
-> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        import::receipts,
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let own = Account::parse("资产:Wallet").unwrap();
    for (minute, name) in [(33, "Coffee"), (35, "Lunch")] {
        let entry = Entry {
            id: name.into(),
            at: today().0.at(12, minute, 0, 0),
            payee: name.into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &own, &defaults::expense("餐饮"), 3850).unwrap(),
        )
        .unwrap();
    }
    let sms = bank_sms_receipt("sms-00000000000000000000000000000003", "38.50");
    let mut app = share_in(dir.path(), &sms, vec![]);
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("task-sheet >> text:Multiple possible matches")?;
    app.wait_for("task-sheet >> text:Coffee")?;
    app.wait_for("task-sheet >> text:Lunch")?;
    assert!(!app.shows("task-sheet >> text:Link to saved payment"));
    assert_eq!(receipts::count(&db).unwrap(), 1);
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    Ok(())
}

#[test]
fn missing_account_sms_can_link_to_a_saved_payment_without_creating_a_rule() -> Result<(), String> {
    use navi_finance::{
        account::Account,
        import::{Rules, receipts},
        repository,
        statement::Provider,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let wallet = Account::parse("资产:Wallet").unwrap();
    repository::create_account(&db, &wallet).unwrap();
    let mut rules = Rules::default();
    rules.remember_method(Provider::WechatPay, "零钱", wallet);
    repository::save_rules(&db, &rules).unwrap();
    let text = format!(
        "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:34:15\n实付金额：¥38.50\n交易单号：first-payment\n交易对方：Lunch\n支付方式：零钱",
        today()
    );
    let mut app = share_in(dir.path(), &text, vec![]);
    app.press_ready("id:extension-action-review-receipts")?;
    app.press_ready("task-sheet >> text:Dining")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("id:import-summary >> text:Confirm payment")?;
    app.wait_until("payment saved", GONE, |_| {
        repository::transactions(&db).unwrap().len() == 1
    })?;
    app.press_ready("text:Done")?;
    app.wait_for_gone("text:Payment summary", GONE)?;
    let journal = repository::transactions(&db).unwrap();
    let sms = bank_sms_receipt("sms-00000000000000000000000000000003", "38.50");
    app.send_host_event("share.received", json!({"text":sms,"files":[]}))?;
    app.wait_until("late evidence", GONE, |_| {
        receipts::count(&db).unwrap() == 1
    })?;
    app.press_ready("label:Records")?;
    app.wait_for("text:Review possible duplicate")?;
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("task-sheet >> text:Same amount within two minutes")?;
    app.wait_for("task-sheet >> text:Lunch")?;
    app.press_ready("task-sheet >> text:Link to saved payment")?;
    app.wait_for("text:Linked to existing payment. No new expense.")?;
    assert_eq!(receipts::linked(&db, &journal[0].id).unwrap().len(), 1);
    assert_eq!(receipts::count(&db).unwrap(), 0);
    assert_eq!(repository::rules(&db).unwrap(), rules);
    app.press_ready("text:Undo")?;
    app.wait_for("text:Payment link undone")?;
    assert_eq!(receipts::count(&db).unwrap(), 1);
    assert!(receipts::linked(&db, &journal[0].id).unwrap().is_empty());
    assert_eq!(repository::transactions(&db).unwrap(), journal);
    Ok(())
}

#[test]
fn undo_while_reviewing_the_next_channel_restores_only_the_saved_batch() -> Result<(), String> {
    use navi_finance::{
        account::Account,
        import::{Rules, receipts, store},
        repository,
        statement::Provider,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let wallet = Account::parse("资产:Wallet").unwrap();
    repository::create_account(&db, &wallet).unwrap();
    let mut rules = Rules::default();
    rules.remember_method(Provider::WechatPay, "零钱", wallet);
    repository::save_rules(&db, &rules).unwrap();
    let text = format!(
        "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:34:15\n实付金额：¥38.50\n交易单号：first-payment\n交易对方：Lunch\n支付方式：零钱",
        today()
    );
    let mut app = share_in(dir.path(), &text, vec![]);
    app.wait_for("id:extension-action-review-receipts")?;
    let sms = bank_sms_receipt("sms-00000000000000000000000000000003", "38.50");
    app.send_host_event("share.received", json!({"text":sms,"files":[]}))?;
    app.wait_until("two channels", GONE, |_| receipts::count(&db).unwrap() == 2)?;
    app.press_ready("id:extension-action-review-receipts")?;
    app.press_ready("text:Review separately")?;
    app.press_ready("id:import-summary >> text:Confirm payment")?;
    app.wait_for("id:import-summary >> text:Choose payment account")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    app.press_ready("text:Undo")?;
    app.wait_for("text:Receipts returned to pending review")?;
    let draft = store::active(&db).unwrap().unwrap();
    assert_eq!(draft.parsed.provider.key(), "bank-sms");
    assert!(draft.journal.is_empty());
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(receipts::count(&db).unwrap(), 2);
    Ok(())
}

#[test]
fn wechat_notices_need_their_own_complete_rules_or_owner_review() -> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        import::{Rules, receipts, store},
        repository,
        statement::Provider,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let mut rules = Rules::default();
    rules.remember_method(
        Provider::WechatPay,
        "零钱",
        Account::parse("资产:Wallet").unwrap(),
    );
    rules.remember_payee("Tea", defaults::expense("餐饮"));
    repository::save_rules(&db, &rules).unwrap();
    db.execute("INSERT INTO device_auto_record VALUES(1)", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), account(true), None);
    let spool = dir.path().join("naviwealth-auto-receipts-v1");
    std::fs::create_dir_all(&spool).unwrap();
    let notice = |id: u8, amount: &str, method: &str| {
        let path = spool.join(format!("notice-{id}.txt"));
        write_receipt(
            &path,
            format!(
                "微信支付\n交易类型：商户消费\n交易状态：支付成功\n通知时间：{} 12:34:15\n实付金额：¥{amount}\n交易单号：notice-{id:032x}\n交易对方：Tea{method}",
                today()
            ),
        );
        json!({"path":path})
    };
    let screen = spool.join("screen.txt");
    write_receipt(
        &screen,
        format!(
            "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：{} 12:34:12\n实付金额：¥8.50\n交易单号：wx-scan\n支付方式：零钱",
            today()
        ),
    );
    app.wait_for("id:native-today-overview")?;
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[
            notice(1, "9.50", "\n支付方式：零钱"), notice(2, "8.50", ""), {"path": screen}
        ]}),
    )?;
    app.wait_until("one complete notice recorded", GONE, |_| {
        repository::transactions(&db).unwrap().len() == 1 && receipts::count(&db).unwrap() == 2
    })?;
    assert_eq!(
        repository::transactions(&db).unwrap()[0].id,
        format!("wechat:notice-{:032x}", 1)
    );
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("text:Compare receipts first")?;
    app.press_ready("text:Same payment")?;
    app.wait_for("id:import-summary >> text:Save one payment")?;
    let draft = store::active(&db).unwrap().unwrap();
    assert_eq!(draft.parsed.rows[0].payee, None);
    assert_eq!(draft.report().rows[0].payee.as_deref(), Some("Tea"));
    app.press_ready("id:import-summary >> text:Save one payment")?;
    app.wait_until("combined review saved", GONE, |_| {
        receipts::count(&db).unwrap() == 0
    })?;
    let entries = repository::transactions(&db).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|entry| entry.payee == "Tea"));
    Ok(())
}

#[test]
fn jd_baitiao_posts_only_with_exact_rules_and_checks_later_screen() -> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        import::{Rules, receipts},
        repository,
        statement::{CanonicalSource, ExtensionProvider, Provider},
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let provider = Provider::Extension(ExtensionProvider::canonical(
        "statement-importers",
        "基础账单导入".into(),
        "1.0.2".into(),
        CanonicalSource::Jd,
    )?);
    let credit = Account::parse("负债:京东白条").unwrap();
    let mut rules = Rules::default();
    rules.remember_method(provider, "京东白条", credit.clone());
    rules.remember_payee("Tea", defaults::expense("餐饮"));
    repository::save_rules(&db, &rules).unwrap();
    db.execute("INSERT INTO device_auto_record VALUES(1)", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), account(true), None);
    app.wait_for("id:native-today-overview")?;
    let spool = dir.path().join("naviwealth-auto-receipts-v1");
    std::fs::create_dir_all(&spool).unwrap();
    let proof = |id: &str, time: &str, method: &str, amount: &str| {
        let path = spool.join(format!("{id}.txt"));
        write_receipt(
            &path,
            format!(
                "京东支付\n交易类型：商户消费\n交易状态：支付成功\n{time}时间：{} 12:34:15\n实付金额：¥{amount}\n交易订单号：{id}\n交易对方：Tea{method}",
                today()
            ),
        );
        json!({"path":path})
    };
    let method = "\n支付方式：京东白条";
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[
            proof("notice-0123456789abcdef0123456789abcdef", "通知", method, "18.50"),
            proof("jd-unknown", "支付", "", "9.90")
        ]}),
    )?;
    app.wait_until("only explicit Baitiao posted", GONE, |_| {
        repository::transactions(&db).unwrap().len() == 1 && receipts::count(&db).unwrap() == 1
    })?;
    assert_eq!(
        repository::transactions(&db).unwrap()[0].amount_in(&credit),
        -1850
    );
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[proof("jd-order", "支付", method, "18.50")]}),
    )?;
    app.wait_until("later order needs comparison", GONE, |_| {
        receipts::count(&db).unwrap() == 2
    })?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    Ok(())
}

#[test]
fn payment_notice_spool_reaches_review_with_observed_time_and_local_identity() -> Result<(), String>
{
    use navi_finance::{import::receipts, repository};
    let source = tempfile::tempdir().unwrap();
    let spool = source.path().join("naviwealth-auto-receipts-v1");
    std::fs::create_dir_all(&spool).unwrap();
    let notice = spool.join("notice.txt");
    let reference = "notice-0123456789abcdef0123456789abcdef";
    write_receipt(
        &notice,
        format!(
            "支付宝\n交易类型：商户消费\n交易状态：支付成功\n通知时间：{} 12:34:56\n实付金额：¥18.50\n交易订单号：{reference}\n交易对方：示例订阅",
            today()
        ),
    );
    let (dir, mut app) = share("", vec![]);
    app.send_host_event("accessibility.receipts", json!({"files":[{"path":notice}]}))?;
    app.wait_for("id:extension-action-review-receipts")?;
    eventually_gone(&notice);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(receipts::count(&db).unwrap(), 1);
    assert!(repository::transactions(&db).unwrap().is_empty());
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("task-sheet >> label:Account name")?;
    let draft = navi_finance::import::store::active(&db).unwrap().unwrap();
    let report = draft.report();
    assert_eq!(report.provider.key(), "alipay");
    assert_eq!(report.rows[0].amount, -1850);
    assert_eq!(report.rows[0].reference.as_deref(), Some(reference));
    assert!(report.rows[0].is_payment_notice());
    assert_eq!(
        report.rows[0].item.as_deref(),
        Some("通知时间（实际付款时间待核对）")
    );
    Ok(())
}

#[test]
fn bank_sms_manual_and_automatic_evidence_share_the_queue_and_require_confirmation()
-> Result<(), String> {
    use navi_finance::{account::Account, import::receipts, repository};
    let source = tempfile::tempdir().unwrap();
    let spool = source.path().join("naviwealth-auto-receipts-v1");
    std::fs::create_dir_all(&spool).unwrap();
    let automatic = spool.join("a1b2c3d4.txt");
    let invalid = spool.join("invalid.txt");
    let manual_id = "sms-00000000000000000000000000000001";
    let automatic_id = "sms-00000000000000000000000000000002";
    let manual = bank_sms_receipt(manual_id, "88.00");
    write_receipt(&automatic, bank_sms_receipt(automatic_id, "12.50"));
    write_receipt(&invalid, bank_sms_receipt("invalid", "99.00"));
    let (dir, mut app) = share(&manual, vec![]);
    app.wait_for("id:extension-action-review-receipts")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(receipts::count(&db).unwrap(), 1);
    app.send_host_event(
        "accessibility.receipts",
        json!({"files":[{"path":automatic},{"path":invalid}]}),
    )?;
    app.wait_until("two bank receipts", GONE, |_| {
        receipts::count(&db).unwrap() == 2 && !invalid.exists()
    })?;
    eventually_gone(&automatic);
    assert!(repository::transactions(&db).unwrap().is_empty());
    app.press_ready("id:extension-action-review-receipts")?;
    app.wait_for("text:/^Pending receipts · /")?;
    let draft = navi_finance::import::store::active(&db).unwrap().unwrap();
    let report = draft.report();
    assert_eq!(report.provider.key(), "bank-sms");
    assert_eq!(report.rows.len(), 2);
    assert_eq!(report.rows[0].amount, -8800);
    assert_eq!(report.rows[1].amount, -1250);
    assert_eq!(report.rows[0].reference.as_deref(), Some(manual_id));
    assert_eq!(report.rows[1].reference.as_deref(), Some(automatic_id));
    assert_eq!(
        report.rows[0].payment_method.as_deref(),
        Some("招商银行信用卡(1234)")
    );
    app.press_ready("label:Map 招商银行信用卡(1234)")?;
    app.wait_for("task-sheet >> label:Account name")?;
    app.type_ready("task-sheet >> label:Account name", "SMS card")?;
    app.press_ready("Use account")?;
    app.wait_for("id:import-summary >> text:Confirm 2")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    app.press_ready("id:import-summary >> text:Confirm 2")?;
    app.wait_for("2 records saved")?;
    let entries = repository::transactions(&db).unwrap();
    let card = Account::parse("负债:SMS card").unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.amount_in(&card))
            .sum::<i64>(),
        -10050
    );
    assert_eq!(receipts::count(&db).unwrap(), 0);
    assert!(!app.shows("text:payment-receipts.txt"));
    app.wait_for("text:Payment summary")?;
    app.press_ready("Undo")?;
    app.wait_until("bank receipt undo", GONE, |_| {
        repository::transactions(&db).unwrap().is_empty() && receipts::count(&db).unwrap() == 2
    })?;
    Ok(())
}

#[test]
fn sms_capture_permission_status_follows_host_and_requires_explicit_toggle() -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};

    let granted = Arc::new(AtomicBool::new(false));
    let enabled = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(std::sync::Mutex::new(Vec::<bool>::new()));
    let status = {
        let granted = granted.clone();
        let enabled = enabled.clone();
        move || json!({"available":true,"enabled":enabled.load(Ordering::Relaxed),"permission_granted":granted.load(Ordering::Relaxed)})
    };
    let config = mixed_config();
    naviwealth_app::disable_live_market_data();
    let read_status = status.clone();
    config
        .host
        .handle("sms.status", move |call| call.resolve(read_status()));
    let permission = granted.clone();
    let setting = enabled.clone();
    let requests = calls.clone();
    config.host.handle("sms.setEnabled", move |call| {
        let requested = call.data()["enabled"].as_bool().unwrap();
        requests.lock().unwrap().push(requested);
        setting.store(
            requested && permission.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
        call.resolve(status());
    });
    let mut app = Headless::start(config).unwrap();
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Auto-capture receipts, Off/")?;
    app.wait_for("Bank transaction SMS")?;
    assert!(calls.lock().unwrap().is_empty());
    app.press_ready("label:Capture bank purchase SMS")?;
    app.wait_until("SMS permission request", GONE, |_| {
        calls.lock().unwrap().len() == 1
    })?;
    app.wait_for("text:/^Android SMS access is required/")?;
    assert_eq!(*calls.lock().unwrap(), [true]);
    assert!(!enabled.load(Ordering::Relaxed));
    granted.store(true, Ordering::Relaxed);
    app.send_host_event(
        "sms.statusChanged",
        json!({"available":true,"enabled":false,"permission_granted":true}),
    )?;
    app.wait_for("text:/^SMS access granted/")?;
    assert!(!enabled.load(Ordering::Relaxed));
    app.press_ready("label:Capture bank purchase SMS")?;
    app.wait_for("text:Running")?;
    app.wait_for("text:/^Review each payment/")?;
    app.press_ready("label:Capture bank purchase SMS")?;
    app.wait_for("text:/^SMS access granted/")?;
    assert_eq!(*calls.lock().unwrap(), [true, true, false]);
    Ok(())
}

#[test]
fn screen_capture_opens_settings_on_enable_and_only_then_offers_reminders() -> Result<(), String> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let config = mixed_config();
    naviwealth_app::disable_live_market_data();
    config.host.handle("accessibility.status", |call| {
        call.resolve(json!({"available":true}))
    });
    config.host.handle("accessibility.setConfig", |call| {
        assert_eq!(call.data(), &json!({"enabled":true,"notify":false}));
        call.resolve(json!({"available":true,"enabled":true}));
    });
    let opens = Arc::new(AtomicUsize::new(0));
    let calls = opens.clone();
    config
        .host
        .handle("accessibility.openSettings", move |call| {
            calls.fetch_add(1, Ordering::Relaxed);
            call.resolve(json!({"opened":true}));
        });

    let mut app = Headless::start(config).unwrap();
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Auto-capture receipts, Off/")?;
    app.wait_for("Payment screens")?;
    assert!(!app.shows("text:Screen capture reminders"));
    assert_eq!(opens.load(Ordering::Relaxed), 0);
    app.press_ready("label:Enable auto-capture")?;
    app.wait_until("open accessibility settings", GONE, |_| {
        opens.load(Ordering::Relaxed) == 1
    })?;
    assert!(!app.shows("text:Screen capture reminders"));
    app.send_host_event(
        "accessibility.statusChanged",
        json!({"available":true,"enabled":true,"service_enabled":true,"connected":true}),
    )?;
    app.wait_for("text:Screen capture reminders")?;
    Ok(())
}

#[test]
fn payment_notice_settings_require_system_access_and_explicit_opt_in() -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let enabled = Arc::new(AtomicBool::new(false));
    let granted = Arc::new(AtomicBool::new(false));
    let opens = Arc::new(AtomicUsize::new(0));
    let status = {
        let enabled = enabled.clone();
        let granted = granted.clone();
        move || {
            json!({"available":true,"enabled":enabled.load(Ordering::Relaxed),
            "permission_granted":granted.load(Ordering::Relaxed),"connected":granted.load(Ordering::Relaxed)})
        }
    };
    let config = mixed_config();
    naviwealth_app::disable_live_market_data();
    let read_status = status.clone();
    config.host.handle("paymentNotices.status", move |call| {
        call.resolve(read_status())
    });
    let setting = enabled.clone();
    let update_status = status.clone();
    config
        .host
        .handle("paymentNotices.setEnabled", move |call| {
            setting.store(call.data()["enabled"].as_bool().unwrap(), Ordering::Relaxed);
            call.resolve(update_status());
        });
    let settings_opens = opens.clone();
    config
        .host
        .handle("paymentNotices.openSettings", move |call| {
            settings_opens.fetch_add(1, Ordering::Relaxed);
            call.resolve(json!({"opened":true}));
        });
    let mut app = Headless::start(config).unwrap();
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Auto-capture receipts, Off/")?;
    app.wait_for("Payment notifications")?;
    assert!(!enabled.load(Ordering::Relaxed));
    assert_eq!(opens.load(Ordering::Relaxed), 0);
    app.press_ready("label:Capture payment notifications")?;
    app.wait_for("Permission required")?;
    app.wait_until("open system notification access on enable", GONE, |_| {
        opens.load(Ordering::Relaxed) == 1
    })?;
    app.press_ready("text:Notification access settings")?;
    app.wait_until(
        "manual retry after returning without permission",
        GONE,
        |_| opens.load(Ordering::Relaxed) == 2,
    )?;
    granted.store(true, Ordering::Relaxed);
    app.send_host_event("paymentNotices.statusChanged", status())?;
    app.wait_for("text:Running")?;
    app.wait_for("text:/^Review each payment/")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Enable".into()));
    app.press_ready("text:Auto-record known payments")?;
    app.wait_for("text:/^Only confirmed accounts/")?;
    granted.store(false, Ordering::Relaxed);
    app.send_host_event("paymentNotices.statusChanged", status())?;
    app.wait_for("Permission required")?;
    app.wait_for("text:/^No channel is running/")?;
    // A working second channel must not mask the revoked permission.
    app.send_host_event(
        "sms.statusChanged",
        json!({"available":true,"enabled":true,"permission_granted":true}),
    )?;
    app.wait_for("text:Running")?;
    app.wait_for("text:/^Only confirmed accounts/")?;
    app.wait_for("text:Permission required")?;
    app.press_ready("label:Back")?;
    app.press_ready("id:settings-status >> label:Payment notifications, Permission required")?;
    app.wait_until("repair opens the affected channel directly", GONE, |_| {
        opens.load(Ordering::Relaxed) == 3
    })?;
    assert!(enabled.load(Ordering::Relaxed));
    Ok(())
}

#[test]
fn settings_search_changes_only_the_selected_payment_rule() -> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        import::Rules,
        repository,
        statement::Provider,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let mut rules = Rules::default();
    let card = Account::parse("资产:Card").unwrap();
    rules.remember_method(
        Provider::WechatPay,
        "Balance",
        Account::parse("资产:Wallet").unwrap(),
    );
    rules.remember_method(Provider::Alipay, "Balance", card.clone());
    rules.remember_payee("Lunch", defaults::expense("餐饮"));
    repository::save_rules(&db, &rules).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "payment rules")?;
    app.press_ready("text:Payment methods")?;
    app.type_ready("id:rule-search", "wechat")?;
    app.press_ready("text:WeChat Pay · Balance")?;
    app.press_ready("text:Card")?;
    app.wait_for("id:rule-search")?;
    assert_eq!(
        repository::rules(&db).unwrap().methods["wechat"]["Balance"],
        card
    );
    app.press_ready("label:Back")?;
    app.clear_ready("id:settings-search")?;
    app.type_ready("id:settings-search", "merchant")?;
    app.press_ready("text:Merchant categories")?;
    app.press_ready("text:Lunch")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Delete".into()));
    app.press_ready("text:Delete rule")?;
    app.wait_for("text:/^Confirm an account/")?;
    let saved = repository::rules(&db).unwrap();
    assert!(saved.payees.is_empty());
    assert_eq!(saved.methods.len(), 2);
    assert!(repository::transactions(&db).unwrap().is_empty());
    Ok(())
}

#[test]
fn suggested_rules_require_selection_and_do_not_rewrite_history() -> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let own = Account::parse("资产:Wallet").unwrap();
    let category = defaults::expense("餐饮");
    for name in ["Coffee", "Tea"] {
        for i in 1..=2 {
            let entry = Entry {
                id: format!("{name}-{i}"),
                at: today().0.at(i, 0, 0, 0),
                payee: name.into(),
                note: String::new(),
                source: Source::Manual,
            };
            repository::save(&db, &journal::spend(entry, &own, &category, 1800).unwrap()).unwrap();
        }
    }
    let before = repository::transactions(&db).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "merchant")?;
    app.press_ready("text:Merchant categories")?;
    app.press_ready("text:Suggested rules · 2")?;
    app.press_ready("label:/^Coffee ·/")?;
    app.wait_for("text:Save selected rules · 1")?;
    assert!(repository::rules(&db).unwrap().payees.is_empty());
    app.press_ready("text:Save selected rules · 1")?;
    app.wait_for("text:Suggested rules · 1")?;
    let rules = repository::rules(&db).unwrap();
    assert_eq!(rules.payees.len(), 1);
    assert_eq!(rules.payees["Coffee"], category);
    app.press_ready("text:Coffee")?;
    app.wait_for("text:/^Matches in 30 days 2 .*36.*Different from current rule 0/")?;
    assert_eq!(repository::transactions(&db).unwrap(), before);
    Ok(())
}

#[test]
fn open_with_routes_to_restore_or_package_review_without_committing() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let backup = copy(source.path(), "incoming", b"not a real backup");
    let mut app = deliver(
        source.path(),
        "",
        vec![(&backup, "snapshot.NWBK", "application/octet-stream")],
        true,
    );
    app.wait_for("label:Restore passphrase")?;
    eventually_gone(&backup);
    drop(app);
    let package = copy(
        source.path(),
        "signed",
        include_bytes!("../../../../crates/navi-extensions/examples/afu-wl-scale.nshpkg"),
    );
    let mut app = deliver(
        source.path(),
        "",
        vec![(&package, "scale.nshpkg", "application/octet-stream")],
        true,
    );
    app.wait_for("text:Review extension")?;
    eventually_gone(&package);
    app.back()?;
    assert!(!app.shows("id:extension-afu-wl-scale"));
    Ok(())
}
