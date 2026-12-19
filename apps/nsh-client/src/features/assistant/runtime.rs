//! Cancellable provider loop, event checkpoints and guarded tool dispatch.
use super::*;
type QueuedPreview = Arc<Mutex<Option<Box<AgentEvent>>>>;

enum WorkerEvent {
    Steering(oneshot::Sender<Option<String>>),
    Preview(QueuedPreview),
    Model(Event),
    Tool {
        name: String,
        args: Value,
        reply: oneshot::Sender<Result<Value, String>>,
    },
    Finished(Result<RunResult, String>, Option<store::RunMetrics>),
}
struct CancelOnDrop(CancellationToken);
impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub fn send(text: String, selection: context::Selection) -> Result<(), String> {
    send_turn(text, false, selection.submitted(), None)
}

pub fn retry() -> Result<(), String> {
    let text = with_current(|current| {
        let session = current?;
        let (owner, _, _) = session.retry_attempt()?;
        Some(queue::retry_text(session, owner))
    })
    .ok_or("request_not_retryable")?;
    send_turn(text, true, None, None)
}

pub(super) fn send_queued(item: &queue::Queued) -> Result<(), String> {
    send_turn(
        item.text.clone(),
        false,
        Some(context::Selection::without_search()),
        Some(&item.id),
    )
}

