//! Text-only request and result of one bounded model call.
use serde::Serialize;
use serde_json::{Value, json};

/// One user prompt, optionally with host instructions and a structured result
/// schema. Endpoint, credentials and model are owned by Config.
#[derive(Debug, Clone, Serialize)]
pub struct LlmRequest {
    pub system: Option<String>,
    pub user: String,
    pub max_output_tokens: u32,
    pub response_schema: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct LlmResponse {
    /// The provider's returned model, when present, otherwise the configured model.
    pub model: String,
    /// Terminal text or the validated structured result encoded as JSON.
    pub content: String,
    /// Native provider-reported token usage (including cache and reasoning).
    pub usage: crate::Usage,
}

#[derive(Debug, Clone)]
pub struct LlmErrorRecord {
    pub code: String,
    pub details: Value,
}
#[derive(Debug, Clone)]
pub struct LlmError {
    pub record: LlmErrorRecord,
}
impl LlmError {
    pub fn new(code: &str) -> Self {
        Self {
            record: LlmErrorRecord {
                code: code.into(),
                details: json!({}),
            },
        }
    }
}
impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.record.code)
    }
}
impl std::error::Error for LlmError {}
