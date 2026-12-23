use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use rpi_agent::{
    AgentContext, AgentEmitter, AgentError, AgentEvent, AgentLoopConfig, AgentMessage, AgentTool,
    AgentToolResult, BeforeToolCallResult, ToolExecutionMode, ToolResultPartial,
    hooks::default_convert_to_llm_fn, run_agent_loop,
};
use rpi_ai::{
    Model, Provider as PiProvider,
    event_stream::create_assistant_message_event_stream_with_cancellation,
    types::{
        AssistantMessage, AssistantMessageEvent, Content, ErrorReason, ImageContent, StopReason,
        Tool, Usage, UserContent, UserMessage,
    },
};
use serde_json::Value;

use crate::{
    CancellationToken, Config, ContextSummary, Event, EventHandler, ImageInput, Limits, RunResult,
    ToolHandler, ToolSpec, compaction, diagnostics, history, provider,
    request::{self, RequestError, ResponseLimits},
};

impl crate::Completion {
    /// Resolve a nested call with the same pi-rust validation as a direct call.
    pub fn resolve(&self, mut params: Value) -> Result<(String, Value), String> {
        let target = self.target(&params).ok_or("unknown_tool")?;
        if !params["arguments"].is_object()
            || params.as_object().map(|o| o.len()) != Some(2)
            || matches!(target.completion, Self::Dispatch(_))
        {
            return Err("invalid_tool_arguments".into());
        }
        let tool = Tool {
            name: target.name.clone(),
            description: String::new(),
            parameters: rpi_ai::types::Schema::new(target.parameters.clone()),
            constrained_sampling: None,
        };
        let Content::ToolCall(call) =
            Content::tool_call("", &target.name, params["arguments"].take())
        else {
            unreachable!()
        };
        let args = rpi_ai::validate_tool_arguments(&tool, &call).map_err(|error| {
            // Report field errors without echoing the submitted payload.
            let message = error.to_string();
            message
                .split("\n\nReceived arguments:")
                .next()
                .unwrap_or_default()
                .to_owned()
        })?;
        Ok((tool.name, args))
    }
}

struct HostTool {
    schema: Tool,
    handler: ToolHandler,
    completion: crate::Completion,
}

#[async_trait]
impl AgentTool for HostTool {
    fn schema(&self) -> &Tool {
        &self.schema
    }
    fn label(&self) -> &str {
        &self.schema.name
    }
    fn execution_mode(&self) -> ToolExecutionMode {
        ToolExecutionMode::Sequential
    }
    async fn execute(
        &self,
        _: &str,
        params: Value,
        signal: CancellationToken,
        _: Arc<dyn Fn(ToolResultPartial) + Send + Sync>,
    ) -> Result<AgentToolResult, AgentError> {
        let terminal = self.completion.ends_turn(&params);
        let (name, params) = if matches!(self.completion, crate::Completion::Dispatch(_)) {
            self.completion.resolve(params).map_err(AgentError::tool)?
        } else {
            (self.schema.name.clone(), params)
        };
        let result = tokio::select! {
            biased;
            _ = signal.cancelled() => return Err(AgentError::Abort),
            result = (self.handler)(name, params) => result,
        };
        let result = result.map_err(|error| AgentError::tool(safe_tool_error(&error)))?;
        let mut result = AgentToolResult::text(result.0);
        result.terminate = terminal;
        Ok(result)
    }
}

fn safe_tool_error(error: &str) -> &str {
    if !error.is_empty()
        && error.len() <= 96
        && error
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        error
    } else {
        "assistant_tool"
    }
}

/// Run one owner-submitted turn. Safe error codes are deliberately terse so a
/// mobile host can localize them without rendering upstream diagnostics.
pub async fn run(
    config: Config,
    history: Vec<Value>,
    prompt: String,
    tools: Vec<ToolSpec>,
    handler: ToolHandler,
    events: EventHandler,
    cancel: CancellationToken,
) -> Result<RunResult, String> {
    let (model, provider) = provider::build(&config, provider::Purpose::Text)?;
    execute_input(
        model,
        provider,
        config.system_prompt,
        config.limits,
        config.context_summary,
        history,
        UserMessage::new(prompt, 0),
        tools,
        handler,
        events,
        cancel,
        None,
        config.earlier_context,
    )
    .await
}

