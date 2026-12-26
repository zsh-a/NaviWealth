//! Bounded text completions, model discovery and connection checks through pi-rust.

mod streaming;

use std::{sync::OnceLock, time::Duration};

use navi_assistant::recognition::{self as runtime, LlmError, LlmRequest};

use crate::features::models::{
    failure::{ModelFailure, ProviderError, ResponseFailure},
    profile::ModelAccount,
};

use crate::infrastructure::diagnostics::Operation;

const COMPLETION_TIMEOUT: Duration = Duration::from_secs(150);
const PING_TIMEOUT: Duration = Duration::from_secs(60);
// Reasoning and the final structured reading can share the same token budget.
pub(crate) const SINGLE_CALL_OUTPUT_TOKENS: u32 = 8_000;

fn configuration(account: &ModelAccount, timeout: Duration) -> navi_assistant::Config {
    account.assistant_config(
        crate::infrastructure::diagnostics::new_trace(),
        String::new(),
        navi_assistant::Limits {
            timeout,
            output_tokens: SINGLE_CALL_OUTPUT_TOKENS.into(),
            ..Default::default()
        },
        None,
    )
}

pub(crate) async fn list_models(account: ModelAccount) -> Result<Vec<String>, ModelFailure> {
    streaming::run(
        account,
        Duration::from_secs(15),
        |config, cancel| async move { runtime::list_models(&config, cancel).await },
    )
    .await
}

pub(crate) enum ModelCheck {
    Verified(f64),
    Different(String),
    Unreported,
}

pub(crate) async fn check_model(account: ModelAccount) -> Result<ModelCheck, ModelFailure> {
    let started = nsh_core::time::now();
    let requested = account.model.trim().to_owned();
    let check = streaming::run(account, PING_TIMEOUT, |config, cancel| async move {
        runtime::check_model(&config, cancel).await
    });
    let reported = diagnosed("assistant.connection_test", check).await?;
    Ok(match reported.as_deref().map(str::trim) {
        Some(id) if id == requested => ModelCheck::Verified(started.elapsed().as_secs_f64()),
        Some(id)
            if id.len() <= 256
                && !id.contains(char::is_whitespace)
                && !id.contains(char::is_control) =>
        {
            ModelCheck::Different(id.to_owned())
        }
        _ => ModelCheck::Unreported,
    })
}

pub(crate) async fn complete(
    account: ModelAccount,
    request: LlmRequest,
    reason: &'static str,
) -> Result<runtime::LlmResponse, ModelFailure> {
    let call = streaming::run(
        account,
        COMPLETION_TIMEOUT,
        move |config, cancel| async move { runtime::complete(&config, request, cancel).await },
    );
    diagnosed(reason, call).await
}

/// Record only typed transport/validation outcomes, never model identity,
/// input, provider response or account details.
async fn diagnosed<T>(
    reason: &'static str,
    call: impl Future<Output = Result<T, ModelFailure>>,
) -> Result<T, ModelFailure> {
    let diagnostic = Operation::start("assistant", reason);
    let result = call.await;
    match &result {
        Ok(_) => diagnostic.finish("success"),
        Err(ModelFailure::Response(ResponseFailure::Cancelled)) => diagnostic.finish("cancelled"),
        Err(failure) => diagnostic.finish_as("failed", diagnostic_reason(failure)),
    }
    result
}

fn diagnostic_reason(failure: &ModelFailure) -> &'static str {
    match failure {
        ModelFailure::Offline => "assistant.network",
        ModelFailure::Timeout => "assistant.timeout",
        ModelFailure::Provider(problem) => match problem {
            ProviderError::Unauthorized => "assistant.authentication",
            ProviderError::Forbidden | ProviderError::PermissionDenied => "assistant.permission",
            ProviderError::ToolsUnsupported => "assistant.protocol",
            ProviderError::ModelNotFound | ProviderError::NotFound | ProviderError::Rejected(_) => {
                "assistant.http_client"
            }
            ProviderError::RateLimited => "assistant.rate_limit",
            ProviderError::Server(_) => "assistant.http_server",
        },
        ModelFailure::Truncated => "assistant.output_limit",
        ModelFailure::Refused => "assistant.refused",
        ModelFailure::Response(problem) => match problem {
            ResponseFailure::OutputLimit => "assistant.output_limit",
            ResponseFailure::Configuration | ResponseFailure::Request => "assistant.configuration",
            ResponseFailure::Worker | ResponseFailure::Cancelled => "assistant.interrupted",
            ResponseFailure::Provider => "assistant.provider",
            _ => "assistant.protocol",
        },
    }
}

