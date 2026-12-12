use super::*;
pub fn dismiss_pending(expected: &str) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let mut session = current().ok_or("session_missing")?;
    let Some(index) = session.pending.iter().position(|p| p.id == expected) else {
        return Err(copy(
            "This proposal has changed. Review it again.",
            "提议已改变，请重新核对。",
        ));
    };
    let action = session.pending.remove(index);
    if session.editing_extension.as_ref() == Some(&action.id) {
        session.editing_extension = None;
    }
    outcome(
        &mut session,
        ActionOutcome {
            proposal_id: action.id,
            status: ActionStatus::Dismissed,
            capture_id: None,
        },
    );
    session.updated_at_ms = clock::now_ms();
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::save_session(&tx, &session)?;
        store::resolve_artifact(
            &tx,
            &session.id,
            expected,
            ArtifactStatus::Dismissed,
            session.updated_at_ms,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    publish(session);
    Ok(())
}
pub fn confirm_pending(expected: &str, previous: Option<Memory>) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let mut session = current().ok_or("session_missing")?;
    let index = session
        .pending
        .iter()
        .position(|p| p.id == expected)
        .ok_or("proposal_missing")?;
    let action = session.pending[index].clone();
    match &action.kind {
        PendingKind::Memory { text, rule } => {
            let tx_result = local(|c| {
                let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
                memory::write(
                    &tx,
                    text,
                    previous.as_ref(),
                    Some(&session.id),
                    rule.clone(),
                )?;
                session.pending.remove(index);
                outcome(
                    &mut session,
                    ActionOutcome {
                        proposal_id: action.id.clone(),
                        status: ActionStatus::Confirmed,
                        capture_id: None,
                    },
                );
                session.updated_at_ms = clock::now_ms();
                session.messages.push(Message {
                    id: id(),
                    role: Role::Tool,
                    text: if previous.is_some() {
                        copy("Memory updated", "记忆已更新")
                    } else {
                        copy("Memory saved", "记忆已保存")
                    },
                    created_at_ms: session.updated_at_ms,
                    ..Default::default()
                });
                store::save_session(&tx, &session)?;
                store::resolve_artifact(
                    &tx,
                    &session.id,
                    expected,
                    ArtifactStatus::Completed,
                    session.updated_at_ms,
                )?;
                tx.commit().map_err(|_| "assistant_storage".into())
            });
            tx_result?;
            publish(session);
            refresh_memories()
        }
        PendingKind::Questions { .. } => Err(copy(
            "Answer the question or dismiss it",
            "请回答问题或忽略它",
        )),
        PendingKind::Capture { text } => {
            session.composer_day = None;
            session.composer = text.clone();
            session.pending.remove(index);
            session.updated_at_ms = clock::now_ms();
            local(|c| {
                let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
                store::save_session(&tx, &session)?;
                store::resolve_artifact(
                    &tx,
                    &session.id,
                    expected,
                    ArtifactStatus::Completed,
                    session.updated_at_ms,
                )?;
                tx.commit().map_err(|_| "assistant_storage".into())
            })?;
            publish(session);
            Ok(())
        }
        PendingKind::Records { proposal } => {
            conversation::import_proposal(&mut session, index, proposal.clone())?;
            publish(session);
            crate::features::capture::workflow::load()
        }
        PendingKind::Extension { .. } => Err(copy(
            "Review the extension and its permissions first.",
            "请先审查扩展与其权限。",
        )),
    }
}

#[derive(Clone)]
pub struct ExtensionProposalTarget {
    pub session_id: String,
    pub proposal_id: String,
    pub package: navi_extensions::Package,
}

