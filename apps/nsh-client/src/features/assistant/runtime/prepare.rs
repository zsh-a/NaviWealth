//! Bind the owner submission to one segment, turn and persisted attempt.
use super::*;

pub(super) fn segment(
    fingerprint: &str,
    retry: bool,
    queued_id: Option<&str>,
    responding: bool,
) -> Result<Session, String> {
    ensure_current()?;
    let mut session = current().ok_or("session_missing")?;
    let changing_model = session
        .model_target
        .as_ref()
        .is_some_and(|target| target != fingerprint);
    // Reserve space for a bounded agent run before reaching the storage limit.
    let full = session.messages.len() >= 1000
        || session.history.len() >= 1000
        || serde_json::to_vec(&session)
            .map_err(|_| "assistant_storage")?
            .len()
            >= 1_500_000;
    let exact_action = retry
        || responding
        || session.editing_capture.is_some()
        || session.editing_extension.is_some();
    if is_archived_segment() && !exact_action && !can_compose() {
        return Err(copy(
            "Return to the latest messages to continue",
            "请回到最新消息继续",
        ));
    }
    if let Some(key) = queued_id {
        if full || changing_model || exact_action {
            return Err(copy("Review the waiting message", "请核对等待发送的消息"));
        }
        session.context.outbox.retain(|item| item.id != key);
    }
    if changing_model || (full && !exact_action) {
        if exact_action {
            return Err(copy(
                "This action belongs to an earlier model. Select that model to retry or revise it, or review the card directly.",
                "该操作属于先前的模型。请切回原模型重试或修订，或直接审核卡片。",
            ));
        }
        let thread = selected_thread().ok_or("thread_missing")?;
        let mut next = fresh_segment(session.composer.clone());
        next.attachments = session.attachments.clone();
        next.composer_day = session.composer_day.take();
        // Only move the submitted draft. Waiting messages belong to the old run.
        next.context.references = std::mem::take(&mut session.context.references);
        next.context.lens = session.context.lens.take();
        next.context.skill = session.context.skill.take();
        let resume = session.context.resume_task.take();
        if !changing_model {
            next.context.resume_task = resume;
        }
        session.composer.clear();
        session.attachments.clear();
        session.updated_at_ms = clock::now_ms().max(session.updated_at_ms);
        local(|c| {
            let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
            store::save_session(&tx, &session)?;
            store::append_segment(&tx, &thread, &next)?;
            tx.commit().map_err(|_| "assistant_storage".into())
        })?;
        refresh_summaries();
        select_segment(&next.id)?;
        session = next;
    }
    if exact_action && (session.messages.len() >= 1800 || session.history.len() >= 1800) {
        return Err(copy(
            "This context cannot run again. Review its pending cards directly.",
            "此历史上下文已满，请直接审核待确认卡片。",
        ));
    }
    Ok(session)
}

pub(super) struct Attempt {
    pub parent_task: Option<String>,
    pub turn_id: String,
    pub images: Vec<String>,
    pub record_day: Option<Day>,
    pub prompt: String,
}

pub(super) fn submit(
    session: &mut Session,
    text: &str,
    retry: bool,
    selection: Option<context::Selection>,
    queued: bool,
    answering: Option<&str>,
) -> Result<Attempt, String> {
    let resume = if queued {
        None
    } else {
        session.context.resume_task.take()
    };
    let parent_task = if !retry {
        answering
            .or(session.editing_capture.as_deref())
            .or(session.editing_extension.as_deref())
            .map(|source| local(|c| store::task_for_artifact(c, &session.id, source)))
            .transpose()?
            .flatten()
            .or(resume)
    } else {
        None
    };
    if session.messages.is_empty() && !session.context.named {
        session.title = if text.is_empty() {
            copy("Photo conversation", "图片对话")
        } else {
            text.chars().take(48).collect()
        };
    }
    let image_names = if retry {
        let (owner, attempt, start) = session.retry_attempt().ok_or("request_not_retryable")?;
        let prior_id = attempt.id.clone();
        let images = owner.request_images.clone();
        session.editing_capture = owner.editing_capture.clone();
        if let Some(turn) = session
            .messages
            .iter_mut()
            .rev()
            .find(|m| m.role == Role::User)
        {
            turn.retrieved.clear();
            turn.recalled.clear();
        }
        // A failure during summarization may leave no native suffix at all.
        let turn = session.history.split_off(start);
        if !turn.is_empty() {
            session.prior_attempts.insert(prior_id, turn);
        }
        images
    } else {
        conversation::request_images(session)?
    };
    if retry {
        session.context_summary = None;
        session.messages.push(Message {
            id: id(),
            role: Role::Tool,
            text: copy("Retry", "重试"),
            history_start: Some(session.history.len()),
            created_at_ms: clock::now_ms(),
            ..Default::default()
        });
    } else {
        session.messages.push(Message {
            id: id(),
            role: Role::User,
            turn_context: selection,
            references: std::mem::take(&mut session.context.references),
            skill: session.context.skill.take(),
            text: text.into(),
            record_day: session.composer_day.take(),
            lens: if session
                .context
                .lens
                .as_ref()
                .is_some_and(|l| l.source == "report")
            {
                session.context.lens.clone()
            } else {
                session.context.lens.take()
            },
            images: session.attachments.clone(),
            request_images: image_names.clone(),
            history_start: Some(session.history.len()),
            editing_capture: session.editing_capture.clone(),
            editing_extension: session.editing_extension.take(),
            created_at_ms: clock::now_ms(),
            ..Default::default()
        });
        if let Some(answering) = answering {
            session.pending.retain(|p| p.id != answering);
        }
        if !queued {
            session.composer.clear();
            session.attachments.clear();
        }
    }
    let (request_id, owner_created_at_ms, previous_message_at_ms, record_day) = {
        let (owner_index, owner) = session
            .messages
            .iter()
            .enumerate()
            .rev()
            .find(|(_, m)| m.role == Role::User)
            .ok_or("owner_message_missing")?;
        let previous = session.messages[..owner_index]
            .iter()
            .rev()
            .find(|m| m.role != Role::Tool)
            .map(|m| m.created_at_ms);
        (
            owner.id.clone(),
            owner.created_at_ms,
            previous,
            owner.record_day,
        )
    };
    let model_prompt = format_user_turn_prompt(
        text,
        owner_created_at_ms,
        previous_message_at_ms,
        record_day,
    );
    Ok(Attempt {
        parent_task,
        turn_id: request_id,
        images: image_names,
        record_day,
        prompt: model_prompt,
    })
}

pub(super) fn persist(
    session: &Session,
    run: &RunStart,
    answering: Option<&str>,
) -> Result<(), (&'static str, String)> {
    // Keep the diagnostic stage separate from the private database error.
    let mut stage = "assistant.storage";
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        stage = "assistant.save_session";
        store::save_session(&tx, session)?;
        stage = "assistant.start_run";
        store::start_run(&tx, run)?;
        if let Some(source) = answering {
            stage = "assistant.resolve";
            store::resolve_artifact(
                &tx,
                &session.id,
                source,
                ArtifactStatus::Completed,
                session.updated_at_ms,
            )?;
        }
        stage = "assistant.storage";
        if session.status == Status::Failed {
            store::finish_run(&tx, &run.run_id, RunStatus::Failed, session.updated_at_ms)?;
        }
        tx.commit().map_err(|_| "assistant_storage".into())
    })
    .map_err(|error| (stage, error))
}