fn send_turn(
    text: String,
    retry: bool,
    selection: Option<context::Selection>,
    queued_id: Option<&str>,
) -> Result<(), String> {
    if crate::extension_host::external_busy() {
        return Err(copy("Finish the extension task first", "请先完成扩展任务"));
    }
    let text = text.trim().to_owned();
    if (text.is_empty()
        && with_current(|s| {
            s.is_none_or(|s| {
                if retry {
                    s.retry_attempt()
                        .is_none_or(|(owner, _, _)| owner.request_images.is_empty())
                } else {
                    s.attachments.is_empty()
                }
            })
        }))
        || text.chars().count() > 8000
    {
        return Err(copy(
            "Enter up to 8,000 characters",
            "请输入不超过 8,000 字的消息",
        ));
    }
    if busy() {
        return Err(copy("A task is already running", "已有任务正在运行"));
    }
    let account =
        settings::ready_account().ok_or_else(|| copy("Configure a model first", "请先配置模型"))?;
    if !consented() {
        return Err(copy(
            "Confirm the model destination first",
            "请先确认模型的数据发送范围",
        ));
    }
    let online = network().online();
    if retry && !online {
        state().update(|s| s.error = Some(assistant_tools::error_text("NET-OFFLINE")));
        return Ok(());
    }
    let runtime = online.then(runtime).transpose()?;
    ensure_current()?;
    let mut session = current().ok_or("session_missing")?;
    let fingerprint = access::target(&account);
    let changing_model = session
        .model_target
        .as_ref()
        .is_some_and(|target| target != &fingerprint);
    // Reserve space for a bounded agent run before reaching the storage limit.
    let full = session.messages.len() >= 1000
        || session.history.len() >= 1000
        || serde_json::to_vec(&session)
            .map_err(|_| "assistant_storage")?
            .len()
            >= 1_500_000;
    let answering = state().with_untracked(|s| s.answering.clone());
    let responding = answering.is_some();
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
        session.workspace.outbox.retain(|item| item.id != key);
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
        next.workspace = std::mem::take(&mut session.workspace);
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
    let parent_task = if !retry {
        answering
            .as_deref()
            .or(session.editing_capture.as_deref())
            .or(session.editing_extension.as_deref())
            .map(|source| local(|c| store::task_for_artifact(c, &session.id, source)))
            .transpose()?
            .flatten()
    } else {
        None
    };
    if session.messages.is_empty() && !session.workspace.named {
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
        // A failure during summarization may leave no native suffix at all.
        let turn = session.history.split_off(start);
        if !turn.is_empty() {
            session.prior_attempts.insert(prior_id, turn);
        }
        images
    } else {
        conversation::request_images(&session)?
    };
    let thread = selected_thread().ok_or("thread_missing")?;
    let image_inputs = conversation::image_inputs(&image_names)?;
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
            references: std::mem::take(&mut session.workspace.references),
            skill_scope: session.workspace.skill_scope.take(),
            text: text.clone(),
            record_day: session.composer_day.take(),
            lens: if session
                .workspace
                .lens
                .as_ref()
                .is_some_and(|l| l.source == "report")
            {
                session.workspace.lens.clone()
            } else {
                session.workspace.lens.take()
            },
            images: session.attachments.clone(),
            request_images: image_names.clone(),
            history_start: Some(session.history.len()),
            editing_capture: session.editing_capture.clone(),
            editing_extension: session.editing_extension.take(),
            created_at_ms: clock::now_ms(),
            ..Default::default()
        });
        if let Some(answering) = state().with_untracked(|s| s.answering.clone()) {
            session.pending.retain(|p| p.id != answering);
        }
        if queued_id.is_none() {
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
    let allow_revise = queued_id.is_none()
        && record_day.is_none()
        && (session.editing_capture.is_some()
            || conversation::has_recent_pending_draft(
                &session,
                conversation::IMPLICIT_REVISION_MAX_AGE_MINUTES,
            ));
    let model_prompt = format_user_turn_prompt(
        &text,
        owner_created_at_ms,
        previous_message_at_ms,
        record_day,
    );
    let draft_snapshots = session
        .messages
        .iter()
        .filter_map(|m| m.capture_id.as_deref())
        .filter_map(crate::features::capture::workflow::get)
        .map(|d| (d.id.clone(), d))
        .collect();
    let extension_tools = crate::extension_host::RegisteredTools::capture();
    let scope = session
        .messages
        .iter()
        .rev()
        .find(|m| m.role == Role::User)
        .and_then(|m| m.skill_scope.clone());
    if let Some(scope) = &scope {
        scope.check_available(&extension_tools)?;
    }
    let (system_prompt, allow_search, excerpts) =
        context::assemble(&mut session, &thread, &image_names, online, &fingerprint)?;
    let earlier_context = if online && session.context_summary.is_none() {
        let mut earlier = local(|c| store::earlier_context(c, &thread, &session.id, &fingerprint))?;
        earlier.excerpts = excerpts;
        Some(earlier)
    } else {
        None
    };
    let recall = !session.workspace.pause_memory;
    session.status = if online {
        Status::Running
    } else {
        Status::Failed
    };
    session.model_target = Some(fingerprint.clone());
    session.updated_at_ms = clock::now_ms();
    let session_id = session.id.clone();
    let activity_message = session
        .messages
        .last()
        .ok_or("owner_message_missing")?
        .id
        .clone();
    if !online && let Some(attempt) = session.messages.last_mut() {
        attempt.failure_note = Some(assistant_tools::error_text("NET-OFFLINE"));
    }
    let run_id = id();
    let run = RunStart {
        task_id: id(),
        thread_id: thread,
        segment_id: session_id.clone(),
        turn_id: request_id.clone(),
        run_id: run_id.clone(),
        message_id: activity_message.clone(),
        title: if text.is_empty() {
            copy("Photo request", "图片请求")
        } else {
            text.chars().take(100).collect()
        },
        started_at_ms: session.updated_at_ms,
        parent_task,
    };
    let diagnostics = Operation::start("assistant", "assistant.run");
    let stored = local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::save_session(&tx, &session)?;
        store::start_run(&tx, &run)?;
        if let Some(source) = &answering {
            store::resolve_artifact(
                &tx,
                &session_id,
                source,
                ArtifactStatus::Completed,
                session.updated_at_ms,
            )?;
        }
        if !online {
            store::finish_run(&tx, &run_id, RunStatus::Failed, session.updated_at_ms)?;
        }
        tx.commit().map_err(|_| "assistant_storage".into())
    });
    if let Err(error) = stored {
        diagnostics.finish_as("failed", "assistant.storage");
        return Err(error);
    }
    let Some(runtime) = runtime else {
        // Known offline: preserve the submitted owner turn and its failed attempt.
        publish(session);
        state().update(|s| {
            s.answering = None;
            s.error = None;
        });
        diagnostics.finish_as("failed", "assistant.offline");
        return Ok(());
    };
    let history = session.history.clone();
    let context_summary = session.context_summary.clone();
    publish(session);
    let generation = IDS.fetch_add(1, Ordering::Relaxed);
    state().update(|s| {
        if let Some(key) = queued_id {
            s.permits.retain(|id| id != key);
        } else {
            s.permits.clear();
        }
        s.running = Some(session_id.clone());
        s.run_id = Some(run_id.clone());
        s.active_images = image_names;
        s.draft_snapshots = draft_snapshots;
        s.request_id = request_id;
        s.attempt_id = activity_message.clone();
        s.answering = None;
        s.generation = generation;
        s.error = None;
        s.activity = copy("Waiting for the model…", "等待模型响应…");
    });
    let cancel = CancellationToken::new();
    CANCEL.with(|c| *c.borrow_mut() = Some(cancel.clone()));
    let (tx, rx) = mpsc::unbounded();
    let callback = tx.clone();
    // rpi's MessageUpdate carries the complete partial message. Queue only the
    // latest snapshot between lifecycle events, even if the UI thread is busy.
    let queued = Mutex::new(None::<QueuedPreview>);
    let started = std::time::Instant::now();
    let first_text = Arc::new(std::sync::OnceLock::new());
    let received = first_text.clone();
    let events = Arc::new(move |event| {
        let mut queued = queued.lock().expect("preview queue");
        match event {
            Event::Agent(native) if matches!(*native, AgentEvent::MessageUpdate { .. }) => {
                if received.get().is_none()
                    && let AgentEvent::MessageUpdate {
                        assistant_message_event: AssistantMessageEvent::TextDelta { delta, .. },
                        ..
                    } = &*native
                    && !delta.is_empty()
                {
                    let _ = received.set(started.elapsed().as_millis() as u64);
                }

                if let Some(slot) = queued.as_ref()
                    && let Some(pending) = slot.lock().expect("preview slot").as_mut()
                {
                    *pending = native;
                    return;
                }
                let slot = Arc::new(Mutex::new(Some(native)));
                *queued = Some(slot.clone());
                let _ = callback.unbounded_send(WorkerEvent::Preview(slot));
            }
            event => {
                *queued = None;
                let _ = callback.unbounded_send(WorkerEvent::Model(event));
            }
        }
    });
    let callback = tx.clone();
    let key = search_key();
    // Health-only skills must not gain access to payment amounts.
    let allow_dining = scope
        .as_ref()
        .is_none_or(|s| s.allows("summarize_health") && s.allows("summarize_finances"));
    let handler: navi_assistant::ToolHandler = Arc::new(move |name, args| {
        let callback = callback.clone();
        let key = key.clone();
        Box::pin(async move {
            match name.as_str() {
                "summarize_health" if !allow_dining && args.get("dining_currency").is_some() => {
                    Err("invalid_tool_arguments".into())
                }
                "web_search" => {
                    assistant_web::search(assistant_tools::string(&args, "query", 500)?, &key).await
                }
                "web_fetch" => {
                    assistant_web::fetch(assistant_tools::string(&args, "url", 4096)?).await
                }
                _ => {
                    let (reply, result) = oneshot::channel();
                    callback
                        .unbounded_send(WorkerEvent::Tool { name, args, reply })
                        .map_err(|_| "assistant_cancelled")?;
                    result.await.map_err(|_| "assistant_cancelled".to_owned())?
                }
            }
        })
    });
    let model_identity = (account.model.clone(), fingerprint);
    let mut config = account.assistant_config(system_prompt, Limits::default(), context_summary);
    config.earlier_context = earlier_context;
    let mut tools = assistant_tools::specs_for(allow_revise, allow_dining);
    tools.retain(|t| match t.name.as_str() {
        "memory_search" => allow_search,
        "propose_memory" => recall,
        _ => true,
    });
    let tools = tools
        .into_iter()
        .chain(extension_tools.specs())
        .filter(|t| scope.as_ref().is_none_or(|s| s.allows(&t.name)))
        .take(navi_assistant::MAX_TOOLS)
        .collect::<Vec<_>>();
    let handler = orchestration::bind(&tools, handler);
    let worker_cancel = cancel.clone();
    let control = tx.clone();
    let steering: navi_assistant::Steering = Arc::new(move || {
        let (reply, answer) = oneshot::channel();
        let _ = control.unbounded_send(WorkerEvent::Steering(reply));
        Box::pin(async move { answer.await.ok().flatten() })
    });
    runtime.spawn(async move {
        let result = navi_assistant::run_interactive(
            config,
            history,
            model_prompt,
            image_inputs,
            tools,
            handler,
            events,
            worker_cancel,
            Some(steering),
        )
        .await;
        let metrics = result.as_ref().ok().map(|run| store::RunMetrics {
            requests: run.requests,
            tokens: u64::try_from(run.usage.total_tokens)
                .ok()
                .filter(|n| *n > 0),
            elapsed_ms: started.elapsed().as_millis() as u64,
            first_text_ms: first_text.get().copied(),
        });
        let _ = tx.unbounded_send(WorkerEvent::Finished(result, metrics));
    });
    tasks::spawn_app(drive(
        session_id,
        activity_message,
        (generation, diagnostics),
        cancel,
        rx,
        extension_tools,
        model_identity,
    ));
    Ok(())
}

