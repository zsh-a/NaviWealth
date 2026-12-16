use rpi_agent::AgentMessage;
use rpi_ai::types::{
    Content, Message, StopReason, ToolCall, ToolResultMessage, ToolResultRole, UserContent,
};
use serde_json::Value;

/// Interrupted calls are closed as errors, never executed again merely because
/// a persisted session was loaded. A new user turn is always required.
pub(crate) fn decode(values: Vec<Value>) -> Result<Vec<AgentMessage>, String> {
    if values.len() > 4096
        || serde_json::to_vec(&values)
            .map_err(|_| "assistant_history")?
            .len()
            > 8_000_000
    {
        return Err("assistant_history_limit".into());
    }
    let mut messages = Vec::new();
    let mut pending: Vec<ToolCall> = Vec::new();
    for value in values {
        let mut message: AgentMessage =
            serde_json::from_value(value).map_err(|_| "assistant_history")?;
        match &message {
            AgentMessage::Custom(_) => return Err("assistant_history".into()),
            AgentMessage::ToolResult(result) => {
                let index = pending
                    .iter()
                    .position(|call| {
                        call.id == result.tool_call_id && call.name == result.tool_name
                    })
                    .ok_or("assistant_history")?;
                pending.remove(index);
            }
            _ => close_pending(&mut messages, &mut pending),
        }
        sanitize(&mut message);
        if let AgentMessage::Assistant(assistant) = &message {
            pending = assistant
                .content
                .iter()
                .filter_map(|item| match item {
                    Content::ToolCall(call) => Some(call.clone()),
                    _ => None,
                })
                .collect();
        }
        messages.push(message);
    }
    close_pending(&mut messages, &mut pending);
    Ok(messages)
}

pub const INTERRUPTED_TOOL_RESULT: &str = "Interrupted. The outcome is unknown. Check existing drafts and data before proposing the action again; do not automatically repeat a write.";

fn close_pending(messages: &mut Vec<AgentMessage>, pending: &mut Vec<ToolCall>) {
    for call in pending.drain(..) {
        messages.push(AgentMessage::from(ToolResultMessage {
            role: ToolResultRole,
            tool_call_id: call.id,
            tool_name: call.name,
            content: vec![Content::text(INTERRUPTED_TOOL_RESULT)],
            details: None,
            usage: None,
            added_tool_names: Vec::new(),
            is_error: true,
            timestamp: 0,
        }));
    }
}

pub(crate) const OMITTED_IMAGE: &str = "[Image attached to this turn is stored on the device and omitted from saved model history. Do not claim to inspect it unless the host reattaches it to the current request.]";

fn redact_images(blocks: &mut [Content]) {
    for block in blocks {
        if matches!(block, Content::Image(_)) {
            *block = Content::text(OMITTED_IMAGE);
        }
    }
}

pub(crate) fn sanitize(message: &mut AgentMessage) {
    match message {
        AgentMessage::User(user) => {
            if let UserContent::Blocks(blocks) = &mut user.content {
                redact_images(blocks);
            }
        }
        AgentMessage::Assistant(assistant) => redact_images(&mut assistant.content),
        AgentMessage::ToolResult(result) => redact_images(&mut result.content),
        AgentMessage::Custom(_) => {}
    }

    if let AgentMessage::Assistant(assistant) = message
        && matches!(
            assistant.stop_reason,
            StopReason::Error | StopReason::Aborted
        )
    {
        // Upstream diagnostics can contain a provider response body. Store only
        // a stable code, even if the caller logs serialized checkpoints.
        assistant.error_message =
            Some(crate::diagnostics::sanitize(assistant.error_message.as_deref()).into());
        assistant.raw_stop_reason = None;
        assistant.content.clear();
    }
}

pub(crate) fn encode(messages: &[AgentMessage]) -> Vec<Value> {
    messages
        .iter()
        .filter_map(|message| {
            let mut message = message.clone();
            sanitize(&mut message);
            serde_json::to_value(message).ok()
        })
        .collect()
}

/// Prior images are already redacted. Only copy a message for measurement if
/// the current turn actually contains images.
pub(crate) fn message_bytes(message: &Message) -> Result<usize, String> {
    let mut redacted;
    let message = if let Message::User(user) = message
        && let UserContent::Blocks(blocks) = &user.content
        && blocks.iter().any(|b| matches!(b, Content::Image(_)))
    {
        redacted = user.clone();
        if let UserContent::Blocks(blocks) = &mut redacted.content {
            redact_images(blocks);
        }
        &Message::User(redacted)
    } else {
        message
    };
    serde_json::to_vec(message)
        .map(|b| b.len() + 1)
        .map_err(|_| "assistant_context_limit".into())
}

/// Only remove complete, historical turns. The active question, steering and
/// live tools are not eligible even if another user message follows them.
pub(crate) fn trim_turns(
    messages: &mut Vec<Message>,
    historical_sizes: &[usize],
    mut excess: usize,
) -> Result<usize, String> {
    if excess == 0 {
        return Ok(0);
    }
    for (index, size) in historical_sizes.iter().enumerate() {
        excess = excess.saturating_sub(*size);
        if excess == 0 && matches!(messages.get(index + 1), Some(Message::User(_))) {
            messages.drain(..=index);
            return Ok(index + 1);
        }
    }
    Err("assistant_context_limit".into())
}
