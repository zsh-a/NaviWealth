use super::*;
use crate::features::capture::model::AskAnswer;

const CHAT_SCHEMA: &[&str] = &[
    SCHEMA,
    NORMALIZED_SCHEMA,
    MEMORY_SCHEMA,
    THREAD_SCHEMA,
    TASK_SCHEMA,
];

fn chat() -> Session {
    Session {
        id: "chat-1".into(),
        title: "Weekly review".into(),
        created_at_ms: 1,
        updated_at_ms: 2,
        messages: vec![Message {
            id: "message-1".into(),
            role: Role::User,
            text: "Review this week".into(),
            ..Message::default()
        }],
        history: vec![
            serde_json::json!({"kind":"user","role":"user","content":"Review this week","timestamp":1}),
        ],
        context_summary: None,
        status: Status::Running,
        model_target: None,
        pending: Vec::new(),
        action_outcomes: Vec::new(),
        ..Session::default()
    }
}

#[test]
fn legacy_session_migrates_atomically_into_split_rows() {
    let mut connection = navi_storage::memory(&[SCHEMA]).unwrap();
    let mut original = chat();
    original.composer = "Unsent draft".into();
    original.attachments = vec!["seed.jpg".into()];
    connection
        .execute(
            "INSERT INTO assistant_sessions VALUES(?1,?2,?3)",
            params![
                original.id,
                original.updated_at_ms,
                serde_json::to_string(&original).unwrap()
            ],
        )
        .unwrap();
    navi_storage::migrate(&mut connection, CHAT_SCHEMA).unwrap();
    let kept = session(&connection, &original.id).unwrap().unwrap();
    assert_eq!(kept, original);
    assert!(
        connection
            .prepare("SELECT body FROM assistant_sessions")
            .is_err()
    );
    validate(&connection).unwrap();
}

#[test]
fn typing_in_a_long_chat_only_writes_the_composer_and_small_header() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut original = chat();
    original.status = Status::Idle;
    original.messages = (0..2000)
        .map(|n| Message {
            id: format!("message-{n}"),
            role: Role::User,
            text: "retained content ".repeat(20),
            ..Default::default()
        })
        .collect();
    create_session(&connection, &original).unwrap();
    // The write must not touch, recreate or delete any transcript,
    // provider history, or pending proposal storage.
    for table in [
        "assistant_messages",
        "assistant_history",
        "assistant_runs",
        "assistant_proposals",
        "assistant_outcomes",
        "assistant_record_actions",
        "assistant_prior_attempts",
    ] {
        for action in ["INSERT", "UPDATE", "DELETE"] {
            connection
                .execute_batch(&format!(
                    "CREATE TRIGGER reject_{table}_{action} BEFORE {action} ON {table}
                 BEGIN SELECT RAISE(ABORT,'unexpected transcript write'); END;"
                ))
                .unwrap();
        }
    }
    let mut draft = Composer::from_session(&original);
    for text in ["L", "Lu", "Lunch", "Lunch receipt"] {
        draft.text = text.into();
        save_composer(
            &connection,
            &original.id,
            &original.title,
            original.updated_at_ms,
            &draft,
        )
        .unwrap();
    }
    let kept = session(&connection, &original.id).unwrap().unwrap();
    assert_eq!(kept.messages, original.messages);
    assert_eq!(kept.history, original.history);
    assert_eq!(kept.composer, "Lunch receipt");
    assert_eq!(summaries(&connection).unwrap().len(), 1);
    validate(&connection).unwrap();
}

#[test]
fn metadata_list_does_not_hydrate_inactive_transcripts() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let original = chat();
    create_session(&connection, &original).unwrap();
    let mut inactive = original.clone();
    inactive.id = "inactive-chat".into();
    inactive.status = Status::Idle;
    create_session(&connection, &inactive).unwrap();
    connection
        .execute(
            "UPDATE assistant_messages SET body='{}' WHERE session_id=?1",
            [&inactive.id],
        )
        .unwrap();
    assert_eq!(summaries(&connection).unwrap().len(), 2);
    assert!(session(&connection, &original.id).unwrap().is_some());
    assert!(session(&connection, &inactive.id).is_err());
    assert!(validate(&connection).is_err());
}

