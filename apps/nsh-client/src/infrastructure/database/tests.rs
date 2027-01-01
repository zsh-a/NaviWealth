use super::*;

#[test]
fn migration_preserves_order_and_recovers_favorite_only_covers() {
    use crate::features::records::attachments;
    let mut c = Connection::open_in_memory().unwrap();
    navi_storage::migrate(&mut c, &MIGRATIONS[..13]).unwrap();
    c.execute_batch(
        r#"
        INSERT INTO saved_meals VALUES('f',1,1,'{"photo":"cover.jpg"}');
        INSERT INTO meals VALUES('new','2026-12-12',1,'{"photo":"cover.jpg"}');
        INSERT INTO meals VALUES('old','2026-12-12',1,'{"photo":"stale.jpg"}');
        INSERT INTO attachments VALUES(1,'b.jpg','image'),(2,'a.jpg','image');
        INSERT INTO record_attachments VALUES('meal','old',0,2),('meal','old',1,1);
    "#,
    )
    .unwrap();
    migrate(&mut c).unwrap();
    attachments::validate(&c).unwrap();
    assert_eq!(
        attachments::read(&c, "meal", "old").unwrap(),
        ["a.jpg", "b.jpg"]
    );
    assert_eq!(attachments::read(&c, "meal", "new").unwrap(), ["cover.jpg"]);
    assert_eq!(
        attachments::read(&c, "favorite", "f").unwrap(),
        ["cover.jpg"]
    );
    c.execute("DELETE FROM saved_meals", []).unwrap();
    assert!(attachments::read(&c, "favorite", "f").unwrap().is_empty());
    assert_eq!(attachments::read(&c, "meal", "new").unwrap(), ["cover.jpg"]);
}

fn payment_report() -> navi_finance::statement::Report {
    use navi_finance::statement::{self, CanonicalSource, Provider};
    statement::Report {
        provider: Provider::Extension(
            statement::ExtensionProvider::canonical(
                "statement-importers",
                "Statements".into(),
                "1.1.0".into(),
                CanonicalSource::Wechat,
            )
            .unwrap(),
        ),
        rows: vec![statement::Row {
            line: Some(1),
            at: "2026-12-08T12:10:03".parse().unwrap(),
            has_time: true,
            description: "示例餐厅".into(),
            payee: Some("示例餐厅".into()),
            item: Some("午餐".into()),
            provider_type: Some("商户消费".into()),
            payment_method: Some("零钱".into()),
            amount: -3850,
            currency: "CNY".into(),
            kind: statement::Kind::Expense,
            category_hint: None,
            reference: Some("sample-one".into()),
        }],
        issues: Vec::new(),
        candidates: 1,
    }
}

#[test]
fn committed_import_keeps_its_receipt_when_review_refresh_fails() {
    use crate::features::{finance::ledger, import::statement_import as review};
    use navi_finance::import::{Rules, store};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn ImportProbe() -> impl IntoElement {
        open().unwrap();
        ledger::load().unwrap();
        let report = payment_report();
        let mut file = store::read_parsed("payment.csv", report, Rules::default(), vec![]).unwrap();
        with(|c| {
            store::keep_prepared(c, &mut file).unwrap();
            file.draft.rules.remember_method(
                file.draft.parsed.provider.clone(),
                "零钱",
                navi_finance::account::Account::parse("资产:Wallet").unwrap(),
            );
            store::save(c, &file.draft).unwrap();
            // Simulate a subsequent unreadable review after the valid one is consumed.
            c.execute_batch(
                "CREATE TEMP TRIGGER break_read AFTER DELETE ON finance_import_drafts
                BEGIN INSERT INTO finance_import_drafts(singleton, body) VALUES(1, '{}'); END;",
            )
            .unwrap();
        })
        .unwrap();
        review::load().unwrap();
        let receipt = review::confirm(&file.draft).unwrap().unwrap();
        assert!(!review::has_draft());
        assert!(review::load().is_err());
        assert_eq!(
            ledger::transactions_snapshot().as_slice(),
            receipt.entries()
        );
        with(|c| {
            c.execute_batch("DROP TRIGGER break_read; DELETE FROM finance_import_drafts;")
                .unwrap()
        })
        .unwrap();
        review::undo(&receipt).unwrap();
        assert!(ledger::transactions_snapshot().is_empty());
        text("Receipt preserved")
    }

    let mut app = Headless::start(EngineConfig::new(Root::of::<ImportProbe>())).unwrap();
    app.wait_for("Receipt preserved").unwrap();
}

#[test]
fn saved_reconciliation_and_open_edits_restore_together_or_not_at_all() {
    use navi_finance::import::{Rules, audit::history, store};
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let mut file =
        store::read_parsed("export.csv", payment_report(), Rules::default(), vec![]).unwrap();
    store::keep_prepared(&source, &mut file).unwrap();
    let mut edited = file.draft.clone();
    edited.rules.remember_method(
        edited.parsed.provider.clone(),
        "零钱",
        navi_finance::account::Account::parse("资产:Wallet").unwrap(),
    );
    edited.selected.insert(0, false);
    store::save_edit(&source, &file.draft, &edited).unwrap();
    history::save(&source, &edited).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(store::active(&target).unwrap().as_ref(), Some(&edited));
    let saved = history::recent(&target, 1, Some(1), 1).unwrap();
    assert_eq!(saved[0].outstanding, 1);
    store::discard(&target).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE finance_reconciliations SET first_day='invalid'", [])
        .unwrap();
    assert!(restore_file(&target, &path).is_err());
    assert!(store::active(&target).unwrap().is_none());
    assert_eq!(history::recent(&target, 1, Some(1), 1).unwrap(), saved);
}

