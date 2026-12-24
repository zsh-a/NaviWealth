//! Cancellable provider loop, event checkpoints and guarded tool dispatch.
use super::*;
use assistant_tools::Handler;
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
    let selection = with_current(|s| {
        s?.messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)?
            .turn_context
            .as_ref()?
            .follow_up()
            .submitted()
    });
    send_turn(item.text.clone(), false, selection, Some(&item.id))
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
    let fingerprint = access::target(&account);
    let answering = state().with_untracked(|s| s.answering.clone());
    let mut session = prepare::segment(&fingerprint, retry, queued_id, answering.is_some())?;
    let thread = selected_thread().ok_or("thread_missing")?;
    let attempt = prepare::submit(
        &mut session,
        &text,
        retry,
        selection,
        queued_id.is_some(),
        answering.as_deref(),
    )?;
    let image_inputs = conversation::image_inputs(&attempt.images)?;
    let draft_snapshots = conversation::offered_drafts(&session)
        .map(|d| (d.id.clone(), d))
        .collect::<std::collections::HashMap<_, _>>();
    let allow_revise =
        queued_id.is_none() && attempt.record_day.is_none() && !draft_snapshots.is_empty();
    let extension_tools = crate::extension_host::RegisteredTools::capture();
    let (system_prompt, allow_search, excerpts) =
        context::assemble(&mut session, &thread, &attempt.images, online, &fingerprint)?;
    let earlier_context = if online && session.context_summary.is_none() {
        let mut earlier = local(|c| store::earlier_context(c, &thread, &session.id, &fingerprint))?;
        earlier.excerpts = excerpts;
        Some(earlier)
    } else {
        None
    };
    let recall = !studio::workspace().pause_memory;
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
    let run = RunStart {
        task_id: id(),
        thread_id: thread,
        segment_id: session_id.clone(),
        turn_id: attempt.turn_id,
        run_id: id(),
        message_id: activity_message.clone(),
        title: if text.is_empty() {
            copy("Photo request", "图片请求")
        } else {
            text.chars().take(100).collect()
        },
        started_at_ms: session.updated_at_ms,
        parent_task: attempt.parent_task,
    };
    let diagnostics = Operation::start("assistant", "assistant.run");
    if let Err(error) = prepare::persist(&session, &run, answering.as_deref()) {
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
        s.active = Some(ActiveRun {
            start: run,
            generation,
            images: attempt.images,
            draft_snapshots,
            fact_source: None,
        });
        s.answering = None;
        s.error = None;
        s.activity = copy("Waiting for the model…", "等待模型响应…");
    });
    let cancel = CancellationToken::new();
    CANCEL.with(|c| *c.borrow_mut() = Some(cancel.clone()));
    let model_identity = (account.model.clone(), fingerprint);
    let mut config = account.assistant_config(
        session_id.clone(),
        system_prompt,
        Limits::default(),
        context_summary,
    );
    config.limits = config.limits.for_conversation();
    config.earlier_context = earlier_context;
    let offer = assistant_tools::Offer {
        revise: allow_revise,
        search: allow_search,
        recall,
    };
    let mut tools = assistant_tools::specs_for(offer);
    tools.extend(extension_tools.specs());
    let (wire, tools) = assistant_tools::wire_specs(tools);
    let rx = worker::spawn(
        runtime,
        worker::Request {
            config,
            history,
            prompt: attempt.prompt,
            images: image_inputs,
            tools: wire,
        },
        cancel.clone(),
    );
    tasks::spawn_app(drive(
        session_id,
        activity_message,
        (generation, diagnostics),
        cancel,
        rx,
        (tools, extension_tools),
        model_identity,
    ));
    Ok(())
}

mod dispatch;
mod prepare;
mod stream;
mod worker;
use dispatch::Dispatch;

