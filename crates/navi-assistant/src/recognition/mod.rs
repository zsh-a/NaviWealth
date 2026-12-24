//! One text-only model call through the pinned pi-rust providers.
//! Used for Review readings and model connection tests; no agent, history,
//! image input, continuation or tool execution.
mod bridge;
mod catalog;
pub use catalog::list_models;
mod types;
use crate::{
    CancellationToken, Config, diagnostics,
    provider::Purpose,
    request::{self, RequestError, ResponseLimits},
};
use rpi_ai::provider::SimpleStreamOptions;
use rpi_ai::types::{StopReason, ToolCall};
use rpi_ai::{AssistantMessage, Content};
use serde_json::{Value, json};
pub use types::*;

const RESULT_TOOL: &str = "emit_result";
const CHECK_TOOL: &str = "check_connection";
const MAX_RESPONSE_BYTES: usize = 100_000;
const MAX_REQUEST_BYTES: usize = 32_000_000;

/// Schema validation is always local, including when a compatible server
/// returns bare JSON instead of the requested result tool.
fn validate_output(schema: &Option<Value>, text: &str) -> Result<(), LlmError> {
    if text.len() > MAX_RESPONSE_BYTES {
        return Err(LlmError::new("recognition_output_limit"));
    }
    let Some(schema) = schema else {
        return Ok(());
    };
    let object: Value =
        serde_json::from_str(text).map_err(|_| LlmError::new("recognition_invalid_json"))?;
    if !object.is_object() {
        return Err(LlmError::new("recognition_invalid_json"));
    }
    // Keep the original Draft 7 default for schemas without a declaration.
    // An explicit $schema still selects its own dialect.
    let mut options = jsonschema::options();
    if schema.get("$schema").is_none() {
        options = options.with_draft(jsonschema::Draft::Draft7);
    }
    let validator = options
        .build(schema)
        .map_err(|_| LlmError::new("recognition_invalid_schema"))?;
    if !validator.is_valid(&object) {
        return Err(LlmError::new("recognition_schema_mismatch"));
    }
    Ok(())
}

/// Requires a Tokio runtime. Dropping this future cancels the provider's
/// internally spawned network task. There are no retries or follow-up calls.
pub async fn complete(
    config: &Config,
    request: LlmRequest,
    cancel: CancellationToken,
) -> Result<LlmResponse, LlmError> {
    if cancel.is_cancelled() {
        return Err(LlmError::new("recognition_cancelled"));
    }
    if serde_json::to_vec(&request)
        .map_err(|_| LlmError::new("recognition_invalid_request"))?
        .len()
        > MAX_REQUEST_BYTES
    {
        return Err(LlmError::new("recognition_invalid_request"));
    }
    let message = send(
        config,
        bridge::context(&request),
        request.max_output_tokens,
        Purpose::Single,
        cancel,
    )
    .await?;
    response(&request, message)
}

/// Exercise the conversation provider with a single inert tool declaration.
/// Never execute the call or substitute the requested ID for missing metadata.
pub async fn check_model(
    config: &Config,
    cancel: CancellationToken,
) -> Result<Option<String>, LlmError> {
    let message = send(config, bridge::check_context(), 512, Purpose::Text, cancel).await?;
    let call = checked_call(&message)?.ok_or_else(|| LlmError::new("model_check_tool"))?;
    if call.name != CHECK_TOOL || call.arguments != json!({"status":"OK"}) {
        return Err(LlmError::new("model_check_tool"));
    }
    Ok(message.response_model.filter(|id| !id.trim().is_empty()))
}