pub(crate) fn pending_extension(
    session_id: &str,
    proposal_id: &str,
) -> Result<crate::features::extensions::extension_proposal::ExtensionDraft, String> {
    fn proposal(
        session: &Session,
        id: &str,
    ) -> Option<crate::features::extensions::extension_proposal::ExtensionDraft> {
        session.pending.iter().find_map(|action| {
            if action.id != id {
                return None;
            }
            match &action.kind {
                PendingKind::Extension { proposal } => Some((**proposal).clone()),
                _ => None,
            }
        })
    }
    let loaded = state().with_untracked(|s| {
        s.sessions
            .iter()
            .find(|session| session.id == session_id)
            .map(|session| proposal(session, proposal_id))
    });
    let result = match loaded {
        Some(result) => result,
        None => local(|c| store::session(c, session_id))?
            .and_then(|session| proposal(&session, proposal_id)),
    };
    result.ok_or_else(|| "extension_proposal_not_pending".into())
}

pub fn edit_pending_extension(proposal_id: &str) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let mut session = current().ok_or("session_missing")?;
    if session.composer_day.is_some() || !session.composer.trim().is_empty() {
        return Err(copy(
            "Finish or clear the unsent message before revising.",
            "请先发送或清空当前未发送的消息，再修改提案。",
        ));
    }
    let proposal = pending_extension(&session.id, proposal_id)?;
    session.composer = if crate::i18n::catalog::is_zh() {
        format!("修改待确认的「{}」扩展：", proposal.package.manifest.name)
    } else {
        format!(
            "Revise the pending extension {}: ",
            proposal.package.manifest.name
        )
    };
    session.editing_extension = Some(proposal_id.to_owned());
    session.updated_at_ms = clock::now_ms();
    local(|c| store::save_session(c, &session))?;
    publish(session);
    Ok(())
}

pub(crate) fn requested_extension_revision(session_id: &str) -> Option<String> {
    state().with_untracked(|s| {
        s.sessions
            .iter()
            .find(|s| s.id == session_id)?
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)?
            .editing_extension
            .clone()
    })
}

/// Replace only the exact pending card observed before the asynchronous metadata
/// check. The old draft remains reviewable if the check fails or the proposal
/// changes while the model is working.
pub(super) fn revise_extension(
    session_id: &str,
    proposal_id: &str,
    previous: &crate::features::extensions::extension_proposal::ExtensionDraft,
    replacement: crate::features::extensions::extension_proposal::ExtensionDraft,
) -> Result<Value, String> {
    if replacement.package.manifest.id != previous.package.manifest.id {
        return Err("extension_revision_id_changed".into());
    }
    let mut session = state()
        .with_untracked(|s| s.sessions.iter().find(|s| s.id == session_id).cloned())
        .ok_or("session_missing")?;
    let action = session.pending.iter_mut().find(|action| action.id == proposal_id
        && matches!(&action.kind, PendingKind::Extension{proposal} if proposal.as_ref() == previous))
        .ok_or("extension_proposal_changed")?;
    action.kind = PendingKind::Extension {
        proposal: Box::new(replacement),
    };
    session.updated_at_ms = clock::now_ms();
    local(|c| store::save_session(c, &session))?;
    publish(session);
    Ok(
        json!({"status":"awaiting_confirmation","proposal_id":proposal_id,
        "note":"The metadata-checked revision replaced the pending card. No package was installed or granted access."}),
    )
}

pub fn extension_target(
    session_id: &str,
    proposal_id: &str,
) -> Result<ExtensionProposalTarget, String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let package = pending_extension(session_id, proposal_id)
        .map_err(|_| {
            copy(
                "This extension proposal is no longer pending.",
                "扩展提案已不再待确认。",
            )
        })?
        .package;
    Ok(ExtensionProposalTarget {
        session_id: session_id.into(),
        proposal_id: proposal_id.into(),
        package,
    })
}

