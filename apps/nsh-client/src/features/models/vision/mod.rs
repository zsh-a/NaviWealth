//! Bounded Review readings and model connection tests through pi-rust.

mod streaming;

use std::{sync::OnceLock, time::Duration};

use navi_assistant::recognition::{self as runtime, LlmError, LlmRequest};
use serde_json::json;

use crate::features::models::{
    failure::{ProviderError, ResponseFailure, VisionFailure},
    profile::ModelAccount,
};

use crate::infrastructure::diagnostics::Operation;

pub const RECOGNIZE_TIMEOUT: Duration = Duration::from_secs(150);
pub const PING_TIMEOUT: Duration = Duration::from_secs(60);
// Reasoning and the final structured reading can share the same token budget.
const SINGLE_CALL_OUTPUT_TOKENS: u32 = 8_000;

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

/// One bounded Review call; the terminal result is schema-checked by the
/// provider adapter and parsed by `features::review::reading`.
pub async fn read_review(
    account: ModelAccount,
    system: String,
    user: String,
) -> Result<(String, String), VisionFailure> {
    let request = LlmRequest {
        system: Some(system),
        user,
        max_output_tokens: SINGLE_CALL_OUTPUT_TOKENS,
        response_schema: Some(crate::features::review::reading::schema()),
    };
    let response =
        diagnosed_complete(account, request, RECOGNIZE_TIMEOUT, "assistant.review").await?;
    Ok((response.content, response.model.chars().take(200).collect()))
}

/// A separately owner-reviewed extension task. Uses the same bounded,
/// cancellable text completion and provider schema validation as Review.
pub(crate) async fn run_model_task(
    account: ModelAccount,
    request: LlmRequest,
) -> Result<runtime::LlmResponse, VisionFailure> {
    diagnosed_complete(account, request, RECOGNIZE_TIMEOUT, "assistant.model_task").await
}

pub(crate) async fn list_models(account: ModelAccount) -> Result<Vec<String>, VisionFailure> {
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

pub(crate) async fn check_model(account: ModelAccount) -> Result<ModelCheck, VisionFailure> {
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

async fn diagnosed_complete(
    account: ModelAccount,
    request: LlmRequest,
    timeout: Duration,
    reason: &'static str,
) -> Result<runtime::LlmResponse, VisionFailure> {
    let call = streaming::run(account, timeout, move |config, cancel| async move {
        runtime::complete(&config, request, cancel).await
    });
    diagnosed(reason, call).await
}

/// Record only typed transport/validation outcomes, never model identity,
/// input, provider response or account details.
async fn diagnosed<T>(
    reason: &'static str,
    call: impl Future<Output = Result<T, VisionFailure>>,
) -> Result<T, VisionFailure> {
    let diagnostic = Operation::start("assistant", reason);
    let result = call.await;
    match &result {
        Ok(_) => diagnostic.finish("success"),
        Err(VisionFailure::Response(ResponseFailure::Cancelled)) => diagnostic.finish("cancelled"),
        Err(failure) => diagnostic.finish_as("failed", diagnostic_reason(failure)),
    }
    result
}

fn diagnostic_reason(failure: &VisionFailure) -> &'static str {
    match failure {
        VisionFailure::Offline => "assistant.network",
        VisionFailure::Timeout => "assistant.timeout",
        VisionFailure::Provider(problem) => match problem {
            ProviderError::Unauthorized => "assistant.authentication",
            ProviderError::Forbidden | ProviderError::PermissionDenied => "assistant.permission",
            ProviderError::ToolsUnsupported => "assistant.protocol",
            ProviderError::ModelNotFound | ProviderError::NotFound | ProviderError::Rejected(_) => {
                "assistant.http_client"
            }
            ProviderError::RateLimited => "assistant.rate_limit",
            ProviderError::Server(_) => "assistant.http_server",
        },
        VisionFailure::Truncated => "assistant.output_limit",
        VisionFailure::Refused => "assistant.refused",
        VisionFailure::Response(problem) => match problem {
            ResponseFailure::OutputLimit => "assistant.output_limit",
            ResponseFailure::Configuration | ResponseFailure::Request => "assistant.configuration",
            ResponseFailure::Worker | ResponseFailure::Cancelled => "assistant.interrupted",
            ResponseFailure::Provider => "assistant.provider",
            _ => "assistant.protocol",
        },
    }
}

fn llm_failure(error: LlmError) -> VisionFailure {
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
        return VisionFailure::Response(detail);
    }
    if code.contains("timeout") {
        return VisionFailure::Timeout;
    }
    if code.contains("refusal") || code.contains("content_filter") {
        return VisionFailure::Refused;
    }
    if code == "provider_output_truncated" {
        return VisionFailure::Truncated;
    }
    if code.contains("network")
        || code.contains("transport")
        || matches!(code, "provider_connect_failed" | "provider_request_failed")
    {
        return VisionFailure::Offline;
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
        _ => return VisionFailure::Response(ResponseFailure::Provider),
    };
    VisionFailure::Provider(problem)
}