#[test]
fn native_turn_views_keep_only_visible_thinking_and_bind_legacy_retries() {
    let mut original = summarized_chat();
    original.messages[0].history_start = Some(0);
    original.messages.push(Message {
        id: "retry".into(),
        role: Role::Tool,
        text: "正在重试上一条消息".into(),
        ..Message::default()
    });
    original.history[1]["content"] = serde_json::json!([
        {"type":"thinking","thinking":"餐食".repeat(800),"thinkingSignature":"opaque"},
        {"type":"thinking","redacted":true,"thinking":"private","thinkingSignature":"encrypted"}
    ]);
    original.context_summary = None;
    original.messages[0].images = vec!["photo.jpg".into()];
    original.status = Status::Failed;
    let mut old = serde_json::to_value(&original).unwrap();
    old["messages"][0]["run_steps"] = serde_json::json!([{"thinking":"旧缓存"}]);
    let mut c = navi_storage::memory(&[SCHEMA]).unwrap();
    c.execute(
        "INSERT INTO assistant_sessions VALUES(?1,?2,?3)",
        params![original.id, original.updated_at_ms, old.to_string()],
    )
    .unwrap();
    navi_storage::migrate(
        &mut c,
        &[
            SCHEMA,
            NORMALIZED_SCHEMA,
            MEMORY_SCHEMA,
            THREAD_SCHEMA,
            TASK_SCHEMA,
            ATTEMPT_METADATA_SCHEMA,
        ],
    )
    .unwrap();
    let session = session(&c, &original.id).unwrap().unwrap();
    let (owner, retry, start) = session.retry_attempt().unwrap();
    assert_eq!(owner.request_images, owner.images);
    assert_eq!(retry.id, "retry");
    assert_eq!(start, 0);
    assert_eq!(session.history, original.history);
    assert!(session.messages[0].run_steps.is_empty());
    let [
        RunStep::Round {
            number: 1,
            outcome: RoundOutcome::Stop,
        },
        RunStep::Thinking(preview),
    ] = session.messages[1].run_steps.as_slice()
    else {
        panic!(
            "expected one round and one visible thinking block, got {:?}",
            session.messages[1].run_steps
        )
    };
    assert!(preview.len() <= MAX_THINKING_BYTES);
    assert!(
        "餐食"
            .repeat(800)
            .starts_with(preview.strip_suffix('…').unwrap())
    );
}

#[test]
fn archived_attempt_includes_only_its_delivered_corrections() {
    let mut session = summarized_chat();
    session.messages[0].history_start = Some(0);
    session.messages.push(Message {
        id: "correction".into(),
        role: Role::Tool,
        correction_for: Some("message-1".into()),
        text: "Correction: Monday".into(),
        ..Default::default()
    });
    let mut turn = session.history.clone();
    turn.push(serde_json::json!({"kind":"user","role":"user","content":"Correction: Monday","timestamp":3}));
    turn.push(session.history[1].clone());
    session.prior_attempts.insert("message-1".into(), turn);
    validate_session(&session).unwrap();
    session.load_run_views();
    assert!(
        session.messages[0]
            .run_steps
            .iter()
            .any(|step| matches!(step, RunStep::Round { number: 2, .. }))
    );
    session.messages[1].text = "Another turn".into();
    assert!(validate_session(&session).is_err());
}

#[test]
fn invalid_archived_attempts_are_rejected() {
    let mut session = chat();
    session
        .prior_attempts
        .insert("unknown".into(), session.history.clone());
    assert!(validate_session(&session).is_err());
    session.prior_attempts.clear();
    session
        .prior_attempts
        .insert("message-1".into(), vec![session.history[0].clone(); 2]);
    assert!(validate_session(&session).is_err());
}

#[test]
fn restart_keeps_history_and_memory_without_resuming_work() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("assistant.sqlite");
    let first = navi_storage::open(&path, CHAT_SCHEMA).unwrap();
    let chat = chat();
    create_session(&first, &chat).unwrap();
    let fact = Memory {
        rule: None,
        preference: false,
        revision: "fixture".into(),
        valid_from: "1970-01-01".parse().unwrap(),
        id: "memory-1".into(),
        text: "Prefer vegetarian meals".into(),
        thread: None,
        through: None,
        source_session: Some(chat.id.clone()),
        updated_at_ms: 3,
    };
    append_memory(
        &first,
        None,
        &fact,
        crate::features::assistant::memory::model::Operation::Create,
    )
    .unwrap();
    drop(first);
    let second = navi_storage::open(&path, CHAT_SCHEMA).unwrap();
    recover(&second).unwrap();
    let resumed = session(&second, &chat.id).unwrap().unwrap();
    assert_eq!(resumed.status, Status::Interrupted);
    assert_eq!(resumed.history, chat.history);
    assert_eq!(resumed.messages, chat.messages);
    assert_eq!(memories(&second).unwrap(), std::slice::from_ref(&fact));
    delete_session(&second, &chat.id).unwrap();
    assert!(save_session(&second, &chat).is_err());
    assert!(session(&second, &chat.id).unwrap().is_none());
    assert_eq!(memories(&second).unwrap(), std::slice::from_ref(&fact));
    forget_memory(&second, &fact).unwrap();
    assert!(memories(&second).unwrap().is_empty());
}