async fn send(
    config: &Config,
    context: rpi_ai::Context,
    max_output_tokens: u32,
    purpose: Purpose,
    cancel: CancellationToken,
) -> Result<AssistantMessage, LlmError> {
    if cancel.is_cancelled() {
        return Err(LlmError::new("recognition_cancelled"));
    }
    let (model, provider) = crate::provider::build(config, purpose)
        .map_err(|_| LlmError::new("recognition_configuration"))?;
    let options = SimpleStreamOptions {
        signal: cancel,
        timeout: Some(config.limits.timeout),
        stream_idle_timeout: Some(config.limits.timeout),
        max_retries: Some(0),
        max_tokens: Some(u64::from(max_output_tokens).clamp(1, 16_384)),
        ..Default::default()
    };
    let (_, message) = request::execute(
        provider.as_ref(),
        &model,
        &context,
        options,
        ResponseLimits {
            text_bytes: None,
            message_bytes: Some(MAX_RESPONSE_BYTES),
            allow_tools: true,
        },
        None,
    )
    .await
    .map_err(|error| match error {
        RequestError::Cancelled => LlmError::new("recognition_cancelled"),
        RequestError::Timeout => LlmError::new("recognition_timeout"),
        RequestError::Incomplete => LlmError::new("provider_stream_incomplete"),
        RequestError::OutputLimit => LlmError::new("recognition_output_limit"),
        RequestError::ContextRejected | RequestError::Protocol => {
            LlmError::new("recognition_invalid_response")
        }
        RequestError::Provider(_, error) => classify_error(&error),
    })?;
    Ok(message)
}

fn checked_call(message: &AssistantMessage) -> Result<Option<&ToolCall>, LlmError> {
    if matches!(
        message.raw_stop_reason.as_deref(),
        Some("refusal" | "content_filter")
    ) {
        return Err(LlmError::new("provider_refusal"));
    }
    match message.stop_reason {
        StopReason::Length => return Err(LlmError::new("provider_output_truncated")),
        StopReason::Error | StopReason::Aborted => return Err(classify_error(message)),
        StopReason::Stop | StopReason::ToolUse => {}
        _ => return Err(LlmError::new("recognition_invalid_response")),
    }
    let calls: Vec<_> = message
        .content
        .iter()
        .filter_map(|c| {
            if let Content::ToolCall(c) = c {
                Some(c)
            } else {
                None
            }
        })
        .collect();
    if message.api == rpi_ai::types::Api::OpenaiResponses
        && calls
            .iter()
            .any(|call| !bridge::valid_responses_id(&call.id))
    {
        return Err(LlmError::new("recognition_unsupported_call_id"));
    }
    if calls.len() > 1
        || (calls.is_empty() && message.stop_reason == StopReason::ToolUse)
        || (!calls.is_empty() && message.stop_reason != StopReason::ToolUse)
    {
        return Err(LlmError::new("recognition_invalid_response"));
    }
    if let Some(call) = calls.first() {
        if call.recorded.is_some()
            || call.namespace.is_some()
            || call.id.is_empty()
            || !call.arguments.is_object()
        {
            return Err(LlmError::new("recognition_invalid_response"));
        }
        return Ok(Some(call));
    }
    Ok(None)
}

fn response(request: &LlmRequest, message: AssistantMessage) -> Result<LlmResponse, LlmError> {
    let content = if let Some(call) = checked_call(&message)? {
        if call.name != RESULT_TOOL || request.response_schema.is_none() {
            return Err(LlmError::new("recognition_invalid_tool"));
        }
        call.arguments.to_string()
    } else {
        Content::text_only(&message.content, "")
    };
    validate_output(&request.response_schema, &content)?;
    Ok(LlmResponse {
        model: message.response_model.unwrap_or(message.model),
        content,
        usage: message.usage,
    })
}
fn classify_error(message: &AssistantMessage) -> LlmError {
    let code = match diagnostics::classify(message) {
        "assistant_model_not_found" => return LlmError::new("model_not_found"),
        "assistant_tools_unsupported" => return LlmError::new("tools_unsupported"),
        "assistant_permission" if diagnostics::http_status(message) != Some(403) => {
            return LlmError::new("model_permission_denied");
        }
        "assistant_protocol" => "recognition_invalid_response",
        "assistant_cancelled" => "recognition_cancelled",
        "assistant_refusal" => "provider_refusal",
        "assistant_timeout" => "recognition_timeout",
        "assistant_stream_incomplete" => "provider_stream_incomplete",
        "assistant_network" | "assistant_tls" => "provider_request_failed",
        "assistant_output_truncated" => "provider_output_truncated",
        _ => "provider_error",
    };
    let mut error = LlmError::new(code);
    if let Some(status) =
        diagnostics::http_status(message).filter(|status| (400..600).contains(status))
    {
        error.record.details = json!({"status":status});
        error.record.code = "provider_http_error".into();
    }
    error
}

