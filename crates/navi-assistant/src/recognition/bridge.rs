//! Construct the provider context for a single text or structured call.
use super::*;
use rpi_ai::{
    Context, Tool, UserMessage,
    types::{ConstrainedSamplingConfig, ConstrainedStrictness, Schema},
};

pub(super) fn context(request: &LlmRequest) -> Context {
    let mut context = Context {
        system_prompt: request.system.clone(),
        messages: vec![UserMessage::new(request.user.clone(), 0).into()],
        tools: Vec::new(),
    };
    if let Some(schema) = &request.response_schema {
        context.tools.push(Tool {
            name: RESULT_TOOL.into(),
            description: "Return the final structured result. This only returns data.".into(),
            parameters: Schema::new(schema.clone()),
            constrained_sampling: Some(ConstrainedSamplingConfig::JsonSchema {
                strict: ConstrainedStrictness::Prefer,
            }),
        });
        context.system_prompt.get_or_insert_default().push_str(
            "\nReturn your final structured result using emit_result. Exactly one result; no tool executes a business write.",
        );
    }
    context
}

/// Reject malformed native Responses identifiers at the provider boundary.
pub(super) fn valid_responses_id(id: &str) -> bool {
    fn safe(part: &str) -> bool {
        !part.is_empty()
            && part.len() <= 64
            && !part.ends_with('_')
            && part
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    }
    match id.split_once('|') {
        Some((call, item)) => {
            call.starts_with("call_") && item.starts_with("fc_") && safe(call) && safe(item)
        }
        None => safe(id),
    }
}