fn summarized_chat() -> Session {
    let mut chat = chat();
    chat.history.push(serde_json::json!({
        "kind":"assistant","role":"assistant","content":[{"type":"text","text":"Review is ready"}],
        "api":"openai-completions","provider":"navi-owned","model":"fixture",
        "usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"totalTokens":0,
            "cost":{"input":0.0,"output":0.0,"cacheRead":0.0,"cacheWrite":0.0,"total":0.0}},
        "stopReason":"stop","timestamp":2
    }));
    chat.context_summary = Some(
        navi_assistant::ContextSummary::new(
            &chat.history,
            2,
            "The user requested a weekly review. No memory or record was confirmed.".into(),
        )
        .unwrap(),
    );
    chat
}

#[test]
fn service_switches_carry_only_authorized_context() {
    let db = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let first_target = r#"["openai","https://example.test/A","one"]"#;
    let same_service = r#"["openai","https://example.test/A","two"]"#;
    let other = r#"["openai","https://example.test/a","one"]"#;
    let shared = format!("shared:{other}");
    let mut first = summarized_chat();
    first.model_target = Some(first_target.into());
    create_session(&db, &first).unwrap();
    let mut next = chat();
    next.id = "chat-2".into();
    next.model_target = Some(shared.clone());
    append_segment(&db, MAIN_THREAD_ID, &next).unwrap();
    let context =
        |id: &str, target: &str| earlier_context(&db, MAIN_THREAD_ID, id, target).unwrap();
    for target in [same_service, shared.as_str()] {
        let allowed = context(&next.id, target);
        assert!(allowed.summary.is_some());
        assert!(allowed.history.is_empty());
    }
    assert!(context(&next.id, other).summary.is_none());
    next.id = "chat-3".into();
    next.model_target = Some(other.into());
    append_segment(&db, MAIN_THREAD_ID, &next).unwrap();
    assert!(context(&next.id, other).summary.is_none());
    assert!(
        recent_transcript(&db, MAIN_THREAD_ID, &next.id, other, 12)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn previous_summary_stays_with_the_topic_and_destination() {
    let db = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut first = summarized_chat();
    first.model_target = Some("local".into());
    create_session(&db, &first).unwrap();
    let mut next = chat();
    next.id = "chat-2".into();
    next.model_target = Some("local".into());
    append_segment(&db, MAIN_THREAD_ID, &next).unwrap();
    let prior = |segment: &str, target: &str| {
        earlier_context(&db, MAIN_THREAD_ID, segment, target)
            .unwrap()
            .summary
    };
    assert_eq!(
        prior(&next.id, "local"),
        first.context_summary.map(|s| s.text)
    );
    assert_eq!(prior(&next.id, "other"), None);
    next.id = "chat-3".into();
    let thread = create_topic(&db, &next).unwrap();
    assert_eq!(
        earlier_context(&db, &thread, &next.id, "local")
            .unwrap()
            .summary,
        None
    );
    next.id = "chat-4".into();
    next.model_target = Some("other".into());
    append_segment(&db, MAIN_THREAD_ID, &next).unwrap();
    next.id = "chat-5".into();
    append_segment(&db, MAIN_THREAD_ID, &next).unwrap();
    assert_eq!(prior(&next.id, "local"), None);
}

#[test]
fn context_summary_survives_restart_without_replacing_history_or_becoming_memory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("assistant.sqlite");
    let first = navi_storage::open(&path, CHAT_SCHEMA).unwrap();
    let mut chat = summarized_chat();
    chat.pending.push(PendingAction {
        id: "unapproved-memory".into(),
        kind: PendingKind::Memory {
            rule: None,
            text: "Prefers vegetarian meals".into(),
        },
    });
    create_session(&first, &chat).unwrap();
    drop(first);
    let second = navi_storage::open(&path, CHAT_SCHEMA).unwrap();
    recover(&second).unwrap();
    let kept = session(&second, &chat.id).unwrap().unwrap();
    assert_eq!(kept.status, Status::Interrupted);
    assert_eq!(kept.context_summary, chat.context_summary);
    assert_eq!(kept.history, chat.history);
    assert_eq!(kept.pending, chat.pending);
    assert!(memories(&second).unwrap().is_empty());
    // A newly submitted turn preserves the verified prefix and its summary.
    let mut continued = kept.clone();
    continued.history.push(serde_json::json!({
        "kind":"user","role":"user","content":"What about last month?","timestamp":3
    }));
    continued.updated_at_ms += 1;
    save_session(&second, &continued).unwrap();
    assert_eq!(session(&second, &chat.id).unwrap().unwrap(), continued);
}

#[test]
fn context_summary_validation_rejects_stale_prefix_bounds_and_malformed_bodies() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let original = summarized_chat();
    create_session(&connection, &original).unwrap();
    let mut changed_prefix = original.clone();
    changed_prefix.history[0]["content"] = serde_json::json!("A different request");
    let mut invalid_boundary = original.clone();
    invalid_boundary
        .context_summary
        .as_mut()
        .unwrap()
        .covered_messages = 1;
    let mut invalid_hash = original.clone();
    invalid_hash.context_summary.as_mut().unwrap().source_hash = "0".repeat(64);
    let mut invalid_text = original.clone();
    invalid_text.context_summary.as_mut().unwrap().text = " ".into();
    let mut oversized_text = original.clone();
    oversized_text.context_summary.as_mut().unwrap().text = "界".repeat(4_001);
    for invalid in [
        changed_prefix,
        invalid_boundary,
        invalid_hash,
        invalid_text,
        oversized_text,
    ] {
        assert!(save_session(&connection, &invalid).is_err());
        assert_eq!(
            session(&connection, &original.id).unwrap().unwrap(),
            original
        );
    }
    let mut malformed = serde_json::to_value(&original).unwrap();
    malformed["context_summary"]["approved"] = serde_json::json!(true);
    write_fixture_unchecked(&connection, &malformed).unwrap();
    assert!(validate(&connection).is_err());
    assert!(recover(&connection).is_err());
}

