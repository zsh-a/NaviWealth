//! Metadata only: no inference, conversation or device data.
use super::{CancellationToken, Config, LlmError};
use crate::{Provider, provider};
use serde::Deserialize;

#[derive(Deserialize)]
struct Page {
    data: Vec<Entry>,
    #[serde(default)]
    has_more: bool,
    last_id: Option<String>,
}
#[derive(Deserialize)]
struct Entry {
    id: String,
}

fn endpoint(provider: Provider, base: &str) -> String {
    // Follow the API roots used by the corresponding pi-rust transports.
    if provider == Provider::OpenAiCompatible {
        if let Some(root) = base.strip_suffix("/chat/completions") {
            return format!("{root}/models");
        }
        if base
            .rsplit('/')
            .next()
            .and_then(|v| v.strip_prefix('v'))
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        {
            return format!("{base}/models");
        }
    }
    if provider == Provider::OpenAiResponses && base.ends_with("/v1") {
        return format!("{base}/models");
    }
    format!("{base}/v1/models")
}

pub async fn list_models(
    config: &Config,
    cancel: CancellationToken,
) -> Result<Vec<String>, LlmError> {
    tokio::select! {
        _ = cancel.cancelled() => Err(LlmError::new("recognition_cancelled")),
        result = tokio::time::timeout(config.limits.timeout, fetch(config)) => {
            result.unwrap_or_else(|_| Err(LlmError::new("provider_timeout")))
        }
    }
}

async fn fetch(config: &Config) -> Result<Vec<String>, LlmError> {
    let invalid = || LlmError::new("recognition_invalid_response");
    let configuration = |_: String| LlmError::new("assistant_configuration");
    let network = |e: reqwest::Error| {
        LlmError::new(if e.is_timeout() {
            "provider_timeout"
        } else {
            "provider_network"
        })
    };
    let base =
        provider::normalize_base(config.provider, &config.base_url).map_err(configuration)?;
    let client = provider::http_client(config).map_err(configuration)?;
    let mut request = client.get(endpoint(config.provider, &base));
    for (name, value) in provider::routing_headers(config, &base).map_err(configuration)? {
        request = request.header(name, value);
    }
    let key = config.api_key.trim();
    if config.provider == Provider::Anthropic {
        if key.is_empty() {
            return Err(LlmError::new("assistant_configuration"));
        }
        request = request
            .header("anthropic-version", "2023-06-01")
            .header("x-api-key", key);
    } else if !key.is_empty() {
        request = request.bearer_auth(key);
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut cursor = None::<String>;
    let mut remaining = 4 * 1024 * 1024usize;
    for _ in 0..8 {
        let mut page = request.try_clone().ok_or_else(invalid)?;
        if let Some(id) = &cursor {
            page = page.query(&[("after_id", id)]);
        }
        let mut response = page.send().await.map_err(network)?;
        if !response.status().is_success() {
            let mut error = LlmError::new("provider_http");
            error.record.details = serde_json::json!({"status":response.status().as_u16()});
            return Err(error);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network)? {
            remaining = remaining.checked_sub(chunk.len()).ok_or_else(invalid)?;
            bytes.extend_from_slice(&chunk);
        }
        let page: Page = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        for Entry { id } in page.data {
            if !id.is_empty()
                && id.len() <= 256
                && !id.chars().any(|ch| ch.is_control() || ch.is_whitespace())
            {
                ids.insert(id);
            }
        }
        if !page.has_more || config.provider != Provider::Anthropic {
            return Ok(ids.into_iter().collect());
        }
        cursor = Some(
            page.last_id
                .filter(|id| ids.contains(id) && cursor.as_ref() != Some(id))
                .ok_or_else(invalid)?,
        );
    }
    Err(invalid())
}