/// Run a unified conversation turn with up to four prepared images. The host
/// persists attachment references; every emitted checkpoint omits image bytes.
/// The host marks tools that end the turn without a redundant model request.
#[allow(clippy::too_many_arguments)]
pub async fn run_multimodal(
    config: Config,
    history: Vec<Value>,
    prompt: String,
    images: Vec<ImageInput>,
    tools: Vec<ToolSpec>,
    handler: ToolHandler,
    events: EventHandler,
    cancel: CancellationToken,
) -> Result<RunResult, String> {
    run_interactive(
        config, history, prompt, images, tools, handler, events, cancel, None,
    )
    .await
}

/// The host supplies owner-approved text only at a provider-turn boundary.
pub type Steering =
    Arc<dyn Fn() -> futures::future::BoxFuture<'static, Option<String>> + Send + Sync>;

/// Like a multimodal turn, with optional mid-run corrections. Follow-up requests
/// start a separate host task so their budget and approval cannot leak across turns.
#[allow(clippy::too_many_arguments)]
pub async fn run_interactive(
    config: Config,
    history: Vec<Value>,
    prompt: String,
    images: Vec<ImageInput>,
    tools: Vec<ToolSpec>,
    handler: ToolHandler,
    events: EventHandler,
    cancel: CancellationToken,
    steering: Option<Steering>,
) -> Result<RunResult, String> {
    if images.len() > 4
        || images.iter().any(|image| {
            image.data.is_empty()
                || image.data.len() > 2 * 1024 * 1024
                || !matches!(
                    image.mime_type.as_str(),
                    "image/jpeg" | "image/png" | "image/webp" | "image/gif"
                )
        })
    {
        return Err("assistant_image_limit".into());
    }
    let (model, provider) = provider::build(&config, provider::Purpose::Multimodal)?;
    let prompt = if images.is_empty() {
        UserMessage::new(prompt, 0)
    } else {
        let mut content = Vec::new();
        if !prompt.trim().is_empty() {
            content.push(Content::text(prompt));
        }
        content.extend(images.into_iter().map(|image| {
            Content::Image(ImageContent {
                kind: Default::default(),
                data: STANDARD.encode(image.data).into(),
                mime_type: image.mime_type,
            })
        }));
        UserMessage::new(UserContent::Blocks(content), 0)
    };
    execute_input(
        model,
        provider,
        config.system_prompt,
        config.limits,
        config.context_summary,
        history,
        prompt,
        tools,
        handler,
        events,
        cancel,
        steering,
        config.earlier_context,
    )
    .await
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
async fn execute_with_summary(
    model: Model,
    provider: Arc<dyn PiProvider>,
    system_prompt: String,
    limits: Limits,
    context_summary: Option<ContextSummary>,
    values: Vec<Value>,
    prompt: String,
    tools: Vec<ToolSpec>,
    handler: ToolHandler,
    events: EventHandler,
    cancel: CancellationToken,
) -> Result<RunResult, String> {
    execute_input(
        model,
        provider,
        system_prompt,
        limits,
        context_summary,
        values,
        UserMessage::new(prompt, 0),
        tools,
        handler,
        events,
        cancel,
        None,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn execute_input(
    model: Model,
    provider: Arc<dyn PiProvider>,
    system_prompt: String,
    limits: Limits,
    context_summary: Option<ContextSummary>,
    values: Vec<Value>,
    prompt: UserMessage,
    tools: Vec<ToolSpec>,
    handler: ToolHandler,
    events: EventHandler,
    cancel: CancellationToken,
    steering: Option<Steering>,
    earlier_context: Option<crate::EarlierContext>,
) -> Result<RunResult, String> {
    if cancel.is_cancelled() {
        return Err("assistant_cancelled".into());
    }
    let (text, has_images) = match &prompt.content {
        UserContent::Text(text) => (text.clone(), false),
        UserContent::Blocks(blocks) => (
            Content::text_only(blocks, ""),
            blocks
                .iter()
                .any(|block| matches!(block, Content::Image(_))),
        ),
    };
    if (!has_images && text.trim().is_empty())
        || text.len() > 32_000
        || text.chars().count() > 8_000
    {
        return Err("assistant_prompt_limit".into());
    }
    if tools.len() > crate::MAX_TOOLS
        || limits.max_turns == 0
        || limits.max_turns > crate::MAX_TURNS
        || limits.timeout.is_zero()
        || limits.timeout.as_secs() > 600
        || !crate::CONTEXT_WINDOWS.contains(&limits.context_window)
        || limits.output_tokens >= limits.context_window
        || limits.max_text_bytes < 1024
        || limits.max_text_bytes > 1_000_000
    {
        return Err("assistant_configuration".into());
    }
    if let Some(summary) = &context_summary {
        crate::validate_context_summary(summary, &values)?;
    }
    let deadline_at = tokio::time::Instant::now() + limits.timeout;
    let transcript = history::decode(values)?;
    let policies: std::collections::HashMap<_, _> = tools
        .iter()
        .map(|spec| (spec.name.clone(), spec.completion.clone()))
        .collect();
    let tool_impls: Vec<Arc<dyn AgentTool>> = tools
        .into_iter()
        .map(|spec| {
            Arc::new(HostTool {
                completion: spec.completion,
                schema: Tool {
                    name: spec.name,
                    description: spec.description,
                    parameters: rpi_ai::types::Schema::new(spec.parameters),
                    constrained_sampling: None,
                },
                handler: handler.clone(),
            }) as Arc<dyn AgentTool>
        })
        .collect();
    let schemas: Vec<_> = tool_impls
        .iter()
        .map(|tool| tool.schema().clone())
        .collect();
    // A cancelled preparation still records the newly submitted owner turn.
    let mut initial = transcript.clone();
    initial.push(prompt.clone().into());
    events(Event::Checkpoint(history::encode(&initial)));
    let window = Arc::new(tokio::sync::Mutex::new(compaction::Window::new(
        limits.clone(),
        transcript.len(),
        context_summary,
        earlier_context,
    )?));
    let run_cancel = cancel.child_token();
    let control = Arc::new(RunControl::new(limits.max_turns, deadline_at));
    let stream = bounded_stream(
        provider.clone(),
        limits.output_tokens,
        control.clone(),
        window.clone(),
        events.clone(),
    );
    let emitter = Arc::new(CheckpointEmitter {
        control: control.clone(),
        transcript: Mutex::new(transcript.clone()),
        events: events.clone(),
    });
    // Pi invokes this immediately before conversion on the initial request
    // and every continuation. Do not replace its canonical AgentContext.
    let transform: rpi_agent::hooks::TransformContext = {
        let control = control.clone();
        let events = events.clone();
        let model = Arc::new(model.clone());
        let window = window.clone();
        let envelope = rpi_ai::Context {
            system_prompt: (!system_prompt.is_empty()).then(|| system_prompt.clone()),
            messages: Vec::new(),
            tools: schemas,
        };
        Arc::new(move |messages, signal| {
            let (control, events, window) = (control.clone(), events.clone(), window.clone());
            let (model, provider, context) = (model.clone(), provider.clone(), envelope.clone());
            Box::pin(async move {
                let mut state = window.lock().await;
                let before = state.calls;
                let available = control
                    .max_calls
                    .saturating_sub(control.calls.load(Ordering::Relaxed));
                let result = tokio::select! {
                    biased;
                    _ = signal.cancelled() => Err("assistant_cancelled".into()),
                    _ = tokio::time::sleep_until(control.deadline_at) => Err("assistant_timeout".into()),
                    result = state.project(&model, &provider, context, messages, available, &events, &signal) => result,
                };
                control
                    .calls
                    .fetch_add(state.calls - before, Ordering::Relaxed);
                match result {
                    Ok(messages) => messages.into_iter().map(AgentMessage::from).collect(),
                    Err(code) => {
                        control.fail(match code.as_str() {
                            "assistant_cancelled" => "assistant_cancelled",
                            "assistant_timeout" => "assistant_timeout",
                            "assistant_summary" => "assistant_summary",
                            _ => "assistant_context_limit",
                        });
                        Vec::new()
                    }
                }
            })
        })
    };
    let before_tool_call: rpi_agent::BeforeToolCall = {
        let control = control.clone();
        Arc::new(move |_, signal| {
            let reason = control.deadline_failure(&signal);
            Box::pin(async move {
                reason.map(|code| BeforeToolCallResult {
                    block: true,
                    reason: Some(code.into()),
                    terminate: true,
                    args: None,
                })
            })
        })
    };
    let should_stop_after_turn: rpi_agent::ShouldStopAfterTurn = {
        let control = control.clone();
        Arc::new(move |turn| {
            // Pi handles terminal tool batches itself. Do not claim that a
            // successful final proposal exceeded the budget merely because
            // its last allowed request returned a tool call.
            let needs_next_request = turn
                .tool_results
                .iter()
                .any(|result| result.is_error || !turn.message.content.iter().any(|block| {
                    matches!(block, Content::ToolCall(call) if call.id == result.tool_call_id
                        && call.name == result.tool_name && policies.get(&call.name).is_some_and(|p| p.ends_turn(&call.arguments)))
                }));
            if needs_next_request && control.calls.load(Ordering::Relaxed) >= control.max_calls {
                control.fail("assistant_step_limit");
            }
            let stop = control.failure().is_some();
            Box::pin(async move { stop })
        })
    };
    let config = AgentLoopConfig {
        model,
        convert_to_llm: default_convert_to_llm_fn(),
        convert_to_llm_incremental: None,
        transform_context: Some(transform),
        get_api_key: None,
        should_stop_after_turn: Some(should_stop_after_turn),
        prepare_next_turn: None,
        after_tool_results: None,
        get_steering_messages: steering.map(|pull| {
            let control = control.clone();
            let signal = run_cancel.clone();
            let hook: rpi_agent::hooks::GetSteeringMessages = Arc::new(move || {
                if signal.is_cancelled()
                    || control.failure().is_some()
                    || control.calls.load(Ordering::Relaxed) >= control.max_calls
                {
                    return Box::pin(async { Vec::new() });
                }
                let next = pull();
                Box::pin(async move {
                    next.await
                        .into_iter()
                        .map(|text| UserMessage::new(text, 0).into())
                        .collect()
                })
            });
            hook
        }),
        get_follow_up_messages: None,
        pending_message_count: None,
        before_tool_call: Some(before_tool_call),
        after_tool_call: None,
        provider_hooks: Some(control.clone()),
        tool_execution: ToolExecutionMode::Sequential,
        thinking_level: rpi_ai::ThinkingLevel::Off,
        api_key: None,
        timeout: Some(limits.timeout),
        stream_idle_timeout: Some(std::time::Duration::from_secs(45)),
        max_retries: Some(0),
        max_retry_delay: None,
        cache_retention: Default::default(),
        session_id: None,
        signal: run_cancel.clone(),
    };
    let run = run_agent_loop(
        vec![prompt.into()],
        AgentContext {
            system_prompt,
            messages: transcript,
            tools: tool_impls,
        },
        config,
        emitter.clone(),
        stream,
    );
    tokio::pin!(run);
    let deadline = tokio::time::sleep_until(deadline_at);
    tokio::pin!(deadline);
    let mut interrupted = None;
    let result = loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled(), if interrupted.is_none() => {
                interrupted = Some("assistant_cancelled");
                run_cancel.cancel();
            }
            _ = &mut deadline, if interrupted.is_none() => {
                interrupted = Some("assistant_timeout");
                run_cancel.cancel();
            }
            result = &mut run => break result,
        }
    };
    // Pi's ordered native MessageEnd events are the checkpoint source. Close
    // interrupted tool calls as unknown outcomes before the terminal save.
    let messages = history::decode(history::encode(
        &emitter.transcript.lock().expect("checkpoint"),
    ))?;
    let history = history::encode(&messages);
    events(Event::Checkpoint(history.clone()));
    if let Some(reason) = interrupted.or_else(|| control.failure()) {
        return Err(reason.into());
    }
    result.map_err(|_| "assistant_provider")?;
    let last = messages
        .iter()
        .rev()
        .find_map(AgentMessage::as_assistant)
        .ok_or("assistant_provider")?;
    if matches!(
        last.stop_reason,
        StopReason::Error | StopReason::Aborted | StopReason::Pending
    ) {
        return Err(diagnostics::classify(last).into());
    }
    if last.stop_reason == StopReason::Length {
        return Err("assistant_output_truncated".into());
    }
    if last.raw_stop_reason.as_deref() == Some("refusal") {
        return Err("assistant_refusal".into());
    }
    let text = Content::text_only(&last.content, "\n");
    if text.trim().is_empty()
        && !last
            .content
            .iter()
            .any(|block| matches!(block, Content::ToolCall(_)))
    {
        return Err("assistant_empty_response".into());
    }
    let window = window.lock().await;
    let mut usage = control.usage.lock().expect("usage").clone();
    usage.add(&window.usage);
    Ok(RunResult {
        history,
        text,
        context_summary: window.summary.clone(),
        requests: control.calls.load(Ordering::Relaxed),
        usage,
    })
}

fn observe(event: AgentEvent, transcript: &mut Vec<AgentMessage>, events: &EventHandler) {
    match event {
        AgentEvent::MessageUpdate {
            assistant_message_event:
                AssistantMessageEvent::TextDelta { .. }
                | AssistantMessageEvent::ThinkingStart { .. }
                | AssistantMessageEvent::ThinkingDelta { .. }
                | AssistantMessageEvent::ThinkingEnd { .. },
            ..
        }
        | AgentEvent::ToolExecutionStart { .. }
        | AgentEvent::ToolExecutionEnd { .. } => events(Event::Agent(Box::new(event))),
        AgentEvent::MessageEnd { mut message, .. } => {
            history::sanitize(&mut message);
            transcript.push(message);
            events(Event::Checkpoint(history::encode(transcript)));
        }
        _ => {}
    }
}

/// Pi emits ordered message-end events directly into the app checkpoint
/// boundary. No second Agent state or lossy broadcast receiver is needed.
struct CheckpointEmitter {
    control: Arc<RunControl>,
    transcript: Mutex<Vec<AgentMessage>>,
    events: EventHandler,
}

impl AgentEmitter for CheckpointEmitter {
    fn emit(&self, event: AgentEvent) -> futures::future::BoxFuture<'static, ()> {
        // Pi can emit a synthetic terminal error when preparation was
        // stopped before any conversational provider request was made.
        if !self.control.started.load(Ordering::Relaxed)
            && matches!(
                &event,
                AgentEvent::MessageEnd {
                    message: AgentMessage::Assistant(_),
                    ..
                }
            )
        {
            return Box::pin(async {});
        }
        observe(
            event,
            &mut self.transcript.lock().expect("checkpoint"),
            &self.events,
        );
        Box::pin(async {})
    }
}