#[test]
fn older_checkpoints_and_invalid_records_are_rejected() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut chat = chat();
    create_session(&connection, &chat).unwrap();
    chat.updated_at_ms = 1;
    chat.messages.clear();
    assert!(save_session(&connection, &chat).is_err());
    assert_eq!(sessions(&connection).unwrap()[0].messages.len(), 1);
    connection
        .execute("UPDATE assistant_runs SET body='{}'", [])
        .unwrap();
    assert!(recover(&connection).is_err());
    assert!(validate(&connection).is_err());
}

#[test]
fn recovery_is_atomic_if_another_session_is_corrupt() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    create_session(&connection, &chat()).unwrap();
    connection
        .execute(
            "INSERT INTO assistant_sessions VALUES('bad',0,0,'Bad','idle',0)",
            [],
        )
        .unwrap();
    assert!(recover(&connection).is_err());
    assert_eq!(
        session(&connection, "chat-1").unwrap().unwrap().status,
        Status::Running
    );
}

#[test]
fn pending_proposals_remain_unapproved_and_invalid_shapes_are_refused() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut session = chat();
    session.pending.push(PendingAction {
        id: "proposal-1".into(),
        kind: PendingKind::Memory {
            rule: None,
            text: "Prefers vegetarian meals".into(),
        },
    });
    create_session(&connection, &session).unwrap();
    recover(&connection).unwrap();
    assert_eq!(sessions(&connection).unwrap()[0].pending, session.pending);
    assert!(memories(&connection).unwrap().is_empty());
    session.pending.push(session.pending[0].clone());
    assert!(save_session(&connection, &session).is_err());
    session.pending.pop();
    session.pending[0].kind = PendingKind::Capture { text: " ".into() };
    assert!(save_session(&connection, &session).is_err());
}