/// Invoked only inside the owner-confirmed package version transaction. The
/// proposal must still exist with the exact reviewed package; otherwise both
/// the installation and the conversation outcome roll back.
pub fn finish_extension_in_transaction(
    connection: &rusqlite::Connection,
    target: &ExtensionProposalTarget,
) -> rusqlite::Result<Session> {
    use crate::features::extensions::extension_proposal::ExtensionReceipt;
    if untracked(busy) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut session = store::session(connection, &target.session_id)
        .map_err(|_| rusqlite::Error::InvalidQuery)?
        .ok_or(rusqlite::Error::InvalidQuery)?;
    let index = session.pending.iter().position(|action| action.id == target.proposal_id
        && matches!(&action.kind, PendingKind::Extension { proposal } if proposal.package == target.package))
        .ok_or(rusqlite::Error::InvalidQuery)?;
    let action = session.pending.remove(index);
    if session.editing_extension.as_ref() == Some(&action.id) {
        session.editing_extension = None;
    }
    outcome(
        &mut session,
        ActionOutcome {
            proposal_id: action.id,
            status: ActionStatus::Confirmed,
            capture_id: None,
        },
    );
    session.updated_at_ms = clock::now_ms().max(session.updated_at_ms);
    let manifest = &target.package.manifest;
    let receipt_id = id();
    session.messages.push(Message {
        id: receipt_id.clone(),
        role: Role::Tool,
        text: String::new(),
        created_at_ms: session.updated_at_ms,
        extension_receipt: Some(ExtensionReceipt {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
        }),
        ..Default::default()
    });
    store::save_session(connection, &session).map_err(|_| rusqlite::Error::InvalidQuery)?;
    store::resolve_artifact(
        connection,
        &session.id,
        &target.proposal_id,
        ArtifactStatus::Completed,
        session.updated_at_ms,
    )
    .map_err(|_| rusqlite::Error::InvalidQuery)?;
    store::register_followup_artifact(
        connection,
        &session.id,
        &target.proposal_id,
        ArtifactKind::ExtensionReceipt,
        &receipt_id,
        &manifest.name,
        session.updated_at_ms,
    )
    .map_err(|_| rusqlite::Error::InvalidQuery)?;
    Ok(session)
}

pub fn publish_extension_completion(session: Session) {
    publish(session);
}

/// A host-mediated one-call event review is not a provider tool turn. Store
/// its checked result and provenance as a typed local receipt in the main
/// thread, with its own context so existing unsent work is untouched. Subsequent
/// explicit model sends include that snapshot as local context.
pub(crate) fn save_event_review(
    receipt: crate::features::review::event_review::EventReviewReceipt,
    target: String,
) -> Result<(), String> {
    if busy()
        || receipt.reading().is_none()
        || settings::ready_account().is_none_or(|a| a.fingerprint() != target)
    {
        return Err(copy(
            "Event review is no longer current",
            "本次事件复盘已失效",
        ));
    }
    let mut session = fresh_segment(String::new());
    let snapshot = &receipt.snapshot;
    let now = clock::now_ms().max(session.updated_at_ms);
    session.title = format!(
        "{} · {}",
        copy("Event review", "事件复盘"),
        snapshot.event_name
    );
    session.model_target = Some(target);
    session.updated_at_ms = now;
    session.messages.push(Message {
        id: id(),
        role: Role::User,
        created_at_ms: now,
        text: format!(
            "{} · {} {} {}",
            copy("Review this event", "复盘这次事件"),
            snapshot.event_name,
            snapshot.day,
            snapshot.time
        ),
        ..Default::default()
    });
    session.messages.push(Message {
        id: id(),
        role: Role::Tool,
        created_at_ms: now,
        event_review_receipt: Some(receipt),
        ..Default::default()
    });
    persist_external_receipt(&session, ArtifactKind::EventReviewReceipt)?;
    refresh_summaries();
    select_segment(&session.id)
}

