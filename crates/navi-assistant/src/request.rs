//! One bounded provider request for every model caller. Pi owns the wire
//! protocol and event stream; the host owns limits and cancellation.
use rpi_ai::{
    AssistantMessage, AssistantMessageEvent, Content, Context, Model, Provider,
    SimpleStreamOptions,
    event_stream::AssistantMessageEventStreamProducer,
    types::{DoneReason, ErrorReason, StopReason},
};

#[derive(Clone, Copy)]
pub(crate) struct ResponseLimits {
    pub text_bytes: Option<usize>,
    pub message_bytes: Option<usize>,
    pub allow_tools: bool,
}

pub(crate) enum RequestError {
    Cancelled,
    Timeout,
    Incomplete,
    OutputLimit,
    Protocol,
    ContextRejected,
    Provider(ErrorReason, Box<AssistantMessage>),
}

fn check_message(message: &AssistantMessage, limits: ResponseLimits) -> Result<(), RequestError> {
    if limits
        .message_bytes
        .is_some_and(|max| serde_json::to_vec(message).map_or(true, |bytes| bytes.len() > max))
    {
        return Err(RequestError::OutputLimit);
    }
    if !limits.allow_tools
        && message
            .content
            .iter()
            .any(|block| matches!(block, Content::ToolCall(_)))
    {
        return Err(RequestError::Protocol);
    }
    Ok(())
}

/// The returned terminal message carries native usage and stop reason. Agent
/// callers can forward partial events into a Pi producer; one-shot callers
/// consume only the terminal result. Dropping any caller cancels the request.
pub(crate) async fn execute(
    provider: &dyn Provider,
    model: &Model,
    context: &Context,
    mut options: SimpleStreamOptions,
    limits: ResponseLimits,
    mut sink: Option<&mut AssistantMessageEventStreamProducer>,
) -> Result<(DoneReason, AssistantMessage), RequestError> {
    let parent = options.signal.clone();
    let signal = parent.child_token();
    let _cancel = signal.clone().drop_guard();
    options.signal = signal.clone();
    options.max_retries = Some(0);
    let timeout = options.request_timeout();
    let operation = async {
        let mut stream = provider.stream_simple(model, context, &options).await;
        let mut text_bytes = 0usize;
        let mut started_output = false;
        while let Some(event) = stream.next().await {
            let partial = match event {
                AssistantMessageEvent::Done { reason, message } => {
                    if StopReason::from(reason) != message.stop_reason {
                        return Err(RequestError::Protocol);
                    }
                    check_message(&message, limits)?;
                    if limits.text_bytes.is_some_and(|max| {
                        message
                            .content
                            .iter()
                            .filter_map(|block| match block {
                                Content::Text(text) => Some(text.text.len()),
                                _ => None,
                            })
                            .sum::<usize>()
                            > max
                    }) {
                        return Err(RequestError::OutputLimit);
                    }
                    return Ok((reason, message));
                }
                AssistantMessageEvent::Error { reason, error } => {
                    if !started_output
                        && error.content.is_empty()
                        && sink.is_some()
                        && crate::diagnostics::classify(&error) == "assistant_context_limit"
                    {
                        return Err(RequestError::ContextRejected);
                    }
                    return Err(RequestError::Provider(reason, Box::new(error)));
                }
                AssistantMessageEvent::TextDelta {
                    ref delta,
                    ref partial,
                    ..
                } => {
                    text_bytes = text_bytes.saturating_add(delta.len());
                    if limits.text_bytes.is_some_and(|max| text_bytes > max) {
                        return Err(RequestError::OutputLimit);
                    }
                    partial
                }
                AssistantMessageEvent::ToolCallStart { ref partial, .. }
                | AssistantMessageEvent::ToolCallDelta { ref partial, .. }
                | AssistantMessageEvent::ToolCallEnd { ref partial, .. } => {
                    if !limits.allow_tools {
                        return Err(RequestError::Protocol);
                    }
                    partial
                }
                AssistantMessageEvent::Start { ref partial }
                | AssistantMessageEvent::TextStart { ref partial, .. }
                | AssistantMessageEvent::TextEnd { ref partial, .. }
                | AssistantMessageEvent::ThinkingStart { ref partial, .. }
                | AssistantMessageEvent::ThinkingDelta { ref partial, .. }
                | AssistantMessageEvent::ThinkingEnd { ref partial, .. } => partial,
            };
            started_output |= !matches!(event, AssistantMessageEvent::Start { .. });
            check_message(partial, limits)?;
            if let Some(sink) = sink.as_mut()
                && !sink.push(event).await
            {
                return Err(RequestError::Cancelled);
            }
        }
        Err(RequestError::Incomplete)
    };
    tokio::select! {
        biased;
        _ = parent.cancelled() => Err(RequestError::Cancelled),
        result = tokio::time::timeout(timeout, operation) => result.unwrap_or(Err(RequestError::Timeout)),
    }
}