#[test]
fn extension_proposals_and_receipts_are_schema_valid_even_without_runtime() {
    use crate::features::extensions::extension_proposal::{ExtensionDraft, ExtensionReceipt};
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut original = chat();
    let package = navi_extensions::Package::from_source_json(include_bytes!(
        "../../../../tests/fixtures/extensions/event-contribution-probe.json"
    ))
    .unwrap();
    original.pending.push(PendingAction {
        id: "extension-proposal".into(),
        kind: PendingKind::Extension {
            proposal: Box::new(ExtensionDraft {
                summary: "Track check-ins".into(),
                package,
            }),
        },
    });
    original.messages.push(Message {
        id: "extension-receipt".into(),
        role: Role::Tool,
        created_at_ms: 2,
        extension_receipt: Some(ExtensionReceipt {
            id: "older-extension".into(),
            name: "Older extension".into(),
            version: "1.0.0".into(),
        }),
        ..Default::default()
    });
    create_session(&connection, &original).unwrap();
    recover(&connection).unwrap();
    validate(&connection).unwrap();
    let kept = session(&connection, &original.id).unwrap().unwrap();
    assert_eq!(kept.status, Status::Interrupted);
    assert_eq!(kept.pending, original.pending);
    assert_eq!(
        kept.messages.last().unwrap().extension_receipt,
        original.messages.last().unwrap().extension_receipt
    );
    discard_incompatible_extension_proposals(&connection).unwrap();
    assert_eq!(
        session(&connection, &kept.id).unwrap().unwrap().pending,
        kept.pending
    );
    let mut malformed = serde_json::to_value(&kept).unwrap();
    malformed["pending"][0]["kind"]["proposal"]["package"]["package"] =
        serde_json::json!("Y29ycnVwdCBzaWduZWQgYnl0ZXM=");
    write_fixture_unchecked(&connection, &malformed).unwrap();
    assert!(validate(&connection).is_err());

    let mut obsolete = serde_json::to_value(&kept).unwrap();
    obsolete["pending"][0]["kind"]["proposal"]["package"] = serde_json::json!({
        "format": 2,
        "manifest": {"id":"event-contribution-probe","name":"Event contribution probe","version":"1.0.0","api":"3","slots":[]},
        "script":"",
        "contracts":[]
    });
    let mut signed = serde_json::to_value(&kept.pending[0]).unwrap();
    signed["id"] = serde_json::json!("valid-signed-proposal");
    obsolete["pending"].as_array_mut().unwrap().extend([
        serde_json::json!({"id":"memo","kind":{"kind":"memory","text":"Keep me"}}),
        signed,
    ]);
    obsolete["editing_extension"] = serde_json::json!("extension-proposal");
    obsolete["composer"] = serde_json::json!("Unsent revision text");
    write_fixture_unchecked(&connection, &obsolete).unwrap();
    assert!(validate(&connection).is_err(), "backup gate is strict");
    discard_incompatible_extension_proposals(&connection).unwrap();
    let recovered = session(&connection, &kept.id).unwrap().unwrap();
    assert_eq!(recovered.messages, kept.messages);
    assert_eq!(recovered.pending.len(), 2);
    assert_eq!(recovered.pending[0].id, "memo");
    assert_eq!(recovered.pending[1].id, "valid-signed-proposal");
    assert_eq!(recovered.pending[1].kind, kept.pending[0].kind);
    assert!(recovered.editing_extension.is_none());
    assert_eq!(recovered.composer, "Unsent revision text");
}

#[test]
fn failed_confirmation_rolls_back_memory_and_preserves_proposal() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut chat = chat();
    let action = PendingAction {
        id: "proposal-1".into(),
        kind: PendingKind::Memory {
            rule: None,
            text: "Vegetarian".into(),
        },
    };
    chat.pending.push(action);
    create_session(&connection, &chat).unwrap();
    {
        let transaction = connection.unchecked_transaction().unwrap();
        append_memory(
            &transaction,
            None,
            &Memory {
                rule: None,
                preference: false,
                revision: "fixture".into(),
                valid_from: "1970-01-01".parse().unwrap(),
                id: "proposal-1".into(),
                text: "Vegetarian".into(),
                thread: None,
                through: None,
                source_session: Some(chat.id.clone()),
                updated_at_ms: 3,
            },
            crate::features::assistant::memory::model::Operation::Create,
        )
        .unwrap();
        let mut invalid = chat.clone();
        invalid.pending.clear();
        invalid.updated_at_ms = 0;
        assert!(save_session(&transaction, &invalid).is_err());
    }
    assert!(memories(&connection).unwrap().is_empty());
    assert_eq!(sessions(&connection).unwrap(), [chat]);
}

#[test]
fn completed_proposal_outcomes_survive_restart_and_cannot_also_be_pending() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut chat = chat();
    chat.action_outcomes.push(ActionOutcome {
        proposal_id: "confirmed-1".into(),
        status: ActionStatus::Confirmed,
        capture_id: Some("capture-1".into()),
    });
    create_session(&connection, &chat).unwrap();
    recover(&connection).unwrap();
    assert_eq!(
        sessions(&connection).unwrap()[0].action_outcomes,
        chat.action_outcomes
    );
    chat.pending.push(PendingAction {
        id: "confirmed-1".into(),
        kind: PendingKind::Capture {
            text: "Lunch 20 CNY".into(),
        },
    });
    assert!(save_session(&connection, &chat).is_err());
}