/// Product limits shared by the native lifecycle hooks and provider seam.
struct RunControl {
    started: AtomicBool,
    calls: AtomicUsize,
    max_calls: usize,
    deadline_at: tokio::time::Instant,
    failure: Mutex<Option<&'static str>>,
    usage: Mutex<Usage>,
}

impl RunControl {
    fn new(max_calls: usize, deadline_at: tokio::time::Instant) -> Self {
        Self {
            started: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
            max_calls,
            deadline_at,
            failure: Mutex::new(None),
            usage: Mutex::new(Usage::zero()),
        }
    }

    fn fail(&self, reason: &'static str) {
        self.failure
            .lock()
            .expect("run failure")
            .get_or_insert(reason);
    }

    fn failure(&self) -> Option<&'static str> {
        *self.failure.lock().expect("run failure")
    }

    fn deadline_failure(&self, signal: &CancellationToken) -> Option<&'static str> {
        let reason = if signal.is_cancelled() {
            Some("assistant_cancelled")
        } else if tokio::time::Instant::now() >= self.deadline_at {
            Some("assistant_timeout")
        } else {
            None
        };
        if let Some(reason) = reason {
            self.fail(reason);
        }
        reason
    }

    fn reserve_request(&self, signal: &CancellationToken) -> Option<&'static str> {
        if let Some(reason) = self.deadline_failure(signal).or_else(|| self.failure()) {
            return Some(reason);
        }
        if self.calls.fetch_add(1, Ordering::Relaxed) >= self.max_calls {
            self.fail("assistant_step_limit");
            return Some("assistant_step_limit");
        }
        self.started.store(true, Ordering::Relaxed);
        None
    }
}