fn llm_failure(error: LlmError) -> ModelFailure {
    let code = error.record.code.as_str();
    // Only allowlisted classifications and a validated HTTP status reach UI/logs.
    let status = error
        .record
        .details
        .get("status")
        .and_then(serde_json::Value::as_u64)
        .filter(|status| (400..600).contains(status))
        .unwrap_or(0) as u16;
    let detail = match code {
        "recognition_invalid_json" => Some(ResponseFailure::Json),
        "recognition_schema_mismatch" => Some(ResponseFailure::Schema),
        "recognition_invalid_response" | "recognition_unsupported_call_id" => {
            Some(ResponseFailure::Protocol)
        }
        "recognition_invalid_tool" => Some(ResponseFailure::Tool),
        "model_check_tool" => Some(ResponseFailure::ModelCheckTool),
        "recognition_output_limit" => Some(ResponseFailure::OutputLimit),
        "provider_stream_incomplete" => Some(ResponseFailure::Stream),
        "recognition_configuration" | "recognition_invalid_schema" => {
            Some(ResponseFailure::Configuration)
        }
        "recognition_invalid_request" => Some(ResponseFailure::Request),
        "recognition_cancelled" => Some(ResponseFailure::Cancelled),
        _ => None,
    };
    if let Some(detail) = detail {
        return ModelFailure::Response(detail);
    }
    if code.contains("timeout") {
        return ModelFailure::Timeout;
    }
    if code.contains("refusal") || code.contains("content_filter") {
        return ModelFailure::Refused;
    }
    if code == "provider_output_truncated" {
        return ModelFailure::Truncated;
    }
    if code.contains("network")
        || code.contains("transport")
        || matches!(code, "provider_connect_failed" | "provider_request_failed")
    {
        return ModelFailure::Offline;
    }
    let problem = match status {
        _ if code == "model_not_found" => ProviderError::ModelNotFound,
        _ if code == "tools_unsupported" => ProviderError::ToolsUnsupported,
        _ if code == "model_permission_denied" => ProviderError::PermissionDenied,
        401 => ProviderError::Unauthorized,
        403 => ProviderError::Forbidden,
        404 => ProviderError::NotFound,
        429 => ProviderError::RateLimited,
        500..=599 => ProviderError::Server(status),
        400..=499 => ProviderError::Rejected(status),
        _ if code.contains("rate_limit") => ProviderError::RateLimited,
        _ => return ModelFailure::Response(ResponseFailure::Provider),
    };
    ModelFailure::Provider(problem)
}

pub use streaming::use_host_model_transport;

#[cfg(test)]
mod tests {
    use super::*;
    use navi_health::recognition::Lang;
    use serde_json::json;

    #[test]
    fn standalone_calls_have_independent_routing_sessions() {
        let account = ModelAccount::new(navi_assistant::Provider::OpenAiCompatible);
        let check = configuration(&account, PING_TIMEOUT).session.unwrap();
        let review = configuration(&account, COMPLETION_TIMEOUT).session.unwrap();
        assert!(!check.id.is_empty());
        assert_ne!(check.id, review.id);
        assert_eq!(
            check.user_agent,
            concat!("NaviWealth/", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn failures_keep_classification_and_reject_untrusted_diagnostics() {
        for (code, expected) in [
            (
                "recognition_invalid_json",
                ModelFailure::Response(ResponseFailure::Json),
            ),
            (
                "recognition_schema_mismatch",
                ModelFailure::Response(ResponseFailure::Schema),
            ),
            (
                "provider_stream_incomplete",
                ModelFailure::Response(ResponseFailure::Stream),
            ),
            ("provider_output_truncated", ModelFailure::Truncated),
            (
                "recognition_unsupported_call_id",
                ModelFailure::Response(ResponseFailure::Protocol),
            ),
            (
                "secret_response_contents",
                ModelFailure::Response(ResponseFailure::Provider),
            ),
        ] {
            let mut error = LlmError::new(code);
            error.record.details =
                json!({"body":"secret_response_contents", "status": 65536 + 401});
            assert_eq!(llm_failure(error), expected);
        }
        for status in [400, 401, 413, 429, 503, 529] {
            let mut error = LlmError::new("provider_http_error");
            error.record.details = json!({"status":status,"body":"secret_response_contents"});
            let failure = llm_failure(error);
            let (_, body) =
                crate::i18n::model_failure::failure_copy(crate::i18n::strings(Lang::Zh), &failure);
            assert!(body.contains(&format!("HTTP {status}")));
            assert!(!body.contains("secret_response_contents"));
        }
    }
}