async fn drive(
    session_id: String,
    activity_message: String,
    (generation, diagnostics): (u64, Operation),
    cancel: CancellationToken,
    mut rx: mpsc::UnboundedReceiver<WorkerEvent>,
    extension_tools: crate::extension_host::RegisteredTools,
    model_identity: (String, String),
) {
    let _guard = CancelOnDrop(cancel.clone());
    let mut settled_steps = 0;
    let mut settled_rounds = 0;
    let mut new_reply = true;
    let mut storage_failure = false;
    let mut summary_notified = false;
    let mut trim_notified = false;
    while let Some(event) = rx.next().await {
        if !state().with_untracked(|s| {
            s.generation == generation && s.running.as_deref() == Some(&session_id)
        }) {
            break;
        }
        // A stopped run may have queued many tiny display deltas. Drain them
        // without rebuilding the UI; retain checkpoints and tool cancellation
        // replies so durable history still closes cleanly.
        if cancel.is_cancelled()
            && matches!(
                &event,
                WorkerEvent::Preview(_)
                    | WorkerEvent::Model(Event::Agent(_) | Event::ContextTrimmed { .. })
            )
        {
            continue;
        }
        match event {
            WorkerEvent::Steering(reply) => {
                let text = if cancel.is_cancelled() || reply.is_canceled() {
                    None
                } else {
                    match queue::pull() {
                        Ok(text) => text,
                        Err(problem) => {
                            state().update(|s| s.error = Some(problem));
                            None
                        }
                    }
                };
                if text.is_some() {
                    new_reply = true;
                }
                let _ = reply.send(text);
            }
            WorkerEvent::Model(Event::SummaryStarted) => {
                if !cancel.is_cancelled() {
                    diagnostics.stage("started", "assistant.summary");
                    state().update(|s| {
                        s.activity = copy("Summarizing earlier conversation…", "正在整理早期对话…")
                    });
                }
            }
            WorkerEvent::Model(Event::EarlierSummaryUpdated {
                segment_id,
                summary,
            }) => {
                if cancel.is_cancelled() {
                    continue;
                }
                let result = local(|c| {
                    let mut archived = store::session(c, &segment_id)?.ok_or("session_missing")?;
                    if archived.model_target.as_ref() != Some(&model_identity.1) {
                        return Err("assistant_summary".into());
                    }
                    archived.context_summary = Some(summary);
                    store::save_session(c, &archived)
                });
                if result.is_err() {
                    storage_failure = true;
                    cancel.cancel();
                    diagnostics.stage("failed", "assistant.summary");
                } else {
                    diagnostics.stage("success", "assistant.summary");
                    state()
                        .update(|s| s.activity = copy("Waiting for the model…", "等待模型响应…"));
                }
            }
            WorkerEvent::Model(Event::SummaryUpdated { summary, history }) => {
                if cancel.is_cancelled() {
                    continue;
                }
                // The digest binds the summary to this exact native prefix.
                // Keep both in one session update, including on recovery/backup.
                mutate_session(&session_id, |s| {
                    s.history = history;
                    s.context_summary = Some(summary);
                    if summary_notified {
                        return;
                    }
                    summary_notified = true;
                    s.messages.push(Message {
                        id: id(),
                        role: Role::Tool,
                        text: copy(
                            "Earlier conversation summarized; the original messages remain saved.",
                            "已整理早期对话，原始消息仍保存在本地。",
                        ),
                        created_at_ms: clock::now_ms(),
                        ..Default::default()
                    });
                });
                if save(&session_id).is_err() {
                    storage_failure = true;
                    diagnostics.stage("failed", "assistant.summary");
                    cancel.cancel();
                    state().update(|s| {
                        s.error = Some(copy("Could not save the conversation", "对话保存失败"))
                    });
                } else {
                    diagnostics.stage("success", "assistant.summary");
                    state()
                        .update(|s| s.activity = copy("Waiting for the model…", "等待模型响应…"));
                }
            }
            WorkerEvent::Tool { name, args, reply } => {
                if name == "memory_search" {
                    let result = recall::search(&session_id, &args, generation, &cancel).await;
                    let _ = reply.send(result);
                    continue;
                }
                if name == "search_conversation_history" {
                    let result = match assistant_tools::string(&args, "query", 500) {
                        Ok(query) if !cancel.is_cancelled() => {
                            search_thread_history(session_id.clone(), query.to_owned()).await
                        }
                        Ok(_) => Err("assistant_cancelled".into()),
                        Err(error) => Err(error),
                    };
                    let current = !cancel.is_cancelled()
                        && state().with_untracked(|s| {
                            s.generation == generation && s.running.as_deref() == Some(&session_id)
                        });
                    let _ = reply.send(if current {
                        result
                    } else {
                        Err("assistant_cancelled".into())
                    });
                    continue;
                }
                if let Some(result) = extension_tools
                    .execute(&name, &args, &cancel, &model_identity.0)
                    .await
                {
                    let result = if cancel.is_cancelled()
                        || !state().with_untracked(|s| {
                            s.generation == generation && s.running.as_deref() == Some(&session_id)
                        })
                        || settings::ready_account()
                            .is_none_or(|a| access::target(&a) != model_identity.1)
                    {
                        Err("assistant_cancelled".into())
                    } else {
                        result.and_then(|execution| {
                            if let Some(receipt) = execution.receipt {
                                append_active_model_receipt(&session_id, receipt)?;
                            }
                            Ok(execution.value)
                        })
                    };
                    let _ = reply.send(result);
                    continue;
                }
                if name == "propose_extension" {
                    let result = if cancel.is_cancelled() {
                        Err("assistant_cancelled".into())
                    } else {
                        let prepared = async {
                            let target =
                                crate::features::assistant::extension_drafts::revision_target(
                                    &session_id,
                                    &args,
                                )?;
                            let proposal =
                                crate::features::assistant::extension_drafts::prepare(&args)
                                    .await?;
                            Ok::<_, String>((proposal, target))
                        }
                        .await;
                        match prepared {
                            Ok((proposal, target))
                                if !cancel.is_cancelled()
                                    && state().with_untracked(|s| {
                                        s.generation == generation
                                            && s.running.as_deref() == Some(&session_id)
                                    }) =>
                            {
                                if let Some((id, previous)) = target {
                                    revise_extension(&session_id, &id, &previous, proposal)
                                } else {
                                    propose(
                                        &session_id,
                                        PendingKind::Extension {
                                            proposal: Box::new(proposal),
                                        },
                                    )
                                }
                            }
                            Ok(_) => Err("assistant_cancelled".into()),
                            Err(error) => Err(error),
                        }
                    };
                    let _ = reply.send(result);
                    continue;
                }
                let result = if cancel.is_cancelled() {
                    Err("assistant_cancelled".into())
                } else {
                    assistant_tools::execute(&session_id, &name, &args)
                };
                let _ = reply.send(result);
            }
            WorkerEvent::Preview(slot) => {
                let native = slot
                    .lock()
                    .expect("preview slot")
                    .take()
                    .expect("queued snapshot");
                let AgentEvent::MessageUpdate {
                    message,
                    assistant_message_event,
                    ..
                } = *native
                else {
                    unreachable!()
                };
                state().update(|state| {
                    let Some(session) = state.sessions.iter_mut().find(|s| s.id == session_id)
                    else {
                        return;
                    };
                    // A partial sentence can become numeric with the next token.
                    // Publish commentary on a structured report only once complete.
                    let text = if studio::has_report(session) {
                        String::new()
                    } else {
                        Content::text_only(&message.content, "\n")
                    };
                    if let Some(attempt) = session
                        .messages
                        .iter_mut()
                        .rev()
                        .find(|m| m.id == activity_message)
                    {
                        store::append_live_preview(
                            &mut attempt.run_steps,
                            settled_steps,
                            settled_rounds + 1,
                            &message.content,
                            text.trim().chars().count(),
                        );
                    }
                    state.activity = match assistant_message_event {
                        AssistantMessageEvent::TextDelta { .. } => {
                            copy("Receiving reply…", "正在接收回复…")
                        }
                        AssistantMessageEvent::ThinkingStart { .. }
                        | AssistantMessageEvent::ThinkingDelta { .. } => {
                            copy("Model is thinking…", "模型正在思考…")
                        }
                        _ => copy("Waiting for the model…", "等待模型响应…"),
                    };
                    if text.is_empty() {
                        return;
                    }
                    if !new_reply
                        && let Some(last) = session
                            .messages
                            .last_mut()
                            .filter(|m| m.role == Role::Assistant && m.capture_id.is_none())
                    {
                        last.text = text;
                    } else {
                        session.messages.push(Message {
                            id: id(),
                            role: Role::Assistant,
                            text,
                            created_at_ms: clock::now_ms(),
                            ..Default::default()
                        });
                    }
                    new_reply = false;
                });
            }
            WorkerEvent::Model(Event::Agent(native)) => match *native {
                AgentEvent::ToolExecutionStart {
                    tool_call_id,
                    tool_name,
                    ..
                } => {
                    diagnostics.stage("started", "assistant.tool");
                    new_reply = true;
                    let label = assistant_tools::label(&tool_name);
                    state().update(|s| {
                        if let Some(session) = s.sessions.iter_mut().find(|v| v.id == session_id)
                            && let Some(attempt) = session
                                .messages
                                .iter_mut()
                                .rev()
                                .find(|m| m.id == activity_message)
                        {
                            store::mark_tool_running(
                                &mut attempt.run_steps,
                                &tool_call_id,
                                &tool_name,
                            );
                        }
                        s.activity = label;
                    });
                }
                AgentEvent::ToolExecutionEnd {
                    tool_call_id,
                    is_error,
                    ..
                } => {
                    diagnostics.stage(
                        if is_error { "failed" } else { "success" },
                        "assistant.tool",
                    );
                    state().update(|s| {
                        if let Some(session) = s.sessions.iter_mut().find(|v| v.id == session_id)
                            && let Some(attempt) = session
                                .messages
                                .iter_mut()
                                .rev()
                                .find(|m| m.id == activity_message)
                        {
                            store::mark_tool_finished(
                                &mut attempt.run_steps,
                                &tool_call_id,
                                is_error,
                            );
                        }
                        s.activity = copy("Waiting for the model…", "等待模型响应…");
                    });
                }
                _ => {}
            },
            WorkerEvent::Model(Event::ContextTrimmed { .. }) => {
                if trim_notified {
                    continue;
                }
                trim_notified = true;
                state().update(|s| s.activity = copy("Waiting for the model…", "等待模型响应…"));
                mutate_session(&session_id, |s| {
                    s.messages.push(Message {
                        id: id(),
                        role: Role::Tool,
                        text: copy(
                            "Some earlier messages are outside this request's context; the originals remain saved.",
                            "部分早期消息未纳入本次上下文，原始消息仍已保存。",
                        ),
                    created_at_ms: clock::now_ms(), ..Default::default()
})
                });
            }
            WorkerEvent::Model(Event::Checkpoint(history)) => {
                mutate_session(&session_id, |s| {
                    (settled_steps, settled_rounds) = s.checkpoint(history, &activity_message)
                });
                if save(&session_id).is_err() {
                    storage_failure = true;
                    cancel.cancel();
                    state().update(|s| {
                        s.error = Some(copy("Could not save the conversation", "对话保存失败"))
                    });
                }
            }
            WorkerEvent::Finished(result, metrics) => {
                let was_cancelled = cancel.is_cancelled();
                let failure = result.as_ref().err().cloned();
                mutate_session(&session_id, |s| {
                    if let Some(attempt) = s.messages.iter_mut().find(|m| m.id == activity_message)
                    {
                        attempt.metrics = metrics;
                        attempt.failure_note = if was_cancelled {
                            Some(copy("Stopped", "已停止"))
                        } else {
                            failure.as_deref().map(assistant_tools::error_text)
                        };
                    }
                    s.status = if was_cancelled {
                        Status::Interrupted
                    } else if result.is_err() {
                        Status::Failed
                    } else {
                        Status::Idle
                    };
                    if let Ok(mut result) = result {
                        result.text = studio::narrative(s, result.text);
                        s.history = result.history;
                        if !was_cancelled {
                            s.context_summary = result.context_summary;
                        }
                        if !result.text.is_empty() {
                            if let Some(last) = s
                                .messages
                                .last_mut()
                                .filter(|m| m.role == Role::Assistant && m.capture_id.is_none())
                            {
                                last.text = result.text;
                            } else {
                                s.messages.push(Message {
                                    id: id(),
                                    role: Role::Assistant,
                                    text: result.text,
                                    created_at_ms: clock::now_ms(),
                                    ..Default::default()
                                });
                            }
                        }
                    }
                });
                let terminal = if was_cancelled {
                    RunStatus::Cancelled
                } else if failure.is_some() {
                    RunStatus::Failed
                } else {
                    RunStatus::Succeeded
                };
                let saved = finish_active_run(&session_id, &activity_message, terminal);
                if saved.is_err() || storage_failure {
                    diagnostics.finish_as("failed", "assistant.storage");
                } else if was_cancelled {
                    diagnostics.finish("cancelled");
                } else if let Some(code) = &failure {
                    diagnostics.finish_as("failed", diagnostic_failure(code));
                } else {
                    diagnostics.finish("success");
                }
                let deliver =
                    saved.is_ok() && !storage_failure && (was_cancelled || failure.is_none());
                state().update(|s| {
                    s.running = None;
                    s.run_id = None;
                    s.sessions
                        .retain(|session| s.selected.as_ref() == Some(&session.id));
                    s.activity = String::new();
                    if saved.is_err() {
                        s.error = Some(copy("Could not save the conversation", "对话保存失败"));
                    }
                });
                CANCEL.with(|c| *c.borrow_mut() = None);
                if deliver {
                    queue::advance(&session_id, was_cancelled);
                }
                return;
            }
        }
    }
    if state()
        .with_untracked(|s| s.generation == generation && s.running.as_deref() == Some(&session_id))
    {
        mutate_session(&session_id, |s| s.status = Status::Interrupted);
        let saved = finish_active_run(&session_id, &activity_message, RunStatus::Interrupted);
        if saved.is_err() || storage_failure {
            diagnostics.finish_as("failed", "assistant.storage");
        } else {
            diagnostics.finish_as("cancelled", "assistant.interrupted");
        }
        state().update(|s| {
            s.running = None;
            s.run_id = None;
            s.sessions
                .retain(|session| s.selected.as_ref() == Some(&session.id));
            s.activity.clear();
            s.error = Some(if saved.is_err() {
                copy("Could not save the conversation", "对话保存失败")
            } else {
                copy(
                    "The task was interrupted. Send a message to continue.",
                    "任务已中断，发送消息可继续。",
                )
            });
        });
        CANCEL.with(|c| *c.borrow_mut() = None);
    } else {
        diagnostics.finish_as("cancelled", "assistant.interrupted");
    }
}