impl rpi_ai::ProviderHooks for RunControl {
    fn after_response(&self, _: &Model, message: &AssistantMessage) {
        self.usage.lock().expect("usage").add(&message.usage);
    }
}

fn bounded_stream(
    provider: Arc<dyn PiProvider>,
    output_tokens: u64,
    control: Arc<RunControl>,
    window: Arc<tokio::sync::Mutex<compaction::Window>>,
    events: EventHandler,
) -> rpi_agent::StreamFn {
    rpi_agent::stream_fn(move |model, context, options| {
        let model = model.clone();
        let mut context = context.clone();
        let window = window.clone();
        let events = events.clone();
        let mut options = options.clone();
        options.max_tokens = Some(output_tokens.clamp(256, 16_384));
        let (mut output, stream) =
            create_assistant_message_event_stream_with_cancellation(&options.signal);
        // The native projection already bounded the text. The final envelope
        // additionally bounds this turn's images and provider overhead.
        let reason = if serde_json::to_vec(&context).map_or(true, |bytes| bytes.len() > 13_000_000)
        {
            control.fail("assistant_context_limit");
            Some("assistant_context_limit")
        } else {
            control.reserve_request(&options.signal)
        };
        let provider = provider.clone();
        let control = control.clone();
        tokio::spawn(async move {
            if let Some(reason) = reason.or_else(|| control.deadline_failure(&options.signal)) {
                output.push(error_event(&model, reason)).await;
                return;
            }
            let terminal = loop {
                options.timeout = Some(
                    control
                        .deadline_at
                        .saturating_duration_since(tokio::time::Instant::now()),
                );
                let result = request::execute(
                    provider.as_ref(),
                    &model,
                    &context,
                    options.clone(),
                    ResponseLimits {
                        text_bytes: Some(64_000),
                        message_bytes: None,
                        allow_tools: true,
                    },
                    Some(&mut output),
                )
                .await;
                if matches!(result, Err(RequestError::ContextRejected))
                    && control.calls.load(Ordering::Relaxed) < control.max_calls
                    && control.deadline_failure(&options.signal).is_none()
                    && window.lock().await.recover(&mut context, &events)
                    && control.reserve_request(&options.signal).is_none()
                {
                    continue;
                }
                break match result {
                    Ok((reason, message)) => AssistantMessageEvent::Done { reason, message },
                    Err(RequestError::Provider(reason, error)) => {
                        let mut error = *error;
                        let code = diagnostics::classify(&error);
                        control.fail(code);
                        error.error_message = Some(code.into());
                        error.raw_stop_reason = None;
                        error.content.clear();
                        AssistantMessageEvent::Error { reason, error }
                    }
                    Err(error) => {
                        let code = match error {
                            RequestError::ContextRejected => "assistant_context_limit",
                            RequestError::OutputLimit => "assistant_output_limit",
                            RequestError::Cancelled => "assistant_cancelled",
                            RequestError::Timeout => "assistant_timeout",
                            RequestError::Incomplete => "assistant_stream_incomplete",
                            RequestError::Protocol => "assistant_protocol",
                            RequestError::Provider(..) => unreachable!(),
                        };
                        control.fail(code);
                        error_event(&model, code)
                    }
                };
            };
            output.push(terminal).await;
        });
        stream
    })
}

fn error_event(model: &Model, reason: &str) -> AssistantMessageEvent {
    AssistantMessageEvent::Error {
        reason: ErrorReason::Error,
        error: AssistantMessage::terminal(
            model.api.clone(),
            &model.provider,
            &model.id,
            StopReason::Error,
            reason,
            0,
        ),
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
async fn execute(
    model: Model,
    provider: Arc<dyn PiProvider>,
    system_prompt: String,
    limits: Limits,
    values: Vec<Value>,
    prompt: String,
    tools: Vec<ToolSpec>,
    handler: ToolHandler,
    events: EventHandler,
    cancel: CancellationToken,
) -> Result<RunResult, String> {
    execute_with_summary(
        model,
        provider,
        system_prompt,
        limits,
        None,
        values,
        prompt,
        tools,
        handler,
        events,
        cancel,
    )
    .await
}

#[cfg(test)]
mod tests;