pub use streaming::use_host_model_transport;

pub(crate) fn record_context(
    payload: &mut serde_json::Value,
    draft: &crate::features::capture::model::Draft,
) {
    use crate::features::capture::model::Record;
    use navi_finance::{assets, holdings::format_units, money::format};
    let mut records = draft.records.iter().map(|record| match record {
        Record::Money { day, draft,.. } => json!({"kind":"money","day":day,"money":draft}),
        Record::Meal { day,time, slot, estimate, payment,.. } => {
            let foods: Vec<_> = estimate.foods.iter().map(|food| json!({"name":food.name,"grams":food.grams})).collect();
            json!({"kind":"meal","day":day,"time":time,"slot":slot,"existing_payment":payment.as_ref().map(|p|json!({"id":p.entry.id,"diners":p.diners,"delivery":p.delivery})),"meal":{"title":estimate.title,"foods":foods}})
        }
        Record::Weight {day,kg,time,..} => json!({"kind":"weight","day":day,"time":time,"weight_kg":kg}),
        Record::Trade {day,security,currency,kind,quantity,price,amount,fee,cash} => {
            let dividend = *kind == navi_finance::holdings::Kind::Dividend;
            json!({"kind":"trade","day":day,"trade":{"security":security,"currency":currency,"kind":kind,
                "quantity":(!dividend).then(|| format_units(*quantity)), "unit_price":(!dividend).then(|| format_units(*price)),
                "amount":dividend.then(|| format(*amount)),"fee":format(*fee),"cash":cash}})
        }
        Record::Balance {day,account,actual} => json!({"kind":"balance","day":day,
            "balance":{"account":account,"actual":format(assets::displayed(account,*actual))}}),
        Record::Price {day,security,currency,price} => json!({"kind":"price","day":day,
            "price":{"security":security,"currency":currency,"unit_price":format_units(*price)}}),
        Record::Note {day,text} => json!({"kind":"note","day":day,"note":text}),
        Record::Account {day,account,purpose,opening} => json!({"kind":"account","day":day,
            "account":{"name":account.name(),"purpose":purpose,"currency":account.currency(),
                "opening":opening.map(|v| format(assets::displayed(account,v)))}}),
        Record::Budget {day,monthly} => json!({"kind":"budget","day":day,"budget":{"monthly":monthly.map(format)}}),
    }).collect::<Vec<_>>();
    for (value, record) in records.iter_mut().zip(&draft.records) {
        let numbers = record.image_numbers();
        if !numbers.is_empty() {
            value["images"] = json!(numbers);
        }
    }
    payload["current_records"] = json!(records);
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_health::recognition::Lang;

    #[test]
    fn standalone_calls_have_independent_routing_sessions() {
        let account = ModelAccount::new(navi_assistant::Provider::OpenAiCompatible);
        let check = configuration(&account, PING_TIMEOUT).session.unwrap();
        let review = configuration(&account, RECOGNIZE_TIMEOUT).session.unwrap();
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
                VisionFailure::Response(ResponseFailure::Json),
            ),
            (
                "recognition_schema_mismatch",
                VisionFailure::Response(ResponseFailure::Schema),
            ),
            (
                "provider_stream_incomplete",
                VisionFailure::Response(ResponseFailure::Stream),
            ),
            ("provider_output_truncated", VisionFailure::Truncated),
            (
                "recognition_unsupported_call_id",
                VisionFailure::Response(ResponseFailure::Protocol),
            ),
            (
                "secret_response_contents",
                VisionFailure::Response(ResponseFailure::Provider),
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