#[test]
fn aggregate_limit_is_checked_before_loading_or_appending_history() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    create_session(&connection, &chat()).unwrap();
    // Size inspection happens inside SQLite, before Rust allocates or parses
    // these intentionally invalid bodies from an untrusted source database.
    let oversized_segments = MAX_SESSION_TOTAL_BYTES / MAX_SESSION_BYTES as i64 + 1;
    connection
        .execute(
            "WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i<?1)
         INSERT INTO assistant_sessions SELECT 'oversize-'||i,0,0,'Large','idle',?2 FROM ids",
            params![oversized_segments, MAX_SESSION_BYTES as i64],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO assistant_thread_segments
         SELECT ?1,id,CAST(substr(id,10) AS INTEGER)
         FROM assistant_sessions WHERE id LIKE 'oversize-%'",
            [MAIN_THREAD_ID],
        )
        .unwrap();
    assert_eq!(
        sessions(&connection).unwrap_err(),
        "Assistant conversation storage limit exceeded"
    );
    let mut another = chat();
    another.id = "new-chat".into();
    assert!(create_session(&connection, &another).is_err());
    assert!(session(&connection, &another.id).unwrap().is_none());
    let mut update = chat();
    update.title = "Changed title".into();
    assert!(save_session(&connection, &update).is_err());
    assert_eq!(
        session(&connection, "chat-1").unwrap().unwrap().title,
        "Weekly review"
    );

    // A long inventory of tiny headers must also fail its independent
    // context-count limit before attempting to hydrate invalid bodies.
    connection
        .execute(
            "DELETE FROM assistant_sessions WHERE id LIKE 'oversize-%'",
            [],
        )
        .unwrap();
    connection
        .execute(
            "WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i<?1)
         INSERT INTO assistant_sessions SELECT 'oversize-'||i,0,0,'Small','idle',0 FROM ids",
            [MAX_SESSIONS],
        )
        .unwrap();
    assert_eq!(
        sessions(&connection).unwrap_err(),
        "Assistant conversation storage limit exceeded"
    );
}
#[test]
fn legacy_sessions_default_composer_images_and_receipts() {
    let mut value = serde_json::to_value(chat()).unwrap();
    for name in [
        "composer",
        "attachments",
        "editing_capture",
        "record_actions",
    ] {
        value.as_object_mut().unwrap().remove(name);
    }
    for name in [
        "images",
        "request_images",
        "history_start",
        "record_targets",
        "capture_id",
        "editing_capture",
        "created_at_ms",
    ] {
        value["messages"][0].as_object_mut().unwrap().remove(name);
    }
    let legacy: Session = serde_json::from_value(value).unwrap();
    validate_session(&legacy).unwrap();
    assert!(legacy.composer.is_empty());
    assert!(legacy.attachments.is_empty());
    assert!(legacy.record_actions.is_empty());
    assert!(legacy.messages[0].images.is_empty());
    assert!(legacy.messages[0].request_images.is_empty());
    assert!(legacy.messages[0].history_start.is_none());
    assert!(legacy.messages[0].record_targets.is_empty());
}

#[test]
fn unsent_content_survives_recovery_and_photo_paths_are_validated() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut chat = chat();
    chat.composer = "Tomorrow's lunch".into();
    chat.attachments = vec!["composed.jpg".into()];
    chat.messages[0].images = vec!["sent.jpg".into()];
    chat.messages[0].request_images = vec!["sent.jpg".into(), "carried.jpg".into()];
    create_session(&connection, &chat).unwrap();
    recover(&connection).unwrap();
    let restored = session(&connection, &chat.id).unwrap().unwrap();
    assert_eq!(restored.composer, chat.composer);
    assert_eq!(restored.attachments, chat.attachments);
    assert_eq!(restored.messages, chat.messages);
    chat.messages[0].request_images.push("../secret.jpg".into());
    assert!(save_session(&connection, &chat).is_err());
    chat.messages[0].request_images.pop();
    chat.attachments = vec!["../secret.jpg".into()];
    assert!(save_session(&connection, &chat).is_err());
    chat.attachments = vec!["sent.jpg".into(); 2];
    assert!(save_session(&connection, &chat).is_err());
}