/// Classify the adapter's already bounded codes without echoing provider text.
fn diagnostic_failure(code: &str) -> &'static str {
    match code {
        "assistant_authentication" => "assistant.authentication",
        "assistant_permission" => "assistant.permission",
        "assistant_quota" => "assistant.quota",
        "assistant_rate_limit" => "assistant.rate_limit",
        "assistant_http_client" | "assistant_model_not_found" => "assistant.http_client",
        "assistant_http_server" => "assistant.http_server",
        "assistant_network" => "assistant.network",
        "assistant_tls" => "assistant.tls",
        "assistant_empty_response" => "assistant.empty_response",
        "assistant_refusal" => "assistant.refused",
        "assistant_configuration" => "assistant.configuration",
        "assistant_protocol"
        | "assistant_tools_unsupported"
        | "assistant_image_unsupported"
        | "assistant_stream_incomplete" => "assistant.protocol",
        "assistant_timeout" => "assistant.timeout",
        "assistant_output_truncated" | "assistant_output_limit" => "assistant.output_limit",
        "assistant_step_limit" | "assistant_context_limit" | "assistant_history_limit" => {
            "assistant.context_limit"
        }
        _ => "assistant.provider",
    }
}
pub fn cancel() {
    CANCEL.with(|c| {
        if let Some(cancel) = c.borrow().as_ref() {
            cancel.cancel();
        }
    });
}
/// Invalidates queued callbacks before restoring/replacing the database.
pub fn stop_for_restore() {
    cancel();
    state().update(|s| {
        s.generation = IDS.fetch_add(1, Ordering::Relaxed);
        if let Some(id) = s.running.take()
            && let Some(session) = s.sessions.iter_mut().find(|v| v.id == id)
        {
            session.status = Status::Interrupted;
        }
        s.run_id = None;
        s.activity.clear();
    });
    conversation::clear_receipts();
}