/// Preserve a checked extension-generated result as a local conversation
/// receipt, without changing or overwriting the owner's selected conversation.
pub(crate) fn save_model_task(
    receipt: crate::features::extensions::extension_model::ModelTaskReceipt,
    target: String,
) -> Result<(), String> {
    if busy()
        || !receipt.check()
        || settings::ready_account().is_none_or(|account| account.fingerprint() != target)
    {
        return Err(copy("AI task is no longer current", "本次 AI 任务已失效"));
    }
    let now = clock::now_ms();
    let title = format!("{} · {}", copy("AI task", "AI 任务"), receipt.task.label);
    let session = Session {
        id: id(),
        title: title.clone(),
        created_at_ms: now,
        updated_at_ms: now,
        model_target: Some(target),
        messages: vec![
            Message {
                id: id(),
                role: Role::User,
                text: title,
                created_at_ms: now,
                ..Default::default()
            },
            Message {
                id: id(),
                role: Role::Tool,
                model_task_receipt: Some(receipt),
                created_at_ms: now,
                ..Default::default()
            },
        ],
        ..Session::default()
    };
    persist_external_receipt(&session, ArtifactKind::ModelTaskReceipt)?;
    publish(session);
    Ok(())
}

pub(super) fn persist_external_receipt(
    session: &Session,
    kind: ArtifactKind,
) -> Result<(), String> {
    let owner = session.messages.first().ok_or("owner_message_missing")?;
    let receipt = session.messages.last().ok_or("receipt_missing")?;
    let run = RunStart {
        task_id: id(),
        thread_id: MAIN_THREAD_ID.into(),
        segment_id: session.id.clone(),
        turn_id: owner.id.clone(),
        run_id: id(),
        message_id: owner.id.clone(),
        title: session.title.clone(),
        started_at_ms: session.created_at_ms,
        parent_task: None,
    };
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::append_segment(&tx, MAIN_THREAD_ID, session)?;
        store::start_run(&tx, &run)?;
        store::register_artifact(
            &tx,
            &run.run_id,
            kind,
            &receipt.id,
            &session.title,
            session.updated_at_ms,
        )?;
        store::finish_run(
            &tx,
            &run.run_id,
            RunStatus::Succeeded,
            session.updated_at_ms,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })
}

pub(super) fn append_active_model_receipt(
    session_id: &str,
    receipt: crate::features::extensions::extension_model::ModelTaskReceipt,
) -> Result<(), String> {
    if !receipt.check() {
        return Err("invalid_model_task_receipt".into());
    }
    let mut session = state()
        .with_untracked(|s| s.sessions.iter().find(|s| s.id == session_id).cloned())
        .ok_or("session_missing")?;
    let now = clock::now_ms().max(session.updated_at_ms);
    let label = receipt.task.label.clone();
    let message_id = id();
    session.updated_at_ms = now;
    session.messages.push(Message {
        id: message_id.clone(),
        role: Role::Tool,
        model_task_receipt: Some(receipt),
        created_at_ms: now,
        ..Default::default()
    });
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::save_session(&tx, &session)?;
        register_active_artifact(
            &tx,
            session_id,
            ArtifactKind::ModelTaskReceipt,
            &message_id,
            &label,
            now,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    publish(session);
    Ok(())
}

/// Desktop visual fixture; the ordinary package check and pending-card store
/// are used, and neither a model request nor a live extension run is started.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn preview_extension_proposal(open: impl FnOnce() + 'static) {
    tasks::spawn_app(async {
        let result = async {
            let source = include_str!("../../../tests/fixtures/extensions/event-contribution-probe.json");
            let args = json!({
                "summary":copy("Track two check-ins and show today’s progress.", "记录两项打卡，查看今日进度。"),
                "source_json":source
            });
            let proposal = crate::features::assistant::extension_drafts::prepare(&args).await?;
            new_topic()?;
            let session = current().ok_or("session_missing")?;
            let at = clock::now_ms();
            mutate_session(&session.id, |s| {
                s.title = copy("Event contribution probe", "打卡扩展示例");
                s.messages.push(Message {
                    id: id(), role: Role::User, text: copy("Build a daily check-in extension.", "帮我创建每日打卡扩展。"), created_at_ms: at, ..Default::default()
                });
            });
            save(&session.id)?;
            propose(&session.id, PendingKind::Extension { proposal: Box::new(proposal) })?;
            open();
            Ok::<_,String>(())
        }.await;
        if let Err(error) = result {
            log::warn!("preview: could not seed extension proposal: {error}");
        }
    });
}