#[test]
fn capture_receipts_commit_with_business_writes_and_terminal_states_are_guarded() {
    let connection = navi_storage::memory(&[
        SCHEMA,
        NORMALIZED_SCHEMA,
        MEMORY_SCHEMA,
        THREAD_SCHEMA,
        TASK_SCHEMA,
        "CREATE TABLE capture_drafts(id TEXT PRIMARY KEY,created_at_ms INTEGER,body TEXT);
         CREATE TABLE records(id TEXT PRIMARY KEY);",
    ])
    .unwrap();
    let mut chat = chat();
    chat.messages[0].capture_id = Some("capture-1".into());
    chat.editing_capture = Some("capture-1".into());
    create_session(&connection, &chat).unwrap();
    // Receipts and Undo must not write existing display or provider
    // history, even within a larger business transaction.
    for table in ["assistant_messages", "assistant_history", "assistant_runs"] {
        for operation in ["INSERT", "UPDATE", "DELETE"] {
            connection
                .execute_batch(&format!(
                    "CREATE TRIGGER reject_{table}_{operation} BEFORE {operation} ON {table}
                 BEGIN SELECT RAISE(ABORT,'unexpected transcript write'); END;"
                ))
                .unwrap();
        }
    }
    let record = Record::Note {
        day: "2026-11-28".parse().unwrap(),
        text: "Lunch".into(),
    };
    {
        let transaction = connection.unchecked_transaction().unwrap();
        transaction
            .execute("INSERT INTO records VALUES('capture-1')", [])
            .unwrap();
        record_capture_outcome(
            &transaction,
            "capture-1",
            std::slice::from_ref(&record),
            RecordStatus::Saved,
        )
        .unwrap();
        assert_eq!(
            session(&transaction, &chat.id)
                .unwrap()
                .unwrap()
                .record_actions
                .len(),
            1
        );
        // Simulate a later business validation/write failure.
    }
    assert_eq!(session(&connection, &chat.id).unwrap().unwrap(), chat);
    assert_eq!(
        connection
            .query_row("SELECT count(*) FROM records", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    {
        let transaction = connection.unchecked_transaction().unwrap();
        transaction
            .execute("INSERT INTO records VALUES('capture-1')", [])
            .unwrap();
        record_capture_outcome(
            &transaction,
            "capture-1",
            std::slice::from_ref(&record),
            RecordStatus::Saved,
        )
        .unwrap();
        transaction.commit().unwrap();
    }
    record_capture_outcome(
        &connection,
        "capture-1",
        std::slice::from_ref(&record),
        RecordStatus::Saved,
    )
    .unwrap();
    let saved = session(&connection, &chat.id).unwrap().unwrap();
    assert!(saved.editing_capture.is_none());
    assert_eq!(saved.record_actions.len(), 1);
    assert_eq!(
        saved.record_actions[0].records,
        std::slice::from_ref(&record)
    );
    assert!(
        record_capture_outcome(&connection, "capture-1", &[], RecordStatus::Discarded).is_err()
    );
    record_capture_outcome(&connection, "capture-1", &[], RecordStatus::Undone).unwrap();
    let undone = session(&connection, &chat.id).unwrap().unwrap();
    assert_eq!(undone.record_actions[0].status, RecordStatus::Undone);
    assert_eq!(undone.record_actions[0].records, [record]);
    assert!(
        record_capture_outcome(
            &connection,
            "capture-1",
            &undone.record_actions[0].records,
            RecordStatus::Saved
        )
        .is_err()
    );
    for table in ["assistant_messages", "assistant_history", "assistant_runs"] {
        for operation in ["INSERT", "UPDATE", "DELETE"] {
            connection
                .execute_batch(&format!("DROP TRIGGER reject_{table}_{operation}"))
                .unwrap();
        }
    }
    delete_session(&connection, &chat.id).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT count(*) FROM records", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn deleting_chat_removes_only_unshared_capture_drafts() {
    let connection = navi_storage::memory(&[
        SCHEMA,
        NORMALIZED_SCHEMA,
        MEMORY_SCHEMA,
        THREAD_SCHEMA,
        TASK_SCHEMA,
        "CREATE TABLE capture_drafts(id TEXT PRIMARY KEY,created_at_ms INTEGER,body TEXT);",
    ])
    .unwrap();
    let mut first = chat();
    first.messages[0].capture_id = Some("shared".into());
    first.editing_capture = Some("private".into());
    create_session(&connection, &first).unwrap();
    let mut second = chat();
    second.id = "chat-2".into();
    second.messages[0].capture_id = Some("shared".into());
    create_session(&connection, &second).unwrap();
    connection.execute("INSERT INTO capture_drafts VALUES('shared',0,'{}'),('private',0,'{}'),('unrelated',0,'{}')", []).unwrap();
    delete_session(&connection, &first.id).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT count(*) FROM capture_drafts", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        2
    );
    delete_session(&connection, &second.id).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT id FROM capture_drafts", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "unrelated"
    );
}