#[cfg(test)]
mod tests {
    use super::*;
    use rpi_ai::types::Api;

    #[test]
    fn output_token_limit_is_distinct_from_interrupted_stream() {
        let request = LlmRequest {
            system: None,
            user: "Reply with OK.".into(),
            max_output_tokens: 32,
            response_schema: None,
        };
        let message = AssistantMessage::terminal(
            Api::AnthropicMessages,
            "navi-owned",
            "model",
            StopReason::Length,
            "",
            0,
        );
        assert_eq!(
            response(&request, message).unwrap_err().record.code,
            "provider_output_truncated"
        );
    }

    #[test]
    fn local_schema_rejects_extra_fields_wrong_types_and_trailing_content() {
        let format = Some(
            json!({"type":"object","additionalProperties":false,"required":["grams"],"properties":{"grams":{"type":"number","exclusiveMinimum":0}}}),
        );
        assert!(validate_output(&format, r#"{"grams":100}"#).is_ok());
        for text in [
            r#"{"grams":"100"}"#,
            r#"{"grams":0}"#,
            r#"{"grams":100,"write":true}"#,
            r#"{"grams":100} trailing"#,
            "{}",
            "[]",
        ] {
            assert!(validate_output(&format, text).is_err(), "{text}");
        }
        assert!(validate_output(&format, &" ".repeat(MAX_RESPONSE_BYTES + 1)).is_err());
    }

    #[test]
    fn local_schema_preserves_draft7_default_format_validation() {
        let schema = Some(
            json!({"type":"object","properties":{"email":{"type":"string","format":"email"}}}),
        );
        assert!(validate_output(&schema, r#"{"email":"owner@example.com"}"#).is_ok());
        assert!(validate_output(&schema, r#"{"email":"not-an-email"}"#).is_err());
    }

    #[test]
    fn classifications_use_status_prefix_and_never_retain_provider_text() {
        let message = |text: &str| {
            AssistantMessage::terminal(
                Api::OpenaiCompletions,
                "navi-owned",
                "model",
                StopReason::Error,
                text,
                0,
            )
        };
        let error = classify_error(&message("http error 401: credential contents 503"));
        assert_eq!(error.record.details, json!({"status":401}));
        assert_eq!(error.to_string(), "provider_http_error");
        assert_eq!(
            classify_error(&message("invalid result id 401"))
                .record
                .details,
            json!({})
        );
        assert_eq!(
            classify_error(&message(
                "OpenAI Responses stream ended before a terminal response event"
            ))
            .record
            .code,
            "provider_stream_incomplete"
        );
    }

    #[tokio::test]
    async fn precancelled_call_never_needs_a_provider() {
        let config = Config {
            provider: crate::Provider::Anthropic,
            base_url: "invalid".into(),
            api_key: String::new(),
            model: "model".into(),
            system_prompt: String::new(),
            limits: crate::Limits::default(),
            context_summary: None,
            earlier_context: None,
            session: None,
        };
        let request = LlmRequest {
            system: None,
            user: "Reply with OK.".into(),
            max_output_tokens: 32,
            response_schema: None,
        };
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert_eq!(
            complete(&config, request, cancel)
                .await
                .unwrap_err()
                .record
                .code,
            "recognition_cancelled"
        );
    }
}