async fn drive(
    session_id: String,
    activity_message: String,
    (generation, diagnostics): (u64, Operation),
    cancel: CancellationToken,
    mut rx: mpsc::UnboundedReceiver<WorkerEvent>,
    (tools, extension_tools): (
        Arc<[navi_assistant::ToolSpec]>,
        crate::extension_host::RegisteredTools,
    ),
    model_identity: (String, String),
) {
    let _guard = CancelOnDrop(cancel.clone());
    let mut dispatch = Dispatch {
        task_loaded: false,
        segment: &session_id,
        generation,
        cancel: &cancel,
        tools,
        extensions: extension_tools,
        model: &model_identity.0,
        target: &model_identity.1,
    };
    let mut progress = stream::Progress {
        new_reply: true,
        settled_steps: 0,
        settled_rounds: 0,
    };
    let mut storage_failure = false;
    let mut summary_notified = false;
    let mut trim_notified = false;
    while let Some(event) = rx.next().await {
        if !state().with_untracked(|s| s.is_running(&session_id, generation)) {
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
                    dispatch.task_loaded = false;
                    progress.new_reply = true;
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
                let result = dispatch.execute(&name, &args).await;
                let _ = reply.send(result);
            }
            WorkerEvent::Preview(slot) => progress.preview(&session_id, &activity_message, slot),
            WorkerEvent::Model(Event::Agent(native)) => {
                progress.agent(&session_id, &activity_message, &diagnostics, *native)
            }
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
                        created_at_ms: clock::now_ms(),
                        ..Default::default()
                    });
                });
            }
            WorkerEvent::Model(Event::Checkpoint(history)) => {
                mutate_session(&session_id, |s| {
                    (progress.settled_steps, progress.settled_rounds) =
                        s.checkpoint(history, &activity_message)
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
                finish(
                    &session_id,
                    &activity_message,
                    diagnostics,
                    storage_failure,
                    Some((result, metrics, cancel.is_cancelled())),
                );
                return;
            }
        }
    }
    if state().with_untracked(|s| s.is_running(&session_id, generation)) {
        finish(
            &session_id,
            &activity_message,
            diagnostics,
            storage_failure,
            None,
        );
    } else {
        diagnostics.finish_as("cancelled", "assistant.interrupted");
    }
}

/// A closed worker channel and an explicit finish share the same durable exit.
/// Only a persisted terminal event can trigger a permitted follow-up.
fn finish(
    session_id: &str,
    activity_message: &str,
    diagnostics: Operation,
    storage_failure: bool,
    event: Option<(Result<RunResult, String>, Option<store::RunMetrics>, bool)>,
) {
    let (terminal, failure) = if let Some((result, metrics, was_cancelled)) = event {
        let failure = result.as_ref().err().cloned();
        let source =
            state().with_untracked(|s| s.active.as_ref().and_then(|a| a.fact_source.clone()));
        mutate_session(session_id, |s| {
            if let Some(attempt) = s.messages.iter_mut().find(|m| m.id == activity_message) {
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
                result.text = studio::narrative(s, source.as_deref(), result.text);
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
        (terminal, failure)
    } else {
        mutate_session(session_id, |s| s.status = Status::Interrupted);
        (RunStatus::Interrupted, None)
    };
    let saved = finish_active_run(session_id, activity_message, terminal);
    let persisted = saved.is_ok() && !storage_failure;
    if !persisted {
        diagnostics.finish_as("failed", "assistant.storage");
    } else if terminal == RunStatus::Interrupted {
        diagnostics.finish_as("cancelled", "assistant.interrupted");
    } else if terminal == RunStatus::Cancelled {
        diagnostics.finish("cancelled");
    } else if let Some(code) = failure {
        diagnostics.finish_as("failed", diagnostic_failure(&code));
    } else {
        diagnostics.finish("success");
    }
    CANCEL.with(|c| *c.borrow_mut() = None);
    state().update(|s| {
        s.active = None;
        s.sessions
            .retain(|session| s.selected.as_ref() == Some(&session.id));
        s.activity.clear();
        if !persisted {
            s.error = Some(copy("Could not save the conversation", "对话保存失败"));
        } else if terminal == RunStatus::Interrupted {
            s.error = Some(copy(
                "The task was interrupted. Send a message to continue.",
                "任务已中断，发送消息可继续。",
            ));
        }
    });
    if persisted && matches!(terminal, RunStatus::Succeeded | RunStatus::Cancelled) {
        queue::advance(session_id, terminal == RunStatus::Cancelled);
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
        if let Some(active) = s.active.take()
            && let Some(session) = s
                .sessions
                .iter_mut()
                .find(|v| v.id == active.start.segment_id)
        {
            session.status = Status::Interrupted;
        }
        s.permits.clear();
        s.activity.clear();
    });
    conversation::clear_receipts();
}