#[test]
fn staged_question_answers_are_durable_and_reject_stale_option_ids() {
    let input = serde_json::json!({"questions":[{"id":"q1","text":"Which meal?","reason":"Choose a slot","required":true,
        "options":[{"id":"lunch","label":"Lunch","description":"Midday meal"}]}]});
    let request = AskUser::parse("local-question", &input,
        serde_json::json!([{"type":"tool_use","id":"local-question","name":"ask_user","input":input}])).unwrap();
    let mut chat = chat();
    chat.pending.push(PendingAction {
        id: "question-action".into(),
        kind: PendingKind::Questions {
            request,
            answers: Vec::new(),
        },
    });
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    create_session(&connection, &chat).unwrap();
    let PendingKind::Questions { answers, .. } = &mut chat.pending[0].kind else {
        unreachable!()
    };
    answers.push(AskAnswer {
        question_id: "q1".into(),
        option_id: Some("lunch".into()),
        text: String::new(),
    });
    save_session(&connection, &chat).unwrap();
    recover(&connection).unwrap();
    assert_eq!(
        session(&connection, &chat.id).unwrap().unwrap().pending,
        chat.pending
    );
    let PendingKind::Questions { answers, .. } = &mut chat.pending[0].kind else {
        unreachable!()
    };
    answers[0].option_id = Some("dinner".into());
    assert!(save_session(&connection, &chat).is_err());
}
#[test]
fn incomplete_review_can_be_discarded_without_weakening_saved_receipts() {
    use navi_finance::{currency::Currency, holdings::Kind};
    let incomplete = Record::Trade {
        day: "2026-11-28".parse().unwrap(),
        security: "fund".into(),
        currency: Currency::CNY,
        kind: Kind::Dividend,
        quantity: 0,
        price: 0,
        amount: 10,
        fee: 20,
        cash: None,
    };
    assert!(valid_records(std::slice::from_ref(&incomplete), false));
    assert!(!valid_records(std::slice::from_ref(&incomplete), true));
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut chat = chat();
    chat.messages[0].capture_id = Some("incomplete".into());
    create_session(&connection, &chat).unwrap();
    assert!(
        record_capture_outcome(
            &connection,
            "incomplete",
            std::slice::from_ref(&incomplete),
            RecordStatus::Saved
        )
        .is_err()
    );
    record_capture_outcome(
        &connection,
        "incomplete",
        &[incomplete],
        RecordStatus::Discarded,
    )
    .unwrap();
    assert_eq!(
        session(&connection, &chat.id)
            .unwrap()
            .unwrap()
            .record_actions[0]
            .status,
        RecordStatus::Discarded
    );
}
#[test]
fn retry_history_boundary_must_exist_in_the_saved_native_history() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut chat = chat();
    chat.messages[0].history_start = Some(chat.history.len());
    create_session(&connection, &chat).unwrap();
    assert_eq!(session(&connection, &chat.id).unwrap().unwrap(), chat);
    for invalid in [chat.history.len() + 1, MAX_MESSAGES + 1] {
        chat.messages[0].history_start = Some(invalid);
        assert!(save_session(&connection, &chat).is_err());
    }
    chat.messages[0].history_start = Some(0);
    save_session(&connection, &chat).unwrap();
}
#[test]
fn applied_record_targets_are_bounded_unique_historical_references() {
    let connection = navi_storage::memory(CHAT_SCHEMA).unwrap();
    let mut chat = chat();
    chat.messages[0].record_targets = vec!["completed-capture".into()];
    create_session(&connection, &chat).unwrap();
    assert_eq!(session(&connection, &chat.id).unwrap().unwrap(), chat);
    // Historical markers do not require a still-live draft or business record.
    assert!(linked_capture_ids(&connection).unwrap().is_empty());
    for invalid in [
        vec!["duplicate".into(); 2],
        vec!["../invalid".into()],
        (0..9).map(|index| format!("capture-{index}")).collect(),
    ] {
        chat.messages[0].record_targets = invalid;
        assert!(save_session(&connection, &chat).is_err());
    }
}
