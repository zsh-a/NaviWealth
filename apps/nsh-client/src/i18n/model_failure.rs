//! Localized recovery copy and allowlisted diagnostic codes only.
use crate::{
    features::models::failure::{ProviderError, ResponseFailure, VisionFailure},
    i18n::Strings,
};
use navi_health::recognition::Lang;

type Copy = (&'static str, &'static str);
fn localized(strings: &Strings, en: Copy, zh: Copy) -> Copy {
    if strings.lang == Lang::Zh { zh } else { en }
}

/// The title and copy that explain `failure`.
pub fn failure_copy(strings: &'static Strings, failure: &VisionFailure) -> (&'static str, String) {
    let pair = |(title, body): (&'static str, &'static str)| (title, body.to_owned());
    let (title, body) = match failure {
        VisionFailure::Offline => pair(strings.failure_offline),
        VisionFailure::Timeout => pair(strings.failure_timeout),
        VisionFailure::Truncated => pair(localized(
            strings,
            (
                "The model stopped before finishing",
                "The reply reached the model's output limit. Retry or choose another model.",
            ),
            (
                "模型未能完整输出",
                "接收结果时，模型达到输出长度上限。请重试，或更换模型。",
            ),
        )),
        VisionFailure::Response(detail) => pair(response_copy(strings, *detail)),
        VisionFailure::Refused => pair(strings.failure_refused),
        VisionFailure::Provider(error) => match error {
            ProviderError::Unauthorized => pair(strings.failure_unauthorized),
            ProviderError::Forbidden | ProviderError::PermissionDenied => {
                pair(strings.failure_forbidden)
            }
            ProviderError::ModelNotFound => pair(localized(
                strings,
                (
                    "Model not found",
                    "Check the model ID for this endpoint and account.",
                ),
                ("找不到指定模型", "请核对该服务地址和账户下可用的模型 ID。"),
            )),
            ProviderError::ToolsUnsupported => pair(localized(
                strings,
                (
                    "Tool calling is not supported",
                    "Choose a model and API protocol that support tool calls.",
                ),
                ("不支持工具调用", "请选择支持工具调用的模型和 API 协议。"),
            )),
            ProviderError::NotFound => pair(strings.failure_not_found),
            ProviderError::RateLimited => pair(strings.failure_rate_limited),
            ProviderError::Server(_) => pair(strings.failure_busy),
            ProviderError::Rejected(_) => pair(strings.failure_rejected),
        },
    };
    let code = diagnostic_code(failure);
    let label = if strings.lang == Lang::Zh {
        "诊断码"
    } else {
        "Diagnostic code"
    };
    (
        title,
        format!("{body}\n{label}: {code} · v{}", env!("CARGO_PKG_VERSION")),
    )
}