#[test]
fn pending_payment_receipt_batch_roundtrips_and_malformed_evidence_cannot_restore() {
    use navi_finance::import::{receipts, store};
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let report = payment_report();
    let trace = "1234567890abcdef1234567890abcdef";
    let shared = navi_storage::memory(MIGRATIONS).unwrap();
    let image = receipts::ocr::Source {
        image: "receipt.png".into(),
        check_amount: true,
        check_reference: false,
        check_time: false,
    };
    receipts::ocr::enqueue(&shared, &report, None, &image).unwrap();
    assert!(photo_names(&shared).unwrap().contains("receipt.png"));
    let remapped = [("receipt.png".to_owned(), "restored.png".to_owned())].into();
    assert_eq!(super::store::remap_photos(&shared, &remapped).unwrap(), 0);
    assert_eq!(
        receipts::ocr::photo_names(&shared).unwrap(),
        ["restored.png"]
    );
    assert_eq!(
        super::store::remap_photos(&shared, &Default::default()).unwrap(),
        1
    );
    let fallback = receipts::ocr::pending(&shared, &report).unwrap().unwrap();
    assert!(fallback.image.starts_with("unavailable-") && fallback.check_amount);
    receipts::enqueue_from(&source, &report, Some(trace), "capture").unwrap();
    let mut prepared = store::prepare_receipts(&source, None).unwrap().unwrap();
    store::keep_prepared(&source, &mut prepared).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("receipts.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(receipts::count(&target).unwrap(), 1);
    assert_eq!(store::active(&target).unwrap(), Some(prepared.draft));
    assert_eq!(
        receipts::trace_ids(&target, &report.provider, &report.rows).unwrap(),
        [trace]
    );
    // Link a second channel without losing its origin on restore or delete/Undo.
    let mut notice = report.clone();
    notice.rows[0].reference = Some("notice-0123456789abcdef0123456789abcdef".into());
    notice.rows[0].payment_method = None;
    notice.rows[0].item = Some("通知时间（实际付款时间待核对）".into());
    receipts::enqueue(&source, &notice).unwrap();
    let old = store::active(&source).unwrap().unwrap();
    let mut grouped = store::prepare_receipts(&source, None).unwrap().unwrap();
    store::replace_prepared_receipts(&source, &mut grouped, &old).unwrap();
    let mut draft = grouped.draft;
    assert_eq!(draft.companions, [notice.clone()]);
    draft.combine = Some(true);
    draft.rules.remember_method(
        report.provider.clone(),
        "零钱",
        navi_finance::account::Account::parse("资产:Wallet").unwrap(),
    );
    store::save(&source, &draft).unwrap();
    let saved = store::confirm(&source, &draft).unwrap().unwrap();
    let entry = &saved.entries()[0];
    assert_eq!(
        receipts::recorded(&source, trace).unwrap().as_ref(),
        Some(&entry.id)
    );
    let linked_path = dir.path().join("linked.sqlite");
    snapshot_file(&source, &linked_path).unwrap();
    let linked_target = navi_storage::memory(MIGRATIONS).unwrap();
    assert_eq!(
        receipts::recorded(&Connection::open(&linked_path).unwrap(), trace).unwrap(),
        None
    );
    restore_file(&linked_target, &linked_path).unwrap();
    let proof = receipts::proof::get(&linked_target, &entry.id)
        .unwrap()
        .unwrap();
    assert_eq!(proof.channel, "screen");
    assert_eq!(proof.mode, "review");
    assert_eq!(
        receipts::proof::activity(&linked_target).unwrap().reviewed,
        1
    );
    assert_eq!(
        receipts::linked(&linked_target, &entry.id).unwrap(),
        [notice.clone()]
    );
    let removed = navi_finance::repository::remove_confirmed(&linked_target, entry).unwrap();
    navi_finance::repository::restore_removed(&linked_target, &removed).unwrap();
    assert_eq!(
        receipts::linked(&linked_target, &entry.id).unwrap(),
        [notice]
    );
    Connection::open(&linked_path)
        .unwrap()
        .execute("UPDATE finance_receipt_links SET reference='wrong'", [])
        .unwrap();
    assert!(restore_file(&target, &linked_path).is_err());
    assert_eq!(receipts::count(&target).unwrap(), 1);
    let corrupt = Connection::open(&path).unwrap();
    corrupt
        .pragma_update(None, "ignore_check_constraints", true)
        .unwrap();
    corrupt
        .execute(
            "UPDATE finance_receipt_queue SET trace_id='private reference'",
            [],
        )
        .unwrap();
    drop(corrupt);
    assert!(restore_file(&target, &path).is_err());
    assert_eq!(
        receipts::trace_ids(&target, &report.provider, &report.rows).unwrap(),
        [trace]
    );
    let corrupt = Connection::open(&path).unwrap();
    corrupt
        .execute("UPDATE finance_receipt_queue SET trace_id=?1", [trace])
        .unwrap();
    corrupt
        .execute("UPDATE finance_receipt_queue SET reference='different'", [])
        .unwrap();
    drop(corrupt);
    assert!(restore_file(&target, &path).is_err());
    assert_eq!(receipts::count(&target).unwrap(), 1);
}

fn signed(source: &str) -> String {
    navi_extensions::Package::from_source_json(source.as_bytes())
        .unwrap()
        .encode()
        .unwrap()
}

#[test]
fn readonly_worker_keeps_one_revision_across_queries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wal.sqlite");
    let writer = navi_storage::open(&path, &["CREATE TABLE records(value INTEGER);"]).unwrap();
    writer.execute("INSERT INTO records VALUES(1)", []).unwrap();
    let reader =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let value = |c: &Connection| {
        c.query_row("SELECT value FROM records", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    consistent_read(&reader, |c| {
        assert_eq!(value(c), 1);
        writer.execute("UPDATE records SET value=2", []).unwrap();
        assert_eq!(value(c), 1);
        assert!(c.execute("DELETE FROM records", []).is_err());
        Ok(())
    })
    .unwrap();
    assert_eq!(value(&reader), 2);
}

#[test]
fn budget_follows_the_ledger_but_auto_record_permission_never_transfers() {
    use navi_finance::repository::{monthly_budget, set_monthly_budget};
    let grant = |db: &Connection| {
        db.execute("INSERT INTO device_auto_record VALUES(1)", [])
            .unwrap()
    };
    let enabled = |db: &Connection| {
        db.query_row("SELECT EXISTS(SELECT 1 FROM device_auto_record)", [], |r| {
            r.get::<_, bool>(0)
        })
        .unwrap()
    };
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    grant(&source);
    set_monthly_budget(&source, Some(12345)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("budget.sqlite");
    snapshot_file(&source, &path).unwrap();
    assert!(enabled(&source));
    let exported = Connection::open(&path).unwrap();
    assert!(!enabled(&exported));
    grant(&exported);
    drop(exported);
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    grant(&target);
    set_monthly_budget(&target, Some(6789)).unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(monthly_budget(&target).unwrap(), Some(12345));
    assert!(!enabled(&target));
}

#[test]
fn restore_keeps_the_destination_clock_and_ignores_incoming_local_rows() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let set = |c: &Connection, day: &str| {
        c.execute("INSERT INTO ext_event_clock VALUES(1,?1)", [day])
            .unwrap();
    };
    set(&source, "2026-01-01");
    set(&target, "2026-02-01");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clock.sqlite");
    snapshot_file(&source, &path).unwrap();
    // A valid export has no clock; even an inserted one must not transfer.
    set(&Connection::open(&path).unwrap(), "2026-03-01");
    restore_file(&target, &path).unwrap();
    let day: String = target
        .query_row("SELECT day FROM ext_event_clock", [], |r| r.get(0))
        .unwrap();
    assert_eq!(day, "2026-02-01");
}

#[test]
fn typed_extension_namespaces_restore_atomically() {
    use navi_extensions::{Package, PrivateDatabase, PrivateOperation};
    let package = Package::from_source_json(br#"{"manifest":{"id":"typed-data","name":"Typed data","version":"1.0.0","api":"4","slots":["extension-page"],"private_data":{"version":1,"tables":[{"name":"items","fields":[{"name":"title","type":"text"}],"indexes":[]}]}},"script":"export function Page(){return null;}"}"#).unwrap();
    let data = PrivateDatabase::new(package.manifest.private_data.clone().unwrap()).unwrap()
        .transact(&[serde_json::from_value::<PrivateOperation>(serde_json::json!({"type":"insert","table":"items","row":{"id":"one","values":{"title":"Kept item"}}})).unwrap()]).unwrap();
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('typed-data',?1)",
            [package.encode().unwrap()],
        )
        .unwrap();
    source
        .execute("INSERT INTO ext_state VALUES('typed-data',0)", [])
        .unwrap();
    source.execute_batch("INSERT INTO ext_audit VALUES('typed-data',1,'action-ran'); INSERT INTO ext_audit VALUES('typed-data',2,'effect-failed'); INSERT INTO ext_audit VALUES('typed-data',3,'private-data-failed'); INSERT INTO ext_audit VALUES('typed-data',4,'foreground-applied'); INSERT INTO ext_event_clock VALUES(1,'2026-11-30');").unwrap();
    source
        .execute(
            "INSERT INTO ext_private_data VALUES('typed-data',?1)",
            [serde_json::to_string(&data).unwrap()],
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private.sqlite");
    snapshot_file(&source, &path).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    target
        .execute("INSERT INTO ext_event_clock VALUES(1,'2026-12-07')", [])
        .unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(
        target
            .query_row("SELECT day FROM ext_event_clock WHERE id=1", [], |r| r
                .get::<_, String>(
                0
            ))
            .unwrap(),
        "2026-12-07"
    );
    let kept = |c: &Connection| -> PrivateDatabase {
        let body: String = c
            .query_row(
                "SELECT body FROM ext_private_data WHERE ext='typed-data'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str(&body).unwrap()
    };
    assert_eq!(kept(&target), data);
    let corrupt = Connection::open(&path).unwrap();
    // A valid JSON value is not a valid typed namespace.
    corrupt
        .execute("UPDATE ext_private_data SET body='{}'", [])
        .unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(kept(&target), data);
    corrupt.execute("DELETE FROM ext_private_data", []).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(kept(&target), data);
    drop(corrupt);
}

#[test]
fn corrupt_override_keeps_its_private_rows_but_never_activates_the_apk_fallback() {
    use crate::extension_host::registry::registry_snapshot;
    let db = navi_storage::memory(MIGRATIONS).unwrap();
    db.execute_batch(
        "INSERT INTO ext_packages VALUES('today-overview','damaged');
        INSERT INTO ext_state VALUES('today-overview',1);
        INSERT INTO ext_grants VALUES('today-overview','read-finance',1);",
    )
    .unwrap();
    let schema = serde_json::from_value(serde_json::json!({"version":1,"tables":[{
        "name":"items","fields":[{"name":"title","type":"text"}],"indexes":[]
    }]}))
    .unwrap();
    let data = navi_extensions::PrivateDatabase::new(schema).unwrap();
    let body = serde_json::to_string(&data).unwrap();
    db.execute(
        "INSERT INTO ext_private_data VALUES('today-overview',?1)",
        [&body],
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.sqlite");
    let copy = snapshot::snapshot_copy(&db, &path).unwrap();
    drop(copy);
    let dest = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&dest, &path).unwrap();
    assert!(
        !dest
            .query_row(
                "SELECT enabled FROM ext_state WHERE ext='today-overview'",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap()
    );
    assert_eq!(
        dest.query_row(
            "SELECT body FROM ext_private_data WHERE ext='today-overview'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        body
    );
    assert_eq!(
        dest.query_row("SELECT count(*) FROM ext_grants", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(registry_snapshot::builtin("today-overview").is_some());
}

#[test]
fn selected_review_provider_package_and_grant_restore_without_runtime() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let package = navi_extensions::Package::parse(include_bytes!(
        "../../../../../crates/navi-extensions/examples/review-overview.nshpkg"
    ))
    .unwrap();
    assert!(
        package
            .manifest
            .inputs
            .review
            .as_ref()
            .unwrap()
            .finance_details
    );
    assert!(
        package
            .manifest
            .inputs
            .review
            .as_ref()
            .unwrap()
            .health_details
    );
    let review = package.manifest.inputs.review.as_ref().unwrap();
    assert!(review.event_details && review.event_associations && review.reading_details);
    let encoded = package.encode().unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('review-overview',?1)",
            [&encoded],
        )
        .unwrap();
    source
        .execute_batch(
            "INSERT INTO ext_state VALUES('review-overview',1);
         INSERT INTO ext_grants VALUES('review-overview','read-review',1);",
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review-provider.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();

    let restored = || {
        target
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='review-overview'",
                [],
                |r| r.get::<_, String>(0),
            )
            .unwrap()
    };
    assert_eq!(restored(), encoded);
    let granted: bool = target.query_row(
        "SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |r|r.get(0)
    ).unwrap();
    assert!(granted);
    let damaged = Connection::open(&path).unwrap();
    damaged
        .execute(
            "UPDATE ext_packages SET body=json_set(body,'$.manifest.inputs.review.max_back',121)",
            [],
        )
        .unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(restored(), encoded);
    // A detailed finance declaration cannot be restored under a
    // different section, even when runtime execution is disabled.
    damaged.execute(
        "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"health\"]'))",
        [&encoded],
    ).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(restored(), encoded);
    damaged.execute(
        "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"finance\"]'))",
        [&encoded],
    ).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(restored(), encoded);
    damaged.execute(
        "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"finance\",\"events\",\"notes\"]'),'$.manifest.inputs.review.health_details',json('false'))",
        [&encoded],
    ).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(restored(), encoded);
    damaged.execute(
        "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"finance\",\"health\",\"notes\"]'),'$.manifest.inputs.review.event_details',json('false'),'$.manifest.inputs.review.event_associations',json('false'))",
        [&encoded],
    ).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(restored(), encoded);
    assert!(target.query_row(
        "SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |r|r.get::<_, bool>(0)
    ).unwrap());
}

#[test]
fn records_index_and_semantic_entry_restore_without_runtime() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let package =
        navi_extensions::Package::parse(navi_extensions::examples::RECORDS_OVERVIEW).unwrap();
    assert!(package.manifest.inputs.records.as_ref().unwrap().day_index);
    assert_eq!(
        package
            .manifest
            .entry_point(navi_extensions::EntryPointKind::RecordsDay),
        Some("record-day")
    );
    let encoded = package.encode().unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('records-overview',?1)",
            [&encoded],
        )
        .unwrap();
    source.execute_batch("INSERT INTO ext_state VALUES('records-overview',1); INSERT INTO ext_grants VALUES('records-overview','read-records',1);").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("records-provider.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    let restored = || {
        target
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='records-overview'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
    };
    assert_eq!(restored(), encoded);
    let damaged = Connection::open(&path).unwrap();
    for invalid in [
        "$.manifest.inputs.records.day_index",
        "$.manifest.entry_points[0].route",
    ] {
        let value = if invalid.ends_with("day_index") {
            serde_json::json!(false)
        } else {
            serde_json::json!("undeclared-route")
        };
        damaged
            .execute(
                "UPDATE ext_packages SET body=json_set(?1,?2,json(?3))",
                rusqlite::params![encoded, invalid, value.to_string()],
            )
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored(), encoded);
    }
    assert!(target.query_row("SELECT granted FROM ext_grants WHERE ext='records-overview' AND permission='read-records'",[],|row|row.get::<_,bool>(0)).unwrap());
}

#[test]
fn grouped_asset_provider_restores_its_declared_route_and_read_grants() {
    use navi_extensions::{EntryPointKind, Package, PageTab, Permission, examples::ASSET_OVERVIEW};
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let package = Package::parse(ASSET_OVERVIEW).unwrap();
    assert_eq!(package.manifest.page_tab, Some(PageTab::Assets));
    assert!(
        package
            .manifest
            .permissions
            .contains(&Permission::ReadPortfolio)
    );
    assert!(
        package
            .manifest
            .routes
            .iter()
            .any(|route| route.id == "history")
    );
    assert_eq!(
        package.manifest.entry_point(EntryPointKind::AccountDetail),
        Some("account")
    );
    assert!(
        package
            .manifest
            .permissions
            .contains(&Permission::ReadAccountDetails)
    );
    assert_eq!(
        package.manifest.entry_point(EntryPointKind::HoldingDetail),
        Some("holding")
    );
    assert!(
        package
            .manifest
            .permissions
            .contains(&Permission::ReadHoldingDetails)
    );
    let encoded = package.encode().unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('asset-overview',?1)",
            [&encoded],
        )
        .unwrap();
    source.execute_batch("INSERT INTO ext_state VALUES('asset-overview',1); INSERT INTO ext_grants VALUES('asset-overview','read-portfolio',1),('asset-overview','read-account-details',0),('asset-overview','read-holding-details',1);").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("assets-provider.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    let restored: String = target
        .query_row(
            "SELECT body FROM ext_packages WHERE ext='asset-overview'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(restored, encoded);
    for (permission, granted) in [
        ("read-portfolio", true),
        ("read-account-details", false),
        ("read-holding-details", true),
    ] {
        assert_eq!(
            target
                .query_row(
                    "SELECT granted FROM ext_grants WHERE ext='asset-overview' AND permission=?1",
                    [permission],
                    |row| row.get::<_, bool>(0)
                )
                .unwrap(),
            granted
        );
    }
}

#[test]
fn standalone_feature_providers_restore_their_entries_and_grants() {
    use navi_extensions::{EntryPointKind, Package, Permission, examples};
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let providers = [
        (
            examples::VALUATION_MAINTENANCE,
            EntryPointKind::ValuationMaintenance,
            "valuation",
            Permission::ReadValuationRecords,
        ),
        (
            examples::GARMIN_HEALTH,
            EntryPointKind::GarminDay,
            "day",
            Permission::ReadHealthSeries,
        ),
    ];
    let mut expected = Vec::new();
    for (bytes, kind, route, permission) in providers {
        let package = Package::parse(bytes).unwrap();
        assert_eq!(package.manifest.page_tab, None);
        assert_eq!(package.manifest.entry_point(kind), Some(route));
        assert!(package.manifest.permissions.contains(&permission));
        if kind == EntryPointKind::ValuationMaintenance {
            assert_eq!(
                package.manifest.entry_point(EntryPointKind::HistoricalRate),
                Some("historical-rate")
            );
        }
        let id = package.manifest.id.clone();
        let encoded = package.encode().unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES(?1,?2)",
                rusqlite::params![id, encoded],
            )
            .unwrap();
        source
            .execute("INSERT INTO ext_state VALUES(?1,1)", [&id])
            .unwrap();
        source
            .execute(
                "INSERT INTO ext_grants VALUES(?1,?2,1)",
                rusqlite::params![id, permission.key()],
            )
            .unwrap();
        expected.push((id, encoded, permission));
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("standalone-providers.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    for (id, encoded, permission) in expected {
        let restored: String = target
            .query_row("SELECT body FROM ext_packages WHERE ext=?1", [&id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(restored, encoded);
        assert!(
            target
                .query_row(
                    "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
                    rusqlite::params![id, permission.key()],
                    |row| row.get::<_, bool>(0)
                )
                .unwrap()
        );
    }
}

#[test]
fn today_provider_and_independent_read_grants_restore_without_runtime() {
    use navi_extensions::{Package, PageTab, Permission, examples::TODAY_OVERVIEW};
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let package = Package::parse(TODAY_OVERVIEW).unwrap();
    assert_eq!(package.manifest.page_tab, Some(PageTab::Today));
    assert!(
        package
            .manifest
            .permissions
            .contains(&Permission::ReadToday)
    );
    assert_eq!(package.manifest.inputs.records.as_ref().unwrap().days, 1);
    let encoded = package.encode().unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('today-overview',?1)",
            [&encoded],
        )
        .unwrap();
    source.execute_batch("INSERT INTO ext_state VALUES('today-overview',1); INSERT INTO ext_grants VALUES('today-overview','read-today',1),('today-overview','read-records',0);").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("today-provider.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    let restored: String = target
        .query_row(
            "SELECT body FROM ext_packages WHERE ext='today-overview'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(restored, encoded);
    for (permission, granted) in [("read-today", true), ("read-records", false)] {
        assert_eq!(
            target
                .query_row(
                    "SELECT granted FROM ext_grants WHERE ext='today-overview' AND permission=?1",
                    [permission],
                    |row| row.get::<_, bool>(0)
                )
                .unwrap(),
            granted
        );
    }
}

#[test]
fn source_task_contract_and_metadata_restore_without_runtime() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let package = navi_extensions::Package::from_source_json(include_bytes!(
        "../../../tests/fixtures/extensions/source-task-probe.json"
    ))
    .unwrap();
    let encoded = package.encode().unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('source-task-probe',?1)",
            [&encoded],
        )
        .unwrap();
    source
        .execute_batch(
            "INSERT INTO ext_state VALUES('source-task-probe',1);
         INSERT INTO ext_grants VALUES('source-task-probe','source-tasks',1);
         INSERT INTO ext_audit VALUES('source-task-probe',1,'source-task-requested');
         INSERT INTO ext_audit VALUES('source-task-probe',2,'source-task-completed');",
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source-task.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();

    let restored_package = || {
        target
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='source-task-probe'",
                [],
                |r| r.get::<_, String>(0),
            )
            .unwrap()
    };
    assert_eq!(restored_package(), encoded);
    let granted: bool = target.query_row(
        "SELECT granted FROM ext_grants WHERE ext='source-task-probe' AND permission='source-tasks'", [], |r|r.get(0)
    ).unwrap();
    assert!(granted);
    let audit: i64 = target
        .query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='source-task-probe'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audit, 2);
    let storage: i64 = target
        .query_row(
            "SELECT count(*) FROM ext_storage WHERE ext='source-task-probe'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(storage, 0);

    let damaged = Connection::open(&path).unwrap();
    damaged.execute("UPDATE ext_packages SET body=json_set(body,'$.manifest.source_tasks[0].source','custom-url')", []).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(restored_package(), encoded);
}

#[test]
fn file_task_contract_and_metadata_restore_without_runtime() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let package = navi_extensions::Package::from_source_json(include_bytes!(
        "../../../tests/fixtures/extensions/file-task-probe.json"
    ))
    .unwrap();
    let encoded = package.encode().unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('file-task-probe',?1)",
            [&encoded],
        )
        .unwrap();
    source
        .execute_batch(
            "INSERT INTO ext_state VALUES('file-task-probe',1);
         INSERT INTO ext_grants VALUES('file-task-probe','file-tasks',1);
         INSERT INTO ext_audit VALUES('file-task-probe',1,'file-task-requested');
         INSERT INTO ext_audit VALUES('file-task-probe',2,'file-task-completed');",
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("file-task.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();

    let restored_package = || {
        target
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='file-task-probe'",
                [],
                |r| r.get::<_, String>(0),
            )
            .unwrap()
    };
    assert_eq!(restored_package(), encoded);
    let granted: bool = target.query_row(
        "SELECT granted FROM ext_grants WHERE ext='file-task-probe' AND permission='file-tasks'", [], |r|r.get(0)
    ).unwrap();
    assert!(granted);
    let audit: i64 = target
        .query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='file-task-probe'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audit, 2);
    let storage: i64 = target
        .query_row(
            "SELECT count(*) FROM ext_storage WHERE ext='file-task-probe'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(storage, 0);

    let damaged = Connection::open(&path).unwrap();
    damaged.execute("UPDATE ext_packages SET body=json_set(body,'$.manifest.file_tasks[0].max_bytes',65537)", []).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(restored_package(), encoded);
}

#[test]
fn extension_backup_roundtrip_and_invalid_storage_are_atomic() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let body = signed(
        r#"{"manifest":{"id":"plugin","name":"Example","version":"1.0.0","api":"4","slots":["today-cards"]},"script":"export function Contribution(){return null;}"}"#,
    );
    source
        .execute("INSERT INTO ext_packages VALUES('plugin',?1)", [&body])
        .unwrap();
    source
        .execute_batch(
            "INSERT INTO ext_state VALUES('plugin',1);
        INSERT INTO ext_storage VALUES('plugin','{\"counter\":4}');
        INSERT INTO ext_audit VALUES('plugin',1,'installed');",
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("extensions.sqlite");
    snapshot_file(&source, &path).unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&current, &path).unwrap();
    let storage = |connection: &Connection| {
        connection
            .query_row("SELECT body FROM ext_storage WHERE ext='plugin'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
    };
    assert_eq!(storage(&current), r#"{"counter":4}"#);
    assert_eq!(
        current
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='plugin'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        body
    );

    let corrupt = Connection::open(&path).unwrap();
    corrupt
        .execute("UPDATE ext_storage SET body='[]'", [])
        .unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(storage(&current), r#"{"counter":4}"#);
    corrupt
        .execute_batch("UPDATE ext_storage SET body='{}'; UPDATE ext_packages SET body=json_set(body,'$.manifest.api','unsupported');")
        .unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(storage(&current), r#"{"counter":4}"#);
    corrupt
        .execute("UPDATE ext_packages SET body=?1", [&body])
        .unwrap();
    // Reject malformed stored signed records and tampered signed bytes atomically.
    for damage in [
        "UPDATE ext_packages SET body=json_remove(body,'$.root')",
        "UPDATE ext_packages SET body=json_remove(body,'$.package')",
        "UPDATE ext_packages SET body=json_set(body,'$.root','invalid')",
        "UPDATE ext_packages SET body=json_set(body,'$.package',substr(json_extract(body,'$.package'),1,length(json_extract(body,'$.package'))-4))",
        "UPDATE ext_packages SET body=json_set(body,'$.unexpected',json('[]'))",
    ] {
        corrupt.execute_batch(damage).unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(storage(&current), r#"{"counter":4}"#);
        corrupt
            .execute("UPDATE ext_packages SET body=?1", [&body])
            .unwrap();
    }
    for (damage, repair) in [
        (
            "UPDATE ext_grants SET ext='../bad'",
            "DELETE FROM ext_grants",
        ),
        (
            "UPDATE ext_state SET ext='../bad'",
            "UPDATE ext_state SET ext='plugin'",
        ),
        (
            "UPDATE ext_audit SET ext='../bad'",
            "UPDATE ext_audit SET ext='plugin'",
        ),
        (
            "UPDATE ext_audit SET event='unknown'",
            "UPDATE ext_audit SET event='installed'",
        ),
    ] {
        // The grant table is empty in the primary fixture; a valid spare
        // grant demonstrates the pre-v28 grant path and its namespace.
        if damage.contains("ext_grants") {
            corrupt
                .execute("INSERT INTO ext_grants VALUES('subs','read-finance',0)", [])
                .unwrap();
        }
        corrupt.execute_batch(damage).unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(storage(&current), r#"{"counter":4}"#);
        corrupt.execute_batch(repair).unwrap();
    }
    corrupt
        .execute_batch(
            "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<20)
         INSERT INTO ext_audit SELECT 'plugin',x,'ran' FROM n;",
        )
        .unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(storage(&current), r#"{"counter":4}"#);
}

#[test]
fn event_backups_preserve_typed_values_and_refuse_reinterpretation() {
    use navi_extensions::{EventValue, Manifest, RecordKind, StoredEvent, ValueSpec};
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let event = StoredEvent {
        id: "a".repeat(32),
        extension_id: "events".into(),
        extension_name: "General events".into(),
        kind: RecordKind {
            id: "coffee".into(),
            name: "Coffee".into(),
            value: ValueSpec::Quantity {
                unit: "cups".into(),
                step: 1,
            },
            pinned: true,
        },
        day: "2026-12-05".into(),
        at_ms: 1_796_083_200_000,
        value: EventValue::Quantity(2),
    };
    let body = serde_json::to_string(&event).unwrap();
    source
        .execute(
            "INSERT INTO ext_events VALUES(?1,?2,?3)",
            rusqlite::params![event.id, event.extension_id, body],
        )
        .unwrap();
    // A retained event stays valid when its package is uninstalled.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.sqlite");
    snapshot_file(&source, &path).unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&current, &path).unwrap();
    let current_event = || {
        current
            .query_row("SELECT body FROM ext_events", [], |r| r.get::<_, String>(0))
            .unwrap()
    };
    assert_eq!(current_event(), body);

    let corrupt = Connection::open(&path).unwrap();
    corrupt
        .execute(
            "UPDATE ext_events SET body=json_set(body,'$.value.value',0)",
            [],
        )
        .unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(current_event(), body);
    corrupt
        .execute("UPDATE ext_events SET body=?1", [&body])
        .unwrap();
    // An active manifest cannot give the same kind id a different unit.
    let manifest = Manifest::parse(r#"{"id":"events","name":"Events","version":"1.0.0","api":"4","slots":[],"permissions":["write-events"],"record_kinds":[{"id":"coffee","name":"Coffee","value":{"type":"quantity","unit":"ml","step":1}}]}"#).unwrap();
    let package = navi_extensions::Package::from_source(manifest, String::new())
        .unwrap()
        .encode()
        .unwrap();
    corrupt
        .execute("INSERT INTO ext_packages VALUES('events',?1)", [&package])
        .unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(current_event(), body);
}

#[test]
fn owner_kind_backups_keep_namespaces_and_require_exact_stored_type() {
    use navi_extensions::{EventValue, OwnerKind, RecordKind, StoredEvent, ValueSpec};
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let kind = RecordKind {
        id: format!("owner-{}", "a".repeat(24)),
        name: "Personal marker".into(),
        value: ValueSpec::Occurrence,
        pinned: false,
    };
    let definition = OwnerKind {
        kind: kind.clone(),
        archived: true,
        custom: true,
    };
    let definition_body = serde_json::to_string(&definition).unwrap();
    source
        .execute(
            "INSERT INTO ext_event_kinds VALUES('events',?1,?2)",
            rusqlite::params![kind.id, definition_body],
        )
        .unwrap();
    let event = StoredEvent {
        id: "a".repeat(32),
        extension_id: "events".into(),
        extension_name: "Events".into(),
        kind: kind.clone(),
        day: "2026-12-05".into(),
        at_ms: 1_796_083_200_000,
        value: EventValue::Occurrence,
    };
    let event_body = serde_json::to_string(&event).unwrap();
    source
        .execute(
            "INSERT INTO ext_events VALUES(?1,'events',?2)",
            rusqlite::params![event.id, event_body],
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("owners.sqlite");
    snapshot_file(&source, &path).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&target, &path).unwrap();
    let kept = |db: &Connection| {
        db.query_row(
            "SELECT body FROM ext_event_kinds WHERE ext='events'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap()
    };
    assert_eq!(kept(&target), definition_body);

    let corrupt = Connection::open(&path).unwrap();
    corrupt.execute("DELETE FROM ext_event_kinds", []).unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    let mut damaged = definition.clone();
    damaged.kind.value = ValueSpec::Scale;
    corrupt
        .execute(
            "INSERT INTO ext_event_kinds VALUES('events',?1,?2)",
            rusqlite::params![kind.id, serde_json::to_string(&damaged).unwrap()],
        )
        .unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(kept(&target), definition_body);
}

#[test]
fn suggestion_dismissal_is_restored_atomically() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    source
        .execute(
            "INSERT INTO ext_dismissals VALUES('subs','renewal:2026-12-05',1)",
            [],
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dismissals.sqlite");
    snapshot_file(&source, &path).unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&current, &path).unwrap();
    let dismissal = || {
        current
            .query_row("SELECT key FROM ext_dismissals WHERE ext='subs'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
    };
    assert_eq!(dismissal(), "renewal:2026-12-05");
    let corrupt = Connection::open(&path).unwrap();
    corrupt
        .execute("UPDATE ext_dismissals SET key=''", [])
        .unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(dismissal(), "renewal:2026-12-05");
}

#[test]
fn service_pair_backup_carries_exact_contract_and_refuses_tampered_scope() {
    use serde_json::json;
    let contract = json!({"id":"count","version":"1.0.0","label":"Count","input":[],"output":[{"name":"count","type":"integer"}]});
    let provider = json!({"manifest":{"id":"provider","name":"Provider","version":"1.0.0","api":"4","slots":[],"permissions":["publish-services"],"services":[contract.clone()]},"script":"export function callService(){return {count:1}}"});
    let dep = json!({"provider":"provider","services":[contract.clone()]});
    let reader = json!({"manifest":{"id":"reader","name":"Reader","version":"1.0.0","api":"4","slots":["extension-page"],"dependencies":[dep.clone()]},"script":"export function Page(){return null;}"});
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    source
        .execute(
            "INSERT INTO ext_packages VALUES('provider',?1),('reader',?2)",
            rusqlite::params![signed(&provider.to_string()), signed(&reader.to_string())],
        )
        .unwrap();
    source
        .execute(
            "INSERT INTO ext_pair_grants VALUES('reader','provider',?1,1)",
            [dep.to_string()],
        )
        .unwrap();
    source.execute_batch("INSERT INTO ext_state VALUES('provider',1),('reader',1); INSERT INTO ext_grants VALUES('provider','publish-services',0); INSERT INTO ext_audit VALUES('provider',1,'service-ran'); INSERT INTO ext_audit VALUES('provider',2,'service-failed');").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("services.sqlite");
    snapshot_file(&source, &path).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&target, &path).unwrap();
    let pair = |c: &Connection| -> (String, bool, bool) {
        c.query_row("SELECT body, granted, (SELECT granted FROM ext_grants WHERE ext='provider' AND permission='publish-services') FROM ext_pair_grants WHERE reader='reader' AND provider='provider'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap()
    };
    let original = pair(&target);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&original.0).unwrap(),
        dep
    );
    assert!(original.1);
    assert!(!original.2);
    // A dormant exact pair remains harmless while the provider's publish
    // permission is revoked; a changed contract cannot silently widen it.
    let mut changed = dep.clone();
    changed["services"][0]["version"] = json!("2.0.0");
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE ext_pair_grants SET body=?1", [changed.to_string()])
        .unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(pair(&target), original);
}

#[test]
fn pair_backups_validate_exact_declarations() {
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    let provider = signed(
        r#"{"manifest":{"id":"provider","name":"Provider","version":"1.0.0","api":"4","slots":["today-cards"],"permissions":["publish-facts"]},"script":"export function Contribution(){return null;} export function readFacts(){return [];}"}"#,
    );
    let reader = signed(
        r#"{"manifest":{"id":"reader","name":"Reader","version":"2.0.0","api":"4","slots":["today-cards"],"dependencies":[{"provider":"provider","facts":["total"]}]},"script":"export function Contribution(){return null;}"}"#,
    );
    current
        .execute(
            "INSERT INTO ext_packages VALUES('provider',?1),('reader',?2)",
            rusqlite::params![&provider, &reader],
        )
        .unwrap();
    let dep = r#"{"provider":"provider","facts":["total"]}"#;
    current
        .execute(
            "INSERT INTO ext_pair_grants VALUES('reader','provider',?1,0)",
            [dep],
        )
        .unwrap();
    current.execute_batch("INSERT INTO ext_state VALUES('provider',0),('reader',1); INSERT INTO ext_storage VALUES('reader','{\"kept\":true}'); INSERT INTO ext_grants VALUES('provider','publish-facts',0);").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pairs.sqlite");
    snapshot_file(&current, &path).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&target, &path).unwrap();
    let kept = |db: &Connection| -> (bool, bool, String) {
        (
            db.query_row(
                "SELECT granted FROM ext_pair_grants WHERE reader='reader'",
                [],
                |r| r.get(0),
            )
            .unwrap(),
            db.query_row(
                "SELECT enabled FROM ext_state WHERE ext='provider'",
                [],
                |r| r.get(0),
            )
            .unwrap(),
            db.query_row("SELECT body FROM ext_storage WHERE ext='reader'", [], |r| {
                r.get(0)
            })
            .unwrap(),
        )
    };
    assert_eq!(kept(&target), (false, false, r#"{"kept":true}"#.into()));
    let damaged = Connection::open(&path).unwrap();
    damaged
        .execute(
            "UPDATE ext_pair_grants SET body=?1",
            [r#"{"provider":"provider","facts":["other"]}"#],
        )
        .unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
    assert_eq!(kept(&target), kept(&current));
    damaged
        .execute("UPDATE ext_pair_grants SET body=?1,granted=2", [dep])
        .unwrap();
    assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
}

#[test]
fn hook_candidates_restore_only_with_exact_statement_rows_and_delete_atomically() {
    use navi_extensions::{ControlValue, HookSuggestion, StorageChange, StoredHookBatch};
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let day = "2026-12-05".parse::<jiff::civil::Date>().unwrap();
    let transaction = journal::spend(
        Entry {
            id: "hook-row".into(),
            at: day.at(12, 0, 0, 0),
            payee: "Shop".into(),
            note: String::new(),
            source: Source::Statement {
                provider: "ccb".into(),
                id: "receipt-1".into(),
            },
        },
        &Account::parse("资产:Card").unwrap(),
        &defaults::other_expense(),
        1200,
    )
    .unwrap();
    repository::save(&source, &transaction).unwrap();
    let row = crate::extension_host::hook_contract::exact_row(&transaction).unwrap();
    let receipt = "a".repeat(32);
    let package=signed(&serde_json::json!({"manifest":{"id":"hook","name":"Hook","version":"1.0.0","api":"4","slots":[],"permissions":["read-finance","import-hook"],"inputs":{"transactions_days":90},"import_committed":true},"script":"export function onImportCommitted(input){return {}}"}).to_string());
    source
        .execute("INSERT INTO ext_packages VALUES('hook',?1)", [package])
        .unwrap();
    source.execute_batch("INSERT INTO ext_state VALUES('hook',1); INSERT INTO ext_grants VALUES('hook','read-finance',1),('hook','import-hook',1);").unwrap();
    let batch = StoredHookBatch {
        version: "1.0.0".into(),
        rows: vec![row],
        suggestions: vec![HookSuggestion {
            key: "change".into(),
            title: "Change account?".into(),
            subtitle: "Only private data".into(),
            patch: vec![StorageChange {
                key: "account".into(),
                expected: None,
                value: ControlValue::Text("Card".into()),
            }],
        }],
    };
    let body = serde_json::to_string(&batch).unwrap();
    source
        .execute(
            "INSERT INTO ext_import_hook_batches VALUES('hook',?1,?2)",
            rusqlite::params![receipt, body],
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hooks.sqlite");
    snapshot_file(&source, &path).unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    current
        .pragma_update(None, "trusted_schema", false)
        .unwrap();
    restore_file(&current, &path).unwrap();
    let count = || {
        current
            .query_row("SELECT count(*) FROM ext_import_hook_batches", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap()
    };
    assert_eq!(count(), 1);
    let corrupt = Connection::open(&path).unwrap();
    corrupt
        .execute(
            "UPDATE ext_import_hook_batches SET body=json_set(body,'$.rows[0].minor',-1)",
            [],
        )
        .unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(count(), 1);
    repository::remove_confirmed(&current, &transaction).unwrap();
    assert_eq!(count(), 0);
    // A valid source can restore the dormant proposal, but older data
    // cannot resurrect pending receipt-bound suggestions.
    let path = dir.path().join("valid-hooks.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&current, &path).unwrap();
    assert_eq!(count(), 1);
}

fn assistant_session(id: &str) -> crate::features::assistant::persistence::Session {
    use crate::features::assistant::persistence::{
        Message, PendingAction, PendingKind, Role, Session, Status,
    };
    Session {
        id: id.into(),
        title: "Weekly review".into(),
        created_at_ms: 1,
        updated_at_ms: 2,
        messages: vec![Message {
            id: "user-1".into(),
            role: Role::User,
            text: "Remember I prefer vegetarian meals".into(),
            ..Message::default()
        }],
        history: vec![
            serde_json::json!({"kind":"user","role":"user","content":"Review","timestamp":1}),
        ],
        context_summary: None,
        status: Status::Running,
        model_target: Some("openai|example.invalid|model".into()),
        pending: vec![PendingAction {
            id: "proposal-1".into(),
            kind: PendingKind::Memory {
                rule: None,
                text: "Prefers vegetarian meals".into(),
            },
        }],
        action_outcomes: Vec::new(),
        ..Session::default()
    }
}

#[test]
fn assistant_thread_restore_keeps_membership_order_and_rejects_unowned_segments() {
    use crate::features::assistant::persistence as assistant;
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let destination = navi_storage::memory(MIGRATIONS).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("thread-backup.sqlite");
    let mut first = assistant_session("main-old");
    first.status = assistant::Status::Idle;
    let mut next = assistant_session("main-new");
    next.status = assistant::Status::Idle;
    next.created_at_ms = 3;
    next.updated_at_ms = 4;
    let mut topic = assistant_session("topic-segment");
    topic.status = assistant::Status::Idle;
    assistant::create_session(&source, &first).unwrap();
    assistant::append_segment(&source, assistant::MAIN_THREAD_ID, &next).unwrap();
    let topic_id = assistant::create_topic(&source, &topic).unwrap();
    let expected = assistant::threads(&source).unwrap();
    assert_eq!(
        crate::features::backup::contents::of(&source)
            .unwrap()
            .conversations,
        2
    );
    snapshot_file(&source, &path).unwrap();
    restore_file(&destination, &path).unwrap();
    assert_eq!(assistant::threads(&destination).unwrap(), expected);
    assert_eq!(
        crate::features::backup::contents::of(&destination)
            .unwrap()
            .conversations,
        2
    );
    assert_eq!(
        assistant::thread_segments(&destination, assistant::MAIN_THREAD_ID)
            .unwrap()
            .into_iter()
            .map(|h| h.id)
            .collect::<Vec<_>>(),
        [first.id.clone(), next.id.clone()]
    );
    assert_eq!(
        assistant::thread_for_session(&destination, &topic.id).unwrap(),
        Some(topic_id)
    );

    source
        .execute(
            "DELETE FROM assistant_thread_segments WHERE session_id=?1",
            [&next.id],
        )
        .unwrap();
    assert!(snapshot_file(&source, &dir.path().join("rejected.sqlite")).is_err());
    let broken = dir.path().join("unowned-segment.sqlite");
    navi_storage::snapshot(&source, &broken).unwrap();
    assert_eq!(
        restore_file(&destination, &broken),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(assistant::threads(&destination).unwrap(), expected);
    assert_eq!(
        assistant::session(&destination, &next.id).unwrap(),
        Some(next)
    );
}

#[test]
fn assistant_task_restore_retains_attempts_artifacts_and_rejects_forged_source() {
    use crate::features::assistant::persistence as assistant;
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let destination = navi_storage::memory(MIGRATIONS).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("task-backup.sqlite");
    let mut chat = assistant_session("task-segment");
    chat.status = assistant::Status::Idle;
    assistant::create_session(&source, &chat).unwrap();
    let task = assistant::start_run(
        &source,
        &assistant::RunStart {
            task_id: "backup-task".into(),
            thread_id: assistant::MAIN_THREAD_ID.into(),
            segment_id: chat.id.clone(),
            turn_id: chat.messages[0].id.clone(),
            run_id: "backup-run".into(),
            message_id: chat.messages[0].id.clone(),
            title: "Remember preference".into(),
            started_at_ms: 1,
            parent_task: None,
        },
    )
    .unwrap();
    assistant::register_artifact(
        &source,
        "backup-run",
        assistant::ArtifactKind::MemoryProposal,
        "proposal-1",
        "Remember preference",
        2,
    )
    .unwrap();
    assistant::finish_run(&source, "backup-run", assistant::RunStatus::Succeeded, 2).unwrap();
    chat.pending.clear();
    assistant::save_session(&source, &chat).unwrap();
    assistant::resolve_artifact(
        &source,
        &chat.id,
        "proposal-1",
        assistant::ArtifactStatus::Completed,
        3,
    )
    .unwrap();
    let expected = assistant::list_tasks_page(&source, None, 0, 10).unwrap();
    let artifacts = assistant::artifacts_for_task(&source, &task).unwrap();
    assert_eq!(artifacts[0].status, assistant::ArtifactStatus::Completed);
    snapshot_file(&source, &path).unwrap();
    restore_file(&destination, &path).unwrap();
    assert_eq!(
        assistant::list_tasks_page(&destination, None, 0, 10).unwrap(),
        expected
    );
    assert_eq!(
        assistant::artifacts_for_task(&destination, &task).unwrap(),
        artifacts
    );
    source
        .execute(
            "UPDATE assistant_artifacts SET message_id='forged-source'",
            [],
        )
        .unwrap();
    assert!(snapshot_file(&source, &dir.path().join("rejected-task.sqlite")).is_err());
    let corrupt = dir.path().join("corrupt-task.sqlite");
    navi_storage::snapshot(&source, &corrupt).unwrap();
    assert_eq!(
        restore_file(&destination, &corrupt),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(
        assistant::artifacts_for_task(&destination, &task).unwrap(),
        artifacts
    );
}

#[test]
fn model_task_receipt_restore_is_typed_and_atomic_without_runtime() {
    use crate::features::{
        assistant::{
            persistence as store,
            persistence::{Message, Role, Status},
        },
        extensions::{extension_model::ModelTaskReceipt, extension_proposal::ExtensionReceipt},
    };
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("receipt.sqlite");
    let task = serde_json::from_value(serde_json::json!({
        "id":"reflect","label":"Reflect","instructions":"Summarize.",
        "input":[{"name":"note","type":"text"}],
        "output":[{"name":"summary","type":"text"}],
        "max_output_tokens":128
    }))
    .unwrap();
    let mut chat = assistant_session("receipt-chat");
    chat.status = Status::Idle;
    chat.pending.clear();
    chat.messages.push(Message {
        id: "receipt".into(),
        role: Role::Tool,
        created_at_ms: 2,
        model_task_receipt: Some(ModelTaskReceipt {
            source: ExtensionReceipt {
                id: "model-task-probe".into(),
                name: "Review note".into(),
                version: "1.0.0".into(),
            },
            task,
            input: serde_json::from_value(serde_json::json!({"note":"A day"})).unwrap(),
            value: serde_json::from_value(serde_json::json!({"summary":"A good day"})).unwrap(),
            model: "fixture".into(),
        }),
        ..Message::default()
    });
    store::create_session(&source, &chat).unwrap();
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    let restored = store::session(&target, &chat.id).unwrap().unwrap();
    assert_eq!(
        restored.messages.last().unwrap().model_task_receipt,
        chat.messages.last().unwrap().model_task_receipt
    );
    let mut corrupt = serde_json::to_value(&restored).unwrap();
    corrupt["messages"][1]["model_task_receipt"]["value"]["summary"] = serde_json::json!(42);
    store::write_fixture_unchecked(&source, &corrupt).unwrap();
    let broken = dir.path().join("corrupt.sqlite");
    assert!(snapshot_file(&source, &dir.path().join("rejected.sqlite")).is_err());
    navi_storage::snapshot(&source, &broken).unwrap();
    assert!(restore_file(&target, &broken).is_err());
    assert_eq!(store::session(&target, &chat.id).unwrap(), Some(restored));
}

fn summarize_chat(chat: &mut crate::features::assistant::persistence::Session) {
    chat.history.push(serde_json::json!({
        "kind":"assistant","role":"assistant","content":[{"type":"text","text":"Review this proposal"}],
        "api":"openai-completions","provider":"navi-owned","model":"fixture",
        "usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"totalTokens":0,
            "cost":{"input":0.0,"output":0.0,"cacheRead":0.0,"cacheWrite":0.0,"total":0.0}},
        "stopReason":"stop","timestamp":2
    }));
    chat.context_summary = Some(
        navi_assistant::ContextSummary::new(
            &chat.history,
            2,
            "A vegetarian memory was proposed. The owner has not approved it.".into(),
        )
        .unwrap(),
    );
}

#[test]
fn scratch_sweep_reclaims_interrupted_files_without_touching_active_or_unrelated_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(SAFETY_DIR)).unwrap();
    let staged = dir.path().join("restore-media-3zZ897");
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("0"), b"photo").unwrap();
    let unrelated = dir.path().join("restore-media-a.keep");
    fs::create_dir(&unrelated).unwrap();
    for name in [
        "snapshot-123.sqlite",
        ".nwbk-1K2a4c",
        "safety-v1/.nwbk-Z2b37M",
        "snapshot-123.sqlite-wal",
        "restore-456.sqlite-shm",
        "restore-456.sqlite-journal",
        "snapshot-123.sqlite.keep",
        "restore-manual.sqlite",
        FILE,
    ] {
        fs::write(dir.path().join(name), b"fixture").unwrap();
    }
    let active = Scratch::new(dir.path(), "restore").unwrap();
    fs::write(&active.path, b"active").unwrap();
    let active_journal = active.path.with_extension("sqlite-journal");
    fs::write(&active_journal, b"active journal").unwrap();

    sweep_scratch(dir.path());
    assert!(staged.exists());
    assert!(active.path.exists());
    assert!(dir.path().join("snapshot-123.sqlite").exists());
    let active_path = active.path.clone();
    drop(active);
    assert!(!active_path.exists());
    assert!(!active_journal.exists());

    sweep_scratch(dir.path());
    assert!(!staged.exists());
    assert!(unrelated.exists());
    for name in [
        "snapshot-123.sqlite",
        ".nwbk-1K2a4c",
        "safety-v1/.nwbk-Z2b37M",
        "snapshot-123.sqlite-wal",
        "restore-456.sqlite-shm",
        "restore-456.sqlite-journal",
    ] {
        assert!(!dir.path().join(name).exists(), "{name}");
    }
    for name in ["snapshot-123.sqlite.keep", "restore-manual.sqlite", FILE] {
        assert_eq!(
            fs::read(dir.path().join(name)).unwrap(),
            b"fixture",
            "{name}"
        );
    }
}

#[test]
fn assistant_snapshot_restores_chats_and_memories_without_executing_proposals() {
    use crate::features::assistant::persistence as assistant;
    let dir = tempfile::tempdir().unwrap();
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let mut chat = assistant_session("source-chat");
    summarize_chat(&mut chat);
    let mut workspace = crate::features::assistant::studio::Workspace {
        pause_memory: true,
        ..Default::default()
    };
    use crate::features::assistant::studio::{Dimension, Link, Plan};
    workspace.plan = Some(Plan {
        title: "Weekly review".into(),
        steps: vec![Dimension::Category, Dimension::Sleep, Dimension::Merchant],
        period: "week".into(),
        currency: navi_finance::currency::Currency::CNY,
        spending: Default::default(),
        links: vec![Link {
            when: Default::default(),
            step: Dimension::Merchant,
            from: Dimension::Category,
        }],
        skipped: vec![],
        checkpoints: vec![
            serde_json::from_value(serde_json::json!({
                "source":"category","leader":null,"revision":vec![1;32]
            }))
            .unwrap(),
        ],
        anchor: Some("2026-11-27".parse().unwrap()),
        done: 1,
    });

    assistant::create_session(&source, &chat).unwrap();
    assistant::save_workspace(&source, assistant::MAIN_THREAD_ID, &workspace).unwrap();
    let memory = assistant::Memory {
        rule: None,
        preference: true,
        revision: "memory-revision".into(),
        valid_from: "2026-11-27".parse().unwrap(),
        id: "memory-1".into(),
        text: "Vegetarian".into(),
        thread: Some(assistant::MAIN_THREAD_ID.into()),
        through: Some("2026-12-03".parse().unwrap()),
        source_session: Some(chat.id.clone()),
        updated_at_ms: 3,
    };
    use crate::features::assistant::memory::model::Operation;
    let original = assistant::Memory {
        revision: "original".into(),
        text: "No red meat".into(),
        valid_from: "2026-10-01".parse().unwrap(),
        ..memory.clone()
    };
    assistant::append_memory(&source, None, &original, Operation::Create).unwrap();
    assistant::append_memory(&source, Some(&original), &memory, Operation::Revise).unwrap();
    source
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',70.0,1)",
            [],
        )
        .unwrap();
    let path = dir.path().join("snapshot.sqlite");
    snapshot_file(&source, &path).unwrap();
    assert_eq!(
        assistant::session(&source, &chat.id)
            .unwrap()
            .unwrap()
            .status,
        assistant::Status::Running
    );
    let destination = navi_storage::memory(MIGRATIONS).unwrap();
    assistant::create_session(&destination, &assistant_session("replaced-chat")).unwrap();
    restore_file(&destination, &path).unwrap();
    let mut expected = chat;
    expected.status = assistant::Status::Interrupted;
    assert_eq!(assistant::sessions(&destination).unwrap(), [expected]);
    assert_eq!(
        assistant::workspace(&destination, assistant::MAIN_THREAD_ID).unwrap(),
        workspace
    );
    assert_eq!(
        assistant::memory_history(&destination, &memory.id).unwrap()[1].memory,
        original
    );
    assert_eq!(assistant::memories(&destination).unwrap(), [memory]);
    assert_eq!(
        destination
            .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
            .unwrap(),
        70.0
    );
}

#[test]
fn invalid_superseded_memory_aborts_restore_before_live_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid-history.sqlite");
    let source = navi_storage::open(&path, MIGRATIONS).unwrap();
    source.execute_batch("INSERT INTO assistant_memory_versions(memory_id,version,operation,schema_version,body)
        VALUES ('m',1,'create',1,json_object('id','m','revision','a','text','','updated_at_ms',1,'valid_from','2026-01-01')),
               ('m',2,'revise',1,json_object('id','m','revision','b','text','valid','updated_at_ms',2,'valid_from','2026-02-01'));").unwrap();
    drop(source);
    let destination = navi_storage::memory(MIGRATIONS).unwrap();
    destination
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',70.0,1)",
            [],
        )
        .unwrap();
    assert!(restore_file(&destination, &path).is_err());
    assert_eq!(
        crate::features::backup::contents::of(&destination)
            .unwrap()
            .weights,
        1
    );
}

#[test]
fn malformed_context_summary_backup_changes_neither_records_nor_conversations() {
    use crate::features::assistant::persistence as assistant;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid-summary.sqlite");
    let source = navi_storage::open(&path, MIGRATIONS).unwrap();
    let mut chat = assistant_session("summarized-chat");
    summarize_chat(&mut chat);
    assistant::create_session(&source, &chat).unwrap();
    source
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',70.0,1)",
            [],
        )
        .unwrap();
    let destination = navi_storage::memory(MIGRATIONS).unwrap();
    let kept = assistant_session("kept-chat");
    assistant::create_session(&destination, &kept).unwrap();
    destination
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',80.0,1)",
            [],
        )
        .unwrap();

    let original = serde_json::to_value(&chat).unwrap();
    let mut bad_digest = original.clone();
    bad_digest["context_summary"]["source_hash"] = serde_json::json!("0".repeat(64));
    let mut changed_prefix = original.clone();
    changed_prefix["history"][0]["content"] = serde_json::json!("Different request");
    let mut invalid_boundary = original.clone();
    invalid_boundary["context_summary"]["covered_messages"] = serde_json::json!(99);
    let mut oversized_summary = original.clone();
    oversized_summary["context_summary"]["text"] = serde_json::json!("界".repeat(4_001));
    let mut unknown_authority = original;
    unknown_authority["context_summary"]["approved"] = serde_json::json!(true);
    for invalid in [
        bad_digest,
        changed_prefix,
        invalid_boundary,
        oversized_summary,
        unknown_authority,
    ] {
        assistant::write_fixture_unchecked(&source, &invalid).unwrap();
        assert_eq!(
            restore_file(&destination, &path),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(
            assistant::sessions(&destination).unwrap(),
            std::slice::from_ref(&kept)
        );
        assert_eq!(
            destination
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            80.0
        );
        assert!(assistant::memories(&destination).unwrap().is_empty());
    }
}

#[test]
fn malformed_structured_proposal_restore_is_atomic() {
    use crate::features::assistant::persistence as assistant;
    let dir = tempfile::tempdir().unwrap();
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let mut corrupt = serde_json::to_value(assistant_session("bad-chat")).unwrap();
    corrupt["pending"][0]["kind"] = serde_json::json!({
        "kind":"records","proposal":{"text":"Weight","records":[{"kind":"weight","day":"2026-11-27","weight_kg":-1}]}
    });
    assistant::write_fixture_unchecked(&source, &corrupt).unwrap();
    let path = dir.path().join("bad.sqlite");
    // Use SQLite's snapshot without app validation to represent a corrupt backup.
    navi_storage::snapshot(&source, &path).unwrap();
    let destination = navi_storage::memory(MIGRATIONS).unwrap();
    let kept = assistant_session("kept-chat");
    assistant::create_session(&destination, &kept).unwrap();
    destination
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',70.0,1)",
            [],
        )
        .unwrap();
    assert!(matches!(
        restore_file(&destination, &path),
        Err(RestoreError::Unreadable)
    ));
    assert_eq!(assistant::sessions(&destination).unwrap(), [kept]);
    assert_eq!(
        destination
            .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
            .unwrap(),
        70.0
    );
}

#[test]
fn corrupt_assistant_backup_changes_neither_business_data_nor_chat() {
    use crate::features::assistant::persistence as assistant;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("corrupt.sqlite");
    let source = navi_storage::open(&path, MIGRATIONS).unwrap();
    assistant::create_session(&source, &assistant_session("backup-chat")).unwrap();
    source
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',70.0,1)",
            [],
        )
        .unwrap();
    let mut corrupt = serde_json::to_value(assistant_session("backup-chat")).unwrap();
    corrupt["pending"][0]["kind"]["text"] = serde_json::json!("");
    assistant::write_fixture_unchecked(&source, &corrupt).unwrap();
    let destination = navi_storage::memory(MIGRATIONS).unwrap();
    let chat = assistant_session("kept-chat");
    assistant::create_session(&destination, &chat).unwrap();
    destination
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',80.0,1)",
            [],
        )
        .unwrap();
    assert_eq!(
        restore_file(&destination, &path),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(assistant::sessions(&destination).unwrap(), [chat]);
    assert_eq!(
        destination
            .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
            .unwrap(),
        80.0
    );
    corrupt["pending"][0]["kind"]["text"] = serde_json::json!("Vegetarian");
    corrupt["history"][0]["kind"] = serde_json::json!("invalid-message");
    assistant::write_fixture_unchecked(&source, &corrupt).unwrap();
    assert_eq!(
        restore_file(&destination, &path),
        Err(RestoreError::Unreadable),
        "malformed provider replay history is rejected before any replacement"
    );
    assert_eq!(
        assistant::sessions(&destination).unwrap()[0].id,
        "kept-chat"
    );
    assert_eq!(
        destination
            .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
            .unwrap(),
        80.0
    );
}

#[test]
#[ignore = "run npm --prefix tool/backup-converter run roundtrip"]
fn restore_converted_03172() {
    use crate::infrastructure::backup::format;

    let old = include_bytes!("../../../../../tool/tests/fixtures/synthetic-0.31.72.nwbk");
    assert!(format::open(old, "synthetic baseline").is_err());
    let bytes = fs::read(std::env::var_os("NW_CONVERTED_BACKUP").unwrap()).unwrap();
    let (header, bundle) = format::open(&bytes, "synthetic baseline").unwrap();
    assert_eq!(header.schema, 1);
    assert_eq!(bundle.photos.len(), 3);

    let dest = navi_storage::memory(MIGRATIONS).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("converted.sqlite");
    fs::write(&path, &bundle.database).unwrap();
    let photos = bundle
        .photos
        .into_iter()
        .map(|(name, _)| (name.clone(), name))
        .collect();
    restore_file_with_photos(&dest, &path, &photos).unwrap();

    assert_eq!(
        navi_finance::repository::transactions(&dest).unwrap(),
        [spending("backup", 4150)]
    );
    let contents = crate::features::backup::contents::of(&dest).unwrap();
    assert_eq!(contents.accounts, 1);
    navi_finance::repository::ensure_defaults(&dest).unwrap();
    assert_eq!(
        crate::features::backup::contents::of(&dest).unwrap(),
        contents
    );
    assert_eq!(contents.weights, 2);
    assert_eq!(contents.conversations, 1);
    assert_eq!(
        crate::features::assistant::persistence::photo_names(&dest)
            .unwrap()
            .len(),
        3
    );
    let count = |sql: &str| dest.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT count(*) FROM scale_measurements"), 1);
    assert_eq!(count("SELECT count(*) FROM assistant_proposals"), 1);
    assert_eq!(count("SELECT count(*) FROM capture_drafts"), 1);
    assert_eq!(count("SELECT count(*) FROM ext_events"), 1);
    assert_eq!(count("SELECT count(*) FROM ext_packages"), 0);
    assert_eq!(count("SELECT count(*) FROM ext_grants"), 0);
}

fn spending(id: &str, amount: i64) -> navi_finance::journal::Transaction {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
    };
    journal::spend(
        Entry {
            id: id.into(),
            at: jiff::civil::date(2026, 11, 14).at(12, 0, 0, 0),
            payee: "Lunch".into(),
            note: String::new(),
            source: Source::Manual,
        },
        &Account::parse("资产:现金").unwrap(),
        &defaults::expense("餐饮"),
        amount,
    )
    .unwrap()
}

#[test]
fn explicit_purposes_roundtrip_with_archives_and_history() {
    use navi_finance::{account::AccountPurpose, repository};
    let dir = tempfile::tempdir().unwrap();
    let old_source = dir.path().join("accounts.sqlite");
    let entry = spending("old", 3150);
    let own = entry.own_postings().next().unwrap().account.clone();
    let old = navi_storage::open(&old_source, MIGRATIONS).unwrap();
    repository::save(&old, &entry).unwrap();
    drop(old);
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&current, &old_source).unwrap();
    assert!(repository::archived_accounts(&current).unwrap().is_empty());
    assert!(repository::account_purposes(&current).unwrap().is_empty());
    repository::set_account_purpose(&current, &own, Some(AccountPurpose::Wallet)).unwrap();
    repository::set_account_archived(&current, &own, true).unwrap();

    let backup = dir.path().join("archive.sqlite");
    snapshot_file(&current, &backup).unwrap();
    repository::set_account_archived(&current, &own, false).unwrap();
    repository::set_account_purpose(&current, &own, Some(AccountPurpose::Bank)).unwrap();
    restore_file(&current, &backup).unwrap();
    assert_eq!(
        repository::account_purposes(&current).unwrap()[&own],
        AccountPurpose::Wallet
    );
    assert_eq!(
        repository::archived_accounts(&current).unwrap().as_slice(),
        std::slice::from_ref(&own)
    );
    assert_eq!(
        repository::transactions(&current).unwrap().as_slice(),
        std::slice::from_ref(&entry)
    );

    let invalid = Connection::open(&backup).unwrap();
    invalid
        .execute(
            "UPDATE finance_accounts SET purpose='loan' WHERE name=?1",
            [own.as_str()],
        )
        .unwrap();
    assert_eq!(
        restore_file(&current, &backup),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(
        repository::account_purposes(&current).unwrap()[&own],
        AccountPurpose::Wallet
    );
    invalid
        .execute(
            "UPDATE finance_accounts SET purpose='wallet' WHERE name=?1",
            [own.as_str()],
        )
        .unwrap();
    let category = entry
        .postings
        .iter()
        .find(|p| !p.account.is_cash())
        .unwrap();
    invalid
        .execute(
            "UPDATE finance_archived_accounts SET account=?1",
            [category.account.as_str()],
        )
        .unwrap();
    drop(invalid);
    assert_eq!(
        restore_file(&current, &backup),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(repository::archived_accounts(&current).unwrap(), [own]);
    assert_eq!(repository::transactions(&current).unwrap(), [entry]);
}

// Seed a pre-v12 journal without relying on the current writer.
fn seed_old_payment(backup: &Connection, original: &navi_finance::journal::Transaction) {
    backup
        .execute(
            "INSERT INTO finance_transactions(id,at,payee,note,source) VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![
                original.id,
                original.at.to_string(),
                original.payee,
                original.note,
                serde_json::to_string(&original.source).unwrap()
            ],
        )
        .unwrap();
    for (index, posting) in original.postings.iter().enumerate() {
        backup
            .execute(
                "INSERT INTO finance_accounts(name) VALUES(?1)",
                [posting.account.as_str()],
            )
            .unwrap();
        backup
            .execute(
                "INSERT INTO finance_postings VALUES(?1,?2,?3,?4)",
                rusqlite::params![
                    original.id,
                    index as i64,
                    posting.account.as_str(),
                    posting.amount
                ],
            )
            .unwrap();
    }
}

#[test]
fn refund_links_migrate_and_restore_only_within_the_purchase_amount() {
    use navi_finance::{import::refunds, repository};
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("refunds.sqlite");
    let mut backup = navi_storage::open(&source, &MIGRATIONS[..3]).unwrap();
    let original = spending("purchase", 3150);
    seed_old_payment(&backup, &original);
    migrate(&mut backup).unwrap();
    assert_eq!(
        repository::transactions(&backup).unwrap().as_slice(),
        std::slice::from_ref(&original)
    );
    let mut marked = original;
    marked.expense_type = navi_finance::journal::ExpenseType::Fixed;
    marked.category_corrected = true;
    repository::save(&backup, &marked).unwrap();
    let add_refund = |id: &str, amount| {
        let mut refund = spending(id, amount);
        for p in &mut refund.postings {
            p.amount = -p.amount;
        }
        repository::save(&backup, &refund).unwrap();
        backup
            .execute("INSERT INTO finance_refunds VALUES(?1,'purchase')", [id])
            .unwrap();
    };
    add_refund("partial", 800);
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&current, &source).unwrap();
    assert!(
        repository::transactions(&current)
            .unwrap()
            .contains(&marked)
    );
    assert_eq!(refunds::returned(&current).unwrap()["purchase"], 800);
    let before = repository::transactions(&current).unwrap();
    add_refund("excess", 2351);
    assert_eq!(
        restore_file(&current, &source),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(repository::transactions(&current).unwrap(), before);
    assert_eq!(refunds::returned(&current).unwrap()["purchase"], 800);
}

#[test]
fn financial_restore_replaces_both_domains_and_rejects_unbalanced_backup() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("both.sqlite");
    let backup = navi_storage::open(&source, MIGRATIONS).unwrap();
    navi_finance::repository::save(&backup, &spending("backup", 4150)).unwrap();
    let check = navi_finance::repository::BalanceCheck {
        id: "verified".into(),
        account: spending("backup", 4150)
            .own_postings()
            .next()
            .unwrap()
            .account
            .clone(),
        day: jiff::civil::date(2026, 11, 14),
        actual: -4150,
        checked_at: jiff::civil::date(2026, 11, 14).at(16, 0, 0, 0),
    };
    navi_finance::repository::confirm_balance(&backup, &check, -4150).unwrap();
    backup
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES ('2026-11-14', 70.0, 1)",
            [],
        )
        .unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    navi_finance::repository::save(&current, &spending("current", 3150)).unwrap();
    current
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES ('2026-11-14', 80.0, 1)",
            [],
        )
        .unwrap();
    backup
        .execute("UPDATE finance_postings SET amount=1 WHERE position=0", [])
        .unwrap();
    assert_eq!(
        restore_file(&current, &source),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(
        navi_finance::repository::transactions(&current).unwrap(),
        [spending("current", 3150)]
    );
    assert_eq!(
        current
            .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
            .unwrap(),
        80.0
    );
    navi_finance::repository::save(&backup, &spending("backup", 4150)).unwrap();
    drop(backup);
    restore_file(&current, &source).unwrap();
    assert_eq!(
        navi_finance::repository::balance_checks(&current).unwrap(),
        vec![check]
    );
    assert_eq!(
        navi_finance::repository::transactions(&current).unwrap(),
        [spending("backup", 4150)]
    );
    assert_eq!(
        current
            .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
            .unwrap(),
        70.0
    );
}

#[test]
fn upgrading_and_restoring_keeps_account_plans_without_creating_payments() {
    use navi_finance::{account::Account, plans, repository};
    let mut source = navi_storage::memory(&MIGRATIONS[..20]).unwrap();
    let cash = Account::parse("资产:Wallet").unwrap();
    let card = Account::parse("负债:Card").unwrap();
    for account in [&cash, &card] {
        repository::create_account(&source, account).unwrap();
    }
    migrate(&mut source).unwrap();
    assert!(plans::load(&source).unwrap().is_empty());
    let reserve = plans::Plan {
        terms: plans::Terms::Reserve { minor: 10_000 },
        funding: None,
    };
    let bill = plans::Plan {
        terms: plans::Terms::Card {
            statement_day: 24,
            due_day: 15,
        },
        funding: Some(cash.clone()),
    };
    plans::save(&source, &cash, Some(&reserve)).unwrap();
    plans::save(&source, &card, Some(&bill)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("account-plans.sqlite");
    snapshot_file(&source, &path).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&target, &path).unwrap();
    let expected = plans::Plans::from([(cash, reserve), (card, bill)]);
    assert_eq!(plans::load(&target).unwrap(), expected);
    assert!(repository::transactions(&target).unwrap().is_empty());

    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE finance_account_plans SET terms='{}' WHERE funding IS NOT NULL",
            [],
        )
        .unwrap();
    assert!(restore_file(&target, &path).is_err());
    assert_eq!(plans::load(&target).unwrap(), expected);
}

#[test]
fn account_identity_survives_upgrade_rename_and_portable_restore() {
    use navi_finance::{account::Account, repository};
    let mut source = navi_storage::memory(&MIGRATIONS[..21]).unwrap();
    let first = Account::parse("资产:Old bank").unwrap();
    let renamed = Account::parse("资产:New bank").unwrap();
    repository::create_account(&source, &first).unwrap();
    migrate(&mut source).unwrap();
    let tx = source.transaction().unwrap();
    repository::rename_account(&tx, &first, &renamed).unwrap();
    repository::create_account(&tx, &first).unwrap();
    tx.commit().unwrap();
    let expected = repository::account_references(&source).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("references.sqlite");
    snapshot_file(&source, &path).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(repository::account_references(&target).unwrap(), expected);
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE finance_accounts SET reference='负债:Wrong type' WHERE name=?1",
            [renamed.as_str()],
        )
        .unwrap();
    assert!(restore_file(&target, &path).is_err());
    assert_eq!(repository::account_references(&target).unwrap(), expected);
}

#[test]
fn holdings_restore_keeps_prices_and_rejects_trade_ledger_mismatch() {
    use navi_finance::{
        holdings::{Kind, Quote, Security, Trade, store},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("holdings.sqlite");
    let backup = navi_storage::open(&source, MIGRATIONS).unwrap();
    let day = jiff::civil::date(2026, 11, 15);
    let security = Security::new("etf", "ETF").unwrap();
    store::add_trade(
        &backup,
        Some(&security),
        &Trade {
            id: "opening".into(),
            security: security.id.clone(),
            at: day.at(12, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 100_000_000,
            price: 4_000_000,
            amount: 0,
            fee: 0,
            cash: None,
        },
        day,
    )
    .unwrap();
    store::set_quote(
        &backup,
        &Quote {
            security: security.id.clone(),
            day,
            price: 5_000_000,
        },
        day,
    )
    .unwrap();
    let split_day = day.tomorrow().unwrap();
    let expected = store::add_trade(
        &backup,
        None,
        &Trade {
            id: "split".into(),
            security: security.id.clone(),
            at: split_day.at(12, 0, 0, 0),
            kind: navi_finance::holdings::ShareChange::Split.into(),
            quantity: 100_000_000,
            price: 0,
            amount: 0,
            fee: 0,
            cash: None,
        },
        split_day,
    )
    .unwrap();
    let binding = navi_finance::catalog::SecurityBinding {
        security: security.id.clone(),
        market: "cn_a".into(),
        symbol: "510300".into(),
        currency: "CNY".into(),
    };
    navi_finance::catalog::bind(&backup, &binding).unwrap();
    let quote = navi_finance::market::MarketQuote {
        security: security.id.clone(),
        symbol: "510300.SH".into(),
        currency: "CNY".into(),
        provider: "tencent".into(),
        price: 6_000_000,
        observed_at: "2026-11-13T07:00:00Z".parse().unwrap(),
        fetched_at: "2026-11-13T07:01:00Z".parse().unwrap(),
        previous_close_only: false,
    };
    navi_finance::market::save(&backup, &quote, jiff::Timestamp::now()).unwrap();
    let rate = navi_finance::currency::FxRate {
        currency: navi_finance::currency::Currency::USD,
        day,
        rate: 7_000_000,
        source: "manual".into(),
    };
    navi_finance::currency::save_rate(&backup, &rate).unwrap();
    let report = navi_finance::statement::Report {
        provider: navi_finance::statement::Provider::Extension(
            navi_finance::statement::ExtensionProvider::canonical(
                "statement-importers",
                "Statements".into(),
                "1.3.0".into(),
                navi_finance::statement::CanonicalSource::CmbCredit,
            )
            .unwrap(),
        ),
        rows: vec![navi_finance::statement::Row {
            line: Some(3),
            at: "2026-07-02T00:00:00".parse().unwrap(),
            has_time: false,
            description: "晚餐".into(),
            payee: Some("晚餐".into()),
            item: None,
            provider_type: None,
            payment_method: Some("招商银行信用卡(1234)".into()),
            amount: -6800,
            currency: "CNY".into(),
            kind: navi_finance::statement::Kind::Expense,
            category_hint: None,
            reference: None,
        }],
        issues: Vec::new(),
        candidates: 1,
    };
    let mut prepared = navi_finance::import::store::read_parsed(
        "card.txt",
        report,
        repository::rules(&backup).unwrap(),
        repository::transactions(&backup).unwrap(),
    )
    .unwrap();
    navi_finance::import::store::keep_prepared(&backup, &mut prepared).unwrap();
    let import = prepared.draft;
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&current, &source).unwrap();
    assert_eq!(
        navi_finance::currency::rates(&current).unwrap().as_slice(),
        std::slice::from_ref(&rate)
    );
    assert_eq!(
        navi_finance::catalog::bindings(&current).unwrap(),
        [binding]
    );
    assert_eq!(
        navi_finance::market::load(&current).unwrap().as_slice(),
        std::slice::from_ref(&quote)
    );
    assert_eq!(
        navi_finance::import::store::active(&current).unwrap(),
        Some(import)
    );
    let restored = store::load(&current).unwrap();
    assert_eq!(restored, expected.book);
    let after = restored.position(&security, split_day).unwrap();
    assert_eq!((after.quantity, after.value), (200_000_000, Some(50_000)));
    assert_eq!(expected.entries.len(), 1);
    assert_eq!(
        repository::transactions(&current).unwrap(),
        expected.entries
    );
    assert_eq!(
        expected
            .book
            .overview_with_rates(&expected.entries, day, &[])
            .unwrap()
            .snapshot
            .net,
        50000
    );
    backup
        .execute("UPDATE finance_fx_rates SET currency='EUR'", [])
        .unwrap();
    assert_eq!(
        restore_file(&current, &source),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(navi_finance::currency::rates(&current).unwrap(), [rate]);
    backup
        .execute("UPDATE finance_fx_rates SET currency='USD'", [])
        .unwrap();
    backup
        .execute("UPDATE finance_market_quotes SET currency='USD'", [])
        .unwrap();
    assert_eq!(
        restore_file(&current, &source),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(navi_finance::market::load(&current).unwrap(), [quote]);
    backup
        .execute("UPDATE finance_market_quotes SET currency='CNY'", [])
        .unwrap();
    backup
        .execute("UPDATE finance_trades SET quantity=200000000", [])
        .unwrap();
    assert_eq!(
        restore_file(&current, &source),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(store::load(&current).unwrap(), expected.book);
    assert_eq!(
        repository::transactions(&current).unwrap(),
        expected.entries
    );
}

#[test]
fn export_rejects_an_unbalanced_ledger_before_sealing() {
    let dir = tempfile::tempdir().unwrap();
    let db = navi_storage::memory(MIGRATIONS).unwrap();
    navi_finance::repository::save(&db, &spending("purchase", 3150)).unwrap();
    db.execute(
        "UPDATE finance_postings SET amount=amount+1 WHERE position=0",
        [],
    )
    .unwrap();
    assert_eq!(
        snapshot_file(&db, &dir.path().join("invalid.sqlite")),
        Err(SnapshotError::Invalid)
    );
    let amount: i64 = db
        .query_row("SELECT sum(amount) FROM finance_postings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(amount, 1, "preflight must not repair live data");
}

#[test]
fn snapshots_empty_public_caches_and_keep_the_records() {
    // Leave a full day before now: the fixture fetches the bar at 01:00
    // on the following day, which must not be in the future before 01:00 UTC.
    // Quotes and bars only make sense on trading days.
    let mut day = jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date()
        .checked_sub(jiff::Span::new().days(2))
        .unwrap();
    while matches!(
        day.weekday(),
        jiff::civil::Weekday::Saturday | jiff::civil::Weekday::Sunday
    ) {
        day = day.checked_sub(jiff::Span::new().days(1)).unwrap();
    }
    let connection = navi_storage::memory(MIGRATIONS).unwrap();
    connection
        .execute(
            "INSERT INTO finance_accounts (name) VALUES ('资产:现金'),('资产:持仓·sec1')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO finance_securities (id,name,name_key,account) VALUES ('sec1','ETF','etf','资产:持仓·sec1')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO finance_quotes (security,day,price) VALUES ('sec1', ?1, 4500000)",
            [day.to_string()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO finance_security_bindings (security,market,symbol,currency) VALUES ('sec1','cn_a','510300','CNY')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO finance_market_quotes (security,symbol,currency,provider,price,observed_at,fetched_at,previous_close_only,day)
             VALUES ('sec1','510300.SH','CNY','tencent',5000000,?1,?1,0,?2)",
            rusqlite::params![format!("{day}T07:00:00Z"), day.to_string()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO finance_daily_bars (market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at,received_at)
             VALUES ('cn_a','510300.SH','CNY','tencent_raw',?1,4900000,5200000,4800000,5100000,12345,?2,?2)",
            rusqlite::params![
                day.to_string(),
                format!(
                    "{}T01:00:00Z",
                    day.checked_add(jiff::Span::new().days(1)).unwrap()
                )
            ],
        )
        .unwrap();
    match navi_finance::repository::validate(&connection) {
        Ok(()) => {}
        Err(error) => panic!("seed is invalid: {error}"),
    }
    let catalog =
        include_str!("../../../../../tool/asset_catalog/tests/fixtures/catalog-sample.ndjson");
    navi_finance::catalog::install(&connection, catalog).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.sqlite");
    snapshot_file(&connection, &path).unwrap();
    let copy = Connection::open(&path).unwrap();
    let count = |table: &str| -> i64 {
        copy.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
    };
    assert_eq!(
        count("finance_market_quotes"),
        0,
        "market quotes are caches"
    );
    assert_eq!(count("finance_daily_bars"), 0, "daily bars are caches");
    assert_eq!(count("securities_catalog"), 0, "the catalog is a cache");
    assert_eq!(
        count("finance_security_bindings"),
        1,
        "owner-selected bindings are records"
    );
    assert_eq!(count("finance_quotes"), 1, "manual prices are records");
    drop(copy);
    restore_file(&connection, &path).unwrap();
    let installed = navi_finance::catalog::current(&connection)
        .unwrap()
        .unwrap();
    assert_eq!(installed.header.count, 45);
}

#[test]
fn scale_backup_excludes_reviews_restores_provenance_and_rejects_tampering() {
    use navi_health::{
        bodycomp::Sex,
        measurement::{Measurement, UserProfile},
    };
    let c = navi_storage::memory(MIGRATIONS).unwrap();
    let measurement = Measurement::from_evidence(
        58_050,
        Some(517.0),
        &UserProfile {
            height_cm: 170,
            age_years: 23,
            sex: Sex::Male,
        },
        navi_health::bodycomp::Algorithm::Segal,
    )
    .unwrap();
    let preview = crate::features::health::measurements::Preview {
        source: crate::features::health::measurements::test_source(),
        session_id: "1".repeat(32),
        token: "2".repeat(32),
        day: "2026-11-18".parse().unwrap(),
        measured_at_ms: 1,
        device: crate::features::health::measurements::Device {
            id: "device".into(),
            name: "AFU-WL".into(),
        },
        measurement,
        existing_kg: None,
    };
    c.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-18',58.1,1)",
        [],
    )
    .unwrap();
    let body = serde_json::to_string(preview.measurement.metrics.as_ref().unwrap()).unwrap();
    c.execute(
        "INSERT INTO body_metrics VALUES('2026-11-18',?1,1)",
        [&body],
    )
    .unwrap();
    let body = serde_json::json!({"preview":preview,"confirmed_at_ms":2}).to_string();
    c.execute(
        "INSERT INTO scale_measurements VALUES('2026-11-18',?1,?2)",
        rusqlite::params![preview.session_id, body],
    )
    .unwrap();
    c.execute(
        "INSERT INTO scale_drafts VALUES('private-review','private-token')",
        [],
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scale.sqlite");
    snapshot_file(&c, &path).unwrap();
    let copy = Connection::open(&path).unwrap();
    assert_eq!(
        copy.query_row("SELECT count(*) FROM scale_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        copy.query_row("SELECT count(*) FROM weight_revisions", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        c.query_row("SELECT count(*) FROM scale_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1,
        "snapshot leaves current review untouched"
    );
    assert!(store::validate(&copy).is_ok());
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    current
        .execute(
            "INSERT INTO scale_drafts VALUES('current-review','current-token')",
            [],
        )
        .unwrap();
    restore_file(&current, &path).unwrap();
    assert_eq!(
        current
            .query_row("SELECT count(*) FROM scale_measurements", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        current
            .query_row("SELECT count(*) FROM scale_drafts", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0,
        "restore invalidates old reviews atomically"
    );
    copy.execute("UPDATE weights SET kg=80.0", []).unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(
        current
            .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
            .unwrap(),
        58.1
    );
}

#[test]
fn assistant_edits_migrate_with_pins_previews_signed_refunds_and_byte_counts() {
    use crate::features::assistant::persistence as assistant;
    use serde_json::{Value, json};

    let mut db = navi_storage::memory(&MIGRATIONS[..9]).unwrap();
    assistant::write_fixture_unchecked(&db, &json!(assistant_session("old"))).unwrap();
    db.execute(
        "INSERT INTO assistant_thread_segments VALUES ('assistant:main','old',0)",
        [],
    )
    .unwrap();
    let original: String = db
        .query_row("SELECT body FROM assistant_composers", [], |r| r.get(0))
        .unwrap();
    let before = json!({"scope":{"title":"午餐"},"prompt":"查本周","version":1});
    let next = json!({"scope":{"title":"午餐"},"prompt":"对比上周"});
    let mut composer: Value = serde_json::from_str(&original).unwrap();
    composer["workspace"]["pause_memory"] = json!(true);
    composer["workspace"]["outbox"] = json!([{"id":"queued","text":"Check lunch","mode":"After"}]);
    composer["workspace"]["skill_scope"] = json!({"title":"午餐"});
    composer["workspace"]["skills"] = json!([next, before]);
    composer["workspace"]["today_skill"] = json!(1);
    let body = composer.to_string();
    db.execute("UPDATE assistant_composers SET body=?1", [&body])
        .unwrap();
    let mut delta = body.len() as i64 - original.len() as i64;
    let original: String = db
        .query_row(
            "SELECT body FROM assistant_messages WHERE position=0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut request: Value = serde_json::from_str(&original).unwrap();
    request["skill_scope"] = json!({"title":"午餐","tools":["read_records"]});
    request["turn_context"] = json!({"memories":[],"skip_search":true,"notes":[]});
    let body = request.to_string();
    delta += body.len() as i64 - original.len() as i64;
    db.execute(
        "UPDATE assistant_messages SET body=?1 WHERE position=0",
        [&body],
    )
    .unwrap();
    let mut refund = crate::features::dining::tests::payment("2026-12-05".parse().unwrap());
    for p in &mut refund.postings {
        p.amount = -p.amount;
    }
    let mut skill = before;
    skill.as_object_mut().unwrap().remove("version");
    for (i, exhibit) in [
        json!({"Edit":{"rows":[refund],"category":"支出:购物","committed":["p"]}}),
        json!({"Edit":{"rows":[refund],"category":"支出:购物","committed":null}}),
        json!({"SkillChange":{"before":skill,"version":1,"next":{"scope":{"title":"午餐"},"prompt":"列出明细"},"reason":"看明细"}}),
        json!({"Edit":{"rows":[refund],"category":"支出:购物","committed":[]}}),
        json!({"Edit":{"rows":[refund],"category":"支出:购物","committed":["p"],"undone_at_ms":52}}),
    ].into_iter().enumerate() {
        let mut message = serde_json::to_value(assistant::Message {
            id: format!("tool-{i}"), role: assistant::Role::Tool, text: "核对".into(), ..Default::default()
        }).unwrap();
        if i == 0 {
            message["skill_scope"] = Value::Null;
        }
        message["exhibit"] = exhibit;
        let body = message.to_string();
        delta += body.len() as i64;
        db.execute("INSERT INTO assistant_messages VALUES ('old',?1,?2)", rusqlite::params![i as i64 + 1, body]).unwrap();
    }
    db.execute(
        "UPDATE assistant_sessions SET stored_bytes=stored_bytes+?1",
        [delta],
    )
    .unwrap();
    migrate(&mut db).unwrap();
    // Hydration verifies both the byte ledger and each typed before/after pair.
    let session = assistant::session(&db, "old").unwrap().unwrap();
    let edits = serde_json::to_value(&session.messages).unwrap();
    assert_eq!(edits[0]["skill"], json!({"title":"午餐"}));
    assert!(session.messages[1].skill.is_none());
    assert_eq!(edits[0]["turn_context"].get("excluded"), Some(&Value::Null));
    assert_eq!(session.context.skill.unwrap().title, "午餐");
    assert_eq!(
        edits[3]["exhibit"]["SkillChange"]["before"]["title"],
        "午餐"
    );
    let applied = &edits[1]["exhibit"]["Edit"];
    assert_eq!(
        applied["receipt"],
        json!({"state":"completed","selected":["transaction:p"]})
    );
    assert_eq!(applied["rows"][0]["before"]["Transaction"], json!(refund));
    assert_eq!(applied["rows"][0]["patch"]["category"], "支出:购物");
    assert_eq!(edits[2]["exhibit"]["Edit"]["receipt"]["state"], "pending");
    assert_eq!(edits[4]["exhibit"]["Edit"]["receipt"]["state"], "dismissed");
    assert_eq!(
        edits[5]["exhibit"]["Edit"]["receipt"],
        json!({"state":"undone","selected":["transaction:p"],"at_ms":52})
    );
    assert_eq!(session.context.outbox[0].text, "Check lunch");
    let w = assistant::workspace(&db, assistant::MAIN_THREAD_ID).unwrap();
    assert!(w.pause_memory);
    assert_eq!(w.today_skill.as_ref(), Some(&w.skills[1].id));
    assert_ne!(w.skills[0].id, w.skills[1].id);
    assert_eq!(
        edits[3]["exhibit"]["SkillChange"]["source"],
        json!({"id":w.skills[1].id,"version":1})
    );
}

#[test]
fn upgrade_and_restore_keep_pre_label_valuation_snapshots_intact() {
    use crate::features::finance::ledger;
    use navi_finance::valuation;

    // Captured by nsh-v1.0.8 with a ¥38.50 lunch. The live journal may
    // have changed or lost that entry since the observation.
    const BODY: &str =
        include_str!("../../../../../crates/navi-finance/tests/fixtures/valuation-1.0.8.json");
    let dir = tempfile::tempdir().unwrap();
    let old = navi_storage::open(&dir.path().join(FILE), &MIGRATIONS[..5]).unwrap();
    old.execute(
        "INSERT INTO finance_valuation_snapshots(day,captured_at,body)
         VALUES('2026-12-19','2026-12-19T08:30:00Z',?1)",
        [BODY],
    )
    .unwrap();
    drop(old);

    let db = prepare(Some(dir.path())).unwrap();
    drop(ledger::read_ledger(&db).unwrap());
    let original = valuation::detail(&db, 1).unwrap();
    assert_eq!(original.body.net, -3850);
    assert_eq!(original.body.entries[0].note, "午餐");
    let path = dir.path().join("backup.sqlite");
    snapshot_file(&db, &path).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(valuation::detail(&target, 1).unwrap(), original);
    let stored: String = target
        .query_row("SELECT body FROM finance_valuation_snapshots", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(stored, BODY);
}

#[test]
fn saved_readings_migrate_once_and_replace_only_with_their_own_facts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("before-registration.sqlite");
    let source = navi_storage::open(&path, &MIGRATIONS[..19]).unwrap();
    source
        .execute_batch(
            "CREATE TABLE review_readings (period TEXT PRIMARY KEY, body TEXT NOT NULL,
         facts TEXT NOT NULL, by TEXT NOT NULL, created_at_ms INTEGER NOT NULL);",
        )
        .unwrap();
    for period in ["week-2026-12-07", "month-2026-12-01-USD"] {
        source.execute(
            "INSERT INTO review_readings VALUES (?1,?2,?3,'saved',1)",
            [
                period,
                r#"{"text":[{"Text":"Spending: "},{"Fact":"total"}],"highlights":[],"questions":[]}"#,
                r#"[{"id":"total","label":"Spending","value":"42","lines":[]}]"#,
            ],
        ).unwrap();
    }
    drop(source);

    let target = navi_storage::memory(MIGRATIONS).unwrap();
    target
        .execute(
            "INSERT INTO review_readings VALUES ('week-2026-12-14-CNY',?1,'[]','local',2)",
            [r#"{"text":[{"Text":"Local reading"}],"highlights":[],"questions":[]}"#],
        )
        .unwrap();
    restore_file(&target, &path).unwrap();
    let periods = || {
        target
            .prepare("SELECT period FROM review_readings ORDER BY period")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    };
    let expected = ["month-2026-12-01-USD", "week-2026-12-07-CNY"];
    assert_eq!(periods(), expected);
    let broken = dir.path().join("missing-facts.sqlite");
    snapshot_file(&target, &broken).unwrap();
    Connection::open(&broken)
        .unwrap()
        .execute("UPDATE review_readings SET facts='[]', by='invalid'", [])
        .unwrap();
    assert_eq!(
        restore_file(&target, &broken),
        Err(RestoreError::Unreadable)
    );
    assert_eq!(periods(), expected);
    assert_eq!(
        target
            .query_row(
                "SELECT count(*) FROM review_readings WHERE by='saved' AND facts!='[]'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        2
    );
}

#[test]
fn migrations_run_once_and_record_the_version() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection).unwrap();
    migrate(&mut connection).unwrap();
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version as usize, MIGRATIONS.len());
    connection
        .execute(
            "INSERT INTO meals (id, day, logged_at_ms, body) VALUES ('a', '2026-11-13', 1, '{}')",
            [],
        )
        .unwrap();
}

#[test]
fn a_file_database_keeps_rows_across_opens() {
    let dir = tempfile::tempdir().unwrap();
    open_file(dir.path())
        .unwrap()
        .execute(
            "INSERT INTO meals (id, day, logged_at_ms, body) VALUES ('a', '2026-11-13', 1, '{}')",
            [],
        )
        .unwrap();
    let count: i64 = open_file(dir.path())
        .unwrap()
        .query_row("SELECT COUNT(*) FROM meals", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn a_restore_checks_favorites_too() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection).unwrap();
    let food = r#"{"id":1,"name":"Oats","grams":50.0,"per_100g":{"kcal":380.0,"protein":13.0,"carbs":67.0,"fat":7.0},"source":{"kind":"manual"}}"#;
    let body = format!(r#"{{"id":"f1","foods":[{food}],"saved_at_ms":1,"used_at_ms":1}}"#);
    connection
        .execute(
            "INSERT INTO saved_meals (id, saved_at_ms, used_at_ms, body) VALUES ('f1', 1, 1, ?1)",
            [&body],
        )
        .unwrap();
    assert_eq!(store::validate(&connection), Ok(()));
    connection
        .execute(
            "UPDATE saved_meals SET body = '{\"id\":\"f1\",\"foods\":[],\"saved_at_ms\":1,\"used_at_ms\":1}'",
            [],
        )
        .unwrap();
    assert!(
        store::validate(&connection).is_err(),
        "a favorite without foods"
    );
}
fn seed_conversation_capture(connection: &Connection) {
    use crate::features::{
        assistant::persistence as store,
        capture::model::{Draft, Status, Turn},
    };
    let mut chat = assistant_session("unified");
    chat.composer = "Continue this meal".into();
    chat.attachments = vec!["unsent.jpg".into()];
    chat.editing_capture = Some("review-1".into());
    chat.messages[0].capture_id = Some("review-1".into());
    chat.messages[0].images = vec!["meal.jpg".into()];
    chat.messages[0].request_images = vec!["meal.jpg".into(), "carried.jpg".into()];
    store::create_session(connection, &chat).unwrap();
    let draft = Draft {
        id: "review-1".into(),
        created_at_ms: 1,
        input: "Lunch".into(),
        correction: "A little less rice".into(),
        attachments: vec!["unsent.jpg".into()],
        answers: Vec::new(),
        records: vec![crate::features::capture::model::Record::Weight {
            images: vec![],
            time: None,
            day: "2026-11-28".parse().unwrap(),
            kg: 65.0,
        }],
        evidence: Vec::new(),
        transcript: vec![Turn::Owner {
            text: "Lunch".into(),
            images: vec!["meal.jpg".into()],
        }],
        status: Status::Analyzing,
        model: "fixture".into(),
        extension_origin: None,
    };
    connection
        .execute(
            "INSERT INTO capture_drafts VALUES(?1,?2,?3)",
            rusqlite::params![
                draft.id,
                draft.created_at_ms,
                serde_json::to_string(&draft).unwrap()
            ],
        )
        .unwrap();
}

#[test]
fn unified_backup_keeps_linked_reviews_and_remaps_every_image_reference() {
    use crate::features::assistant::persistence as store;
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    seed_conversation_capture(&source);
    use crate::features::records::attachments;
    let tx = source.unchecked_transaction().unwrap();
    tx.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-11-27',65,1)",
        [],
    )
    .unwrap();
    attachments::replace(
        &tx,
        "weight",
        "2026-11-27",
        &["scale.jpg".into(), "meal.jpg".into()],
    )
    .unwrap();
    tx.commit().unwrap();
    // Old unlinked transient data stays private even when malformed.
    source
        .execute(
            "INSERT INTO capture_drafts VALUES('private',1,'not-json')",
            [],
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("unified.sqlite");
    snapshot_file(&source, &path).unwrap();
    let copy = Connection::open(&path).unwrap();
    assert_eq!(
        copy.query_row("SELECT count(*) FROM capture_drafts", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        source
            .query_row("SELECT count(*) FROM capture_drafts", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        store::photo_names(&copy).unwrap(),
        ["meal.jpg".into(), "unsent.jpg".into(), "carried.jpg".into()]
            .into_iter()
            .collect()
    );
    drop(copy);
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    current
        .execute("INSERT INTO capture_drafts VALUES('replaced',1,'{}')", [])
        .unwrap();
    restore_file_with_photos(
        &current,
        &path,
        &[
            ("meal.jpg".into(), "restored-meal.jpg".into()),
            ("carried.jpg".into(), "restored-carried.jpg".into()),
            ("scale.jpg".into(), "restored-scale.jpg".into()),
            ("unsent.jpg".into(), "unsent.jpg".into()),
        ]
        .into_iter()
        .collect(),
    )
    .unwrap();
    assert_eq!(
        attachments::read(&current, "weight", "2026-11-27").unwrap(),
        ["restored-scale.jpg", "restored-meal.jpg"]
    );
    let chat = store::session(&current, "unified").unwrap().unwrap();
    assert_eq!(chat.status, store::Status::Interrupted);
    assert_eq!(chat.composer, "Continue this meal");
    assert_eq!(chat.messages[0].images, ["restored-meal.jpg"]);
    assert_eq!(
        chat.messages[0].request_images,
        ["restored-meal.jpg", "restored-carried.jpg"]
    );
    assert_eq!(chat.attachments, ["unsent.jpg"]);
    let draft: crate::features::capture::model::Draft = serde_json::from_str(
        &current
            .query_row("SELECT body FROM capture_drafts", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        draft.status,
        crate::features::capture::model::Status::Editing
    );
    assert_eq!(draft.sent_images(), ["restored-meal.jpg"]);
    assert_eq!(draft.attachments, ["unsent.jpg"]);
    store::validate_conversation_drafts(&current).unwrap();
    assert_eq!(
        current
            .query_row(
                "SELECT count(*) FROM weights WHERE day='2026-11-28'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        0,
        "restored drafts never write business records"
    );
}

#[test]
fn missing_conversation_photos_never_reuse_unrelated_local_names() {
    use crate::features::assistant::persistence as store;
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    seed_conversation_capture(&source);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing-photos.sqlite");
    snapshot_file(&source, &path).unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    restore_file(&current, &path).unwrap();
    let chat = store::session(&current, "unified").unwrap().unwrap();
    assert!(chat.messages[0].images[0].starts_with("unavailable-"));
    assert!(chat.attachments[0].starts_with("unavailable-"));
    assert_ne!(chat.messages[0].images, chat.attachments);
    assert!(
        chat.messages[0]
            .request_images
            .iter()
            .all(|name| name.starts_with("unavailable-"))
    );
    assert_eq!(
        chat.messages[0].request_images[0],
        chat.messages[0].images[0]
    );
    assert_eq!(
        store::photo_names(&current).unwrap().len(),
        3,
        "shared references keep one remapping per absent image"
    );
    store::validate_conversation_drafts(&current).unwrap();
}

#[test]
fn malformed_or_missing_linked_review_refuses_restore_before_replacing_data() {
    use crate::features::assistant::persistence as store;
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    seed_conversation_capture(&source);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid-review.sqlite");
    snapshot_file(&source, &path).unwrap();
    let corrupt = Connection::open(&path).unwrap();
    corrupt.execute("UPDATE capture_drafts SET body=json_set(body,'$.attachments',json('[\"../secret.jpg\"]'))", []).unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    store::create_session(&current, &assistant_session("keep-me")).unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(store::sessions(&current).unwrap()[0].id, "keep-me");
    corrupt.execute("DELETE FROM capture_drafts", []).unwrap();
    assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
    assert_eq!(store::sessions(&current).unwrap()[0].id, "keep-me");
}

#[test]
fn settings_restore_binds_only_matching_device_credentials_and_prunes_stale_choices() {
    use crate::features::settings::preferences::{STORE, read};
    use serde_json::{Value, json};

    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let current = navi_storage::memory(MIGRATIONS).unwrap();
    let store = |db: &Connection, settings: &Value| {
        db.execute(
            "INSERT OR REPLACE INTO app_preferences VALUES (1, ?1)",
            [settings.to_string()],
        )
        .unwrap();
    };
    let id = "a".repeat(32);
    let slot = "b".repeat(32);
    let mut settings = json!({
        "models":[{"name":"Home", "id":id, "credential_revision":slot, "needs_key":true,
            "account":{"provider":"open_ai_compatible", "base_url":"https://home.example/v1", "model":"local"}}],
        "active_model":id,
        "ledger":{"own":"资产:已删除"},
        "topics":{"pinned":["missing"], "archived":["gone"]},
        "providers":{"today":"unknown"},
        "backup":{"url":"https://dav.example/files", "username":"owner", "images":false,"paused":true}
    });
    store(&current, &settings);
    store(&source, &settings);
    // An incoming slot reference is invalid even if the local slot exists.
    assert!((STORE.restore)(&source, &current, RestoreSettings::Import).is_err());
    settings["models"][0]
        .as_object_mut()
        .unwrap()
        .remove("credential_revision");
    settings["backup"]["images"] = json!(true);
    settings["backup"]["paused"] = json!(false);
    store(&source, &settings);
    (STORE.restore)(&source, &current, RestoreSettings::ImportExceptWebDav).unwrap();
    let chosen = serde_json::to_value(read(&source).unwrap().unwrap()).unwrap();
    assert_eq!(chosen["models"][0]["credential_revision"], slot);
    assert_eq!(chosen["backup"]["images"], false);
    assert_eq!(chosen["backup"]["paused"], true);
    assert!(chosen["ledger"]["own"].is_null());
    assert_eq!(chosen["topics"], json!({"pinned":[], "archived":[]}));
    assert_eq!(chosen["providers"], json!({}));

    settings["models"][0]["account"]["base_url"] = json!("https://other.example/v1");
    store(&source, &settings);
    (STORE.restore)(&source, &current, RestoreSettings::Import).unwrap();
    let chosen = serde_json::to_value(read(&source).unwrap().unwrap()).unwrap();
    assert!(chosen["models"][0].get("credential_revision").is_none());
    assert_eq!(chosen["models"][0]["needs_key"], true);

    settings["models"][0]["account"]["base_url"] = json!("https://user:password@other.example/v1");
    store(&source, &settings);
    assert!((STORE.restore)(&source, &current, RestoreSettings::Import).is_err());
    let live = serde_json::to_value(read(&current).unwrap().unwrap()).unwrap();
    assert_eq!(live["models"][0]["credential_revision"], slot);
    assert_eq!(live["ledger"]["own"], "资产:已删除");
}

#[test]
fn dining_migration_archives_confirmations_and_restore_rejects_dangling_links() {
    use crate::features::dining::{
        for_meal,
        tests::{meal, payment},
    };
    let mut source = navi_storage::memory(&MIGRATIONS[..8]).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let day = "2026-12-05".parse().unwrap();
    navi_health::store::insert_meal(&source, &meal("a", day)).unwrap();
    seed_old_payment(&source, &payment(day));
    navi_storage::migrate(&mut source, &MIGRATIONS[..14]).unwrap();
    source
        .execute("INSERT INTO complete_meal_days VALUES('2026-12-05')", [])
        .unwrap();
    migrate(&mut source).unwrap();
    let archived = |c: &Connection| {
        c.query_row("SELECT COUNT(*) FROM meal_confirmation_history", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(archived(&source), 1);
    assert!(for_meal(&source, "a").unwrap().is_none());
    source
        .execute_batch(
            "INSERT INTO dining_bills VALUES('p',2,1); INSERT INTO meal_payments VALUES('a','p');",
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dining.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(archived(&target), 1);
    assert_eq!(for_meal(&target, "a").unwrap().unwrap().diners, 2);
    Connection::open(&path)
        .unwrap()
        .execute_batch("PRAGMA foreign_keys=OFF; UPDATE meal_payments SET meal_id='ghost';")
        .unwrap();
    assert!(restore_file(&target, &path).is_err());
    assert_eq!(
        for_meal(&target, "a").unwrap(),
        for_meal(&source, "a").unwrap()
    );
    navi_health::store::insert_meal(&target, &meal("b", day)).unwrap();
    assert_eq!(archived(&target), 1);
}

#[test]
fn watchlist_notes_and_reminders_restore_atomically() {
    let source = navi_storage::memory(MIGRATIONS).unwrap();
    let target = navi_storage::memory(MIGRATIONS).unwrap();
    let security = navi_finance::holdings::Security::new("index", "Index").unwrap();
    let tx = source.unchecked_transaction().unwrap();
    navi_finance::holdings::store::insert_security(&tx, &security).unwrap();
    tx.execute_batch(
        "INSERT INTO watchlist VALUES('index',1);
        INSERT INTO investment_notes VALUES('note','index','2026-12-01',NULL,'Review');
        INSERT INTO reminders VALUES('r','{\"when\":{\"kind\":\"daily\",\"time\":\"21:00\"},\"title\":\"Dinner\"}','on',NULL,NULL,0,1);
        INSERT INTO reminder_events VALUES('r','2026-12-01T21:00:00','shown','');",
    )
    .unwrap();
    tx.commit().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("investment.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&target, &path).unwrap();
    assert_eq!(
        target
            .query_row(
                "SELECT body FROM investment_notes JOIN watchlist USING(security)",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "Review"
    );
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE reminders SET rule='{}'", [])
        .unwrap();
    assert!(restore_file(&target, &path).is_err());
    assert_eq!(
        target
            .query_row("SELECT count(*) FROM reminder_events", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn condition_alerts_become_reminders_with_their_history() {
    let index = MIGRATIONS
        .iter()
        .position(|m| m.contains("CREATE TABLE reminders"))
        .unwrap();
    let old = navi_storage::memory(&MIGRATIONS[..index]).unwrap();
    old.execute_batch(
        "INSERT INTO condition_alerts VALUES
            (1,'price:index',4100000,1,1,1,1,'2026-12-01'),
            (2,'account:资产:钱包',100000000,0,0,0,0,NULL),
            (3,'share:index',20500000,1,0,1,1,'2026-12-02'),
            (4,'wealth',1000000,1,1,1,0,NULL),(5,'spending',1000000,1,1,1,0,NULL),
            (6,'budget',80000000,1,1,1,0,NULL),(7,'weight',70000000,0,1,1,0,NULL),
            (8,'USD',7100000,1,1,1,0,NULL);",
    )
    .unwrap();
    old.execute_batch(MIGRATIONS[index]).unwrap();
    crate::features::reminders::validate(&old).unwrap();
    let rule = |id: &str| {
        old.query_row(
            "SELECT rule,state,matched FROM reminders WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, bool>(2)?,
                ))
            },
        )
        .unwrap()
    };
    let json = |id: &str| serde_json::from_str::<serde_json::Value>(&rule(id).0).unwrap();
    assert_eq!(
        json("alert-1"),
        serde_json::json!({"when":{"kind":"change"},"condition":{"kind":"compare","op":"gte","than":"4.1",
            "value":{"source":"price","security":"index"}}})
    );
    assert_eq!(rule("alert-1").1, "on");
    assert!(
        rule("alert-1").2,
        "a held condition does not ring again after the update"
    );
    assert_eq!(json("alert-2")["condition"]["than"], "100");
    assert_eq!(
        json("alert-2")["condition"]["value"]["account"],
        "资产:钱包"
    );
    assert_eq!(
        (&json("alert-2")["once"], &json("alert-2")["silent"]),
        (&true.into(), &true.into())
    );
    assert_eq!(json("alert-3")["condition"]["than"], "20.5");
    assert_eq!(rule("alert-3").1, "done");
    assert_eq!(
        old.query_row(
            "SELECT group_concat(reminder||at) FROM reminder_events",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "alert-12026-12-01T00:00:00,alert-32026-12-02T00:00:00"
    );
}

#[test]
fn personal_goals_migrate_and_reject_invalid_history_before_restore() {
    use crate::features::goals::{Goal, Native};
    let mut source = navi_storage::memory(&MIGRATIONS[..18]).unwrap();
    navi_finance::repository::set_monthly_budget(&source, Some(150_000)).unwrap();
    migrate(&mut source).unwrap();
    let dest = memory_for_tests();
    let id = Native::Budget.id();
    let goal = Goal {
        id: id.clone(),
        revision: 1,
        effective: Some("2026-11-30".parse().unwrap()),
        plan: Native::Budget.plan(150_000),
    };
    let raw = serde_json::to_string(&goal).unwrap();
    source
        .execute(
            "INSERT INTO personal_goal_versions VALUES(?1,1,?2)",
            [&id, &raw],
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("goals.sqlite");
    snapshot_file(&source, &path).unwrap();
    restore_file(&dest, &path).unwrap();
    let body = || {
        dest.query_row(
            "SELECT body FROM personal_goal_versions WHERE goal_id=?1",
            [&id],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    assert_eq!(body(), raw);
    assert_eq!(
        navi_finance::repository::monthly_budget(&dest).unwrap(),
        Some(150_000)
    );
    let tampered = Connection::open(&path).unwrap();
    tampered
        .execute(
            "UPDATE personal_goal_versions SET body=json_set(body,'$.plan.value',-1)",
            [],
        )
        .unwrap();
    navi_finance::repository::set_monthly_budget(&dest, Some(123_400)).unwrap();
    assert!(restore_file(&dest, &path).is_err());
    assert_eq!(body(), raw);
    assert_eq!(
        navi_finance::repository::monthly_budget(&dest).unwrap(),
        Some(123_400)
    );
    tampered
        .execute(
            "UPDATE personal_goal_versions SET revision=3,body=json_set(?1,'$.revision',3)",
            [raw.as_str()],
        )
        .unwrap();
    assert!(restore_file(&dest, &path).is_err());
    assert_eq!(body(), raw);
}
