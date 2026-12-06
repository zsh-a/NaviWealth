//! Bounded Review readings and model connection tests through pi-rust.

mod streaming;

use std::{sync::OnceLock, time::Duration};

use navi_assistant::recognition::{self as runtime, LlmError, LlmRequest};
use serde_json::json;

use crate::domain::{
    ProviderError, ResponseFailure, VisionFailure,
    account::{ModelAccount, Provider},
};

pub const RECOGNIZE_TIMEOUT: Duration = Duration::from_secs(150);
pub const PING_TIMEOUT: Duration = Duration::from_secs(60);

fn configuration(account: &ModelAccount, timeout: Duration) -> navi_assistant::Config {
    navi_assistant::Config {
        provider: match account.provider {
            Provider::Anthropic => navi_assistant::Provider::Anthropic,
            Provider::OpenAiCompatible => navi_assistant::Provider::OpenAiCompatible,
            Provider::OpenAiResponses => navi_assistant::Provider::OpenAiResponses,
        },
        base_url: account.normalized_base_url(),
        api_key: account.api_key.clone(),
        model: account.model.trim().to_owned(),
        system_prompt: String::new(),
        limits: navi_assistant::Limits {
            timeout,
            output_tokens: 8000,
            ..Default::default()
        },
        context_summary: None,
    }
}

/// One bounded Review call; the terminal result is schema-checked by the
/// provider adapter and parsed by `domain::review_reading`.
pub async fn read_review(
    account: ModelAccount,
    system: String,
    user: String,
) -> Result<(String, String), VisionFailure> {
    let request = LlmRequest {
        system: Some(system),
        user,
        max_output_tokens: 2000,
        response_schema: Some(crate::domain::review_reading::schema()),
    };
    let response = streaming::complete(account, request, RECOGNIZE_TIMEOUT).await?;
    Ok((response.content, response.model.chars().take(200).collect()))
}

/// A separately owner-reviewed extension task. Uses the same bounded,
/// cancellable text completion and provider schema validation as Review.
#[cfg(feature = "extensions")]
pub(super) async fn run_model_task(
    account: ModelAccount,
    request: LlmRequest,
) -> Result<runtime::LlmResponse, VisionFailure> {
    streaming::complete(account, request, RECOGNIZE_TIMEOUT).await
}

pub async fn ping(account: ModelAccount) -> Result<(String, f64), VisionFailure> {
    let started = nsh_core::time::now();
    let request = LlmRequest {
        system: None,
        user: "Reply with OK.".into(),
        max_output_tokens: 32,
        response_schema: None,
    };
    let response = streaming::complete(account, request, PING_TIMEOUT).await?;
    Ok((response.model, started.elapsed().as_secs_f64()))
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
        log::warn!("vision: model request failed (code={})", detail.code());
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

pub(super) fn record_context(
    payload: &mut serde_json::Value,
    draft: &crate::domain::capture::Draft,
) {
    use crate::domain::capture::Record;
    use navi_finance::{assets, holdings::format_units, money::format};
    let records = draft.records.iter().map(|record| match record {
        Record::Money { day, draft } => json!({"kind":"money","day":day,"money":draft}),
        Record::Meal { day, slot, estimate,source_image } => {
            let foods: Vec<_> = estimate.foods.iter().map(|food| json!({"name":food.name,"grams":food.grams})).collect();
            json!({"kind":"meal","day":day,"slot":slot,"meal":{"title":estimate.title,"foods":foods,"source_image":source_image.number()}})
        }
        Record::Weight {day,kg} => json!({"kind":"weight","day":day,"weight_kg":kg}),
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
    payload["current_records"] = json!(records);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::recognition::Lang;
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
                crate::pages::review_failure_copy(crate::i18n::strings(Lang::Zh), &failure);
            assert!(body.contains(&format!("HTTP {status}")));
            assert!(!body.contains("secret_response_contents"));
        }
    }
}