fn response_copy(strings: &Strings, detail: ResponseFailure) -> Copy {
    match detail {
        ResponseFailure::Json => localized(
            strings,
            (
                "The reply was not readable",
                "Decoding failed: the model did not return valid JSON. Retry; if it recurs, try another model.",
            ),
            (
                "模型返回的内容无法解析",
                "解析结果失败：模型未返回有效的 JSON。可以重试；若反复出现，请更换模型。",
            ),
        ),
        ResponseFailure::Schema => localized(
            strings,
            (
                "The reply has missing or invalid fields",
                "Response validation failed: required fields were missing, had incorrect types, or unexpected fields were returned. Retry or use another model.",
            ),
            (
                "模型返回的字段不符合要求",
                "校验结果失败：必填字段缺失、类型错误或存在多余字段。可以重试；若反复出现，请更换模型。",
            ),
        ),
        ResponseFailure::Protocol => localized(
            strings,
            (
                "The service returned an inconsistent reply",
                "Protocol validation failed: completion status and result or tool calls did not match. Retry; if it recurs, check the API protocol and service compatibility.",
            ),
            (
                "服务返回的响应不一致",
                "校验响应失败：结束状态与结果或工具调用不匹配。可以重试；若反复出现，请检查 API 协议及服务兼容性。",
            ),
        ),
        ResponseFailure::ModelCheckTool => localized(
            strings,
            (
                "Tool check failed",
                "The model did not return the expected tool call. Check the model ID and tool support for this API protocol.",
            ),
            (
                "工具调用测试未通过",
                "模型没有按要求调用测试工具。请核对模型 ID，并确认所选协议和模型支持工具调用。",
            ),
        ),
        ResponseFailure::Tool => localized(
            strings,
            (
                "The model returned an unsupported action",
                "The reply used an unexpected tool. No action was executed. Retry or use another model.",
            ),
            (
                "模型返回了不支持的操作",
                "校验结果时发现非预期的工具调用，未执行该操作。请重试或更换模型。",
            ),
        ),
        ResponseFailure::OutputLimit => localized(
            strings,
            (
                "The reply was too large",
                "Receiving stopped because the response exceeded the app limit. Retry or choose another model.",
            ),
            (
                "模型返回的内容过大",
                "接收结果时，响应超过应用大小限制。请重试，或更换模型。",
            ),
        ),
        ResponseFailure::Stream => localized(
            strings,
            (
                "The reply ended before completion",
                "Receiving ended without a complete response. The connection or service may have interrupted the stream. Check the network and retry.",
            ),
            (
                "模型响应未接收完整",
                "接收结果时，响应流未正常结束。可能是连接或服务中断，请检查网络后重试。",
            ),
        ),
        ResponseFailure::Configuration => localized(
            strings,
            (
                "The model request could not be configured",
                "Request setup failed. Check the API protocol, URL and model; if they are correct, update the app.",
            ),
            (
                "无法配置模型请求",
                "准备请求失败。请检查 API 协议、地址和模型；配置无误时请更新应用。",
            ),
        ),
        ResponseFailure::Request => localized(
            strings,
            (
                "The model request could not be prepared",
                "The request is invalid or too large. Try again; if it recurs, update the app.",
            ),
            (
                "无法准备模型请求",
                "发送前校验失败：请求无效或过大。请重试；若反复出现，请更新应用。",
            ),
        ),
        ResponseFailure::Worker => localized(
            strings,
            (
                "The model request was interrupted",
                "The local model task ended unexpectedly. Retry; if it recurs, restart the app.",
            ),
            (
                "本次请求意外中断",
                "本机模型任务意外结束。请重试；若反复出现，请重启应用。",
            ),
        ),
        ResponseFailure::Cancelled => localized(
            strings,
            (
                "Request cancelled",
                "This model request was cancelled. Retry when ready.",
            ),
            ("请求已取消", "本次模型请求已取消，需要时可重试。"),
        ),
        ResponseFailure::Provider => localized(
            strings,
            (
                "The model service returned an error",
                "The service failed without a recognized error category. Retry later; if it recurs, check the model and API protocol.",
            ),
            (
                "模型服务返回错误",
                "调用服务失败，未能取得可分类的错误原因。请稍后重试；若反复出现，请检查模型和 API 协议。",
            ),
        ),
    }
}

pub(crate) fn diagnostic_code(failure: &VisionFailure) -> String {
    match failure {
        VisionFailure::Response(detail) => detail.code().into(),
        VisionFailure::Provider(error) => match error {
            ProviderError::Unauthorized => "HTTP 401".into(),
            ProviderError::Forbidden => "HTTP 403".into(),
            ProviderError::PermissionDenied => "model_permission_denied".into(),
            ProviderError::ModelNotFound => "model_not_found".into(),
            ProviderError::ToolsUnsupported => "tools_unsupported".into(),
            ProviderError::NotFound => "HTTP 404".into(),
            ProviderError::RateLimited => "HTTP 429".into(),
            ProviderError::Server(status) | ProviderError::Rejected(status) => {
                format!("HTTP {status}")
            }
        },
        VisionFailure::Offline => "provider_request_failed".into(),
        VisionFailure::Timeout => "recognition_timeout".into(),
        VisionFailure::Truncated => "provider_output_truncated".into(),
        VisionFailure::Refused => "recognition_refused".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_details_distinguish_safe_failures() {
        for lang in [Lang::En, Lang::Zh] {
            let strings = crate::i18n::strings(lang);
            let stream = failure_copy(strings, &VisionFailure::Response(ResponseFailure::Stream));
            let length = failure_copy(strings, &VisionFailure::Truncated);
            assert_ne!(stream.0, length.0);
            assert!(stream.1.contains("provider_stream_incomplete"));
            assert!(length.1.contains("provider_output_truncated"));
            assert!(stream.1.contains(env!("CARGO_PKG_VERSION")));
            assert!(
                failure_copy(
                    strings,
                    &VisionFailure::Provider(ProviderError::Rejected(413))
                )
                .1
                .contains("HTTP 413")
            );
        }
    }
}
