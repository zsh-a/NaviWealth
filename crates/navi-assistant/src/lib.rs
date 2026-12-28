//! A mobile host boundary around pi-rust. No shell, file tools, environment
//! credentials or implicit persistence: the application owns all of those.

mod compaction;
mod diagnostics;
mod history;
mod provider;
pub mod recognition;
mod request;
mod runner;

use std::{sync::Arc, time::Duration};

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use compaction::{ContextSummary, EarlierContext, validate_context_summary};
pub use history::INTERRUPTED_TOOL_RESULT;
pub use rpi_agent::{AgentEvent, AgentMessage};
pub use rpi_ai::types::{AssistantMessageEvent, Content, StopReason, Usage};
pub use runner::{Steering, run, run_interactive, run_multimodal};
pub use tokio_util::sync::CancellationToken;

/// Validate persisted provider history before accepting an imported backup.
/// Incomplete calls from an interrupted run are valid; continuation closes
/// them as errors. Unknown roles, malformed messages and orphan results fail.
pub fn validate_history(values: &[Value]) -> Result<(), String> {
    history::decode(values.to_vec()).map(|_| ())
}

/// Seal a host-side interruption when the worker cannot deliver a final checkpoint.
pub fn close_interrupted_calls(values: &[Value]) -> Result<Vec<Value>, String> {
    history::decode(values.to_vec()).map(|messages| history::encode(&messages))
}

/// The three wire protocols available to an owner-configured model account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Anthropic,
    OpenAiCompatible,
    OpenAiResponses,
}

impl Provider {
    pub const ALL: [Self; 3] = [
        Self::Anthropic,
        Self::OpenAiCompatible,
        Self::OpenAiResponses,
    ];

    pub fn api(self) -> rpi_ai::Api {
        match self {
            Self::Anthropic => rpi_ai::Api::AnthropicMessages,
            Self::OpenAiCompatible => rpi_ai::Api::OpenaiCompletions,
            Self::OpenAiResponses => rpi_ai::Api::OpenaiResponses,
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Anthropic => "https://api.anthropic.com/v1",
            Self::OpenAiCompatible | Self::OpenAiResponses => "https://api.openai.com/v1",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Anthropic => "claude-opus-5-5",
            Self::OpenAiCompatible | Self::OpenAiResponses => "",
        }
    }

    pub fn requires_key(self) -> bool {
        self == Self::Anthropic
    }
}

/// Host identity for conversation-affine gateways. Never serialized as model input.
#[derive(Clone)]
pub struct ClientSession {
    pub user_agent: &'static str,
    /// A local conversation key, or a fresh key for a standalone request.
    pub id: String,
}

/// Intentionally has no Debug implementation: credentials never enter logs.
#[derive(Clone)]
pub struct Config {
    pub session: Option<ClientSession>,
    pub provider: Provider,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub system_prompt: String,
    pub limits: Limits,
    /// A previously saved, source-bound summary. Never an approved memory or instruction.
    pub context_summary: Option<ContextSummary>,
    /// History from the uninterrupted destination only, never replayed as live messages.
    pub earlier_context: Option<EarlierContext>,
}

#[derive(Debug, Clone)]
pub struct Limits {
    pub max_turns: usize,
    pub timeout: Duration,
    /// Serialized provider context bound, in UTF-8 bytes (conservative for CJK).
    pub max_text_bytes: usize,
    /// Input + output tokens, as configured for the model endpoint.
    pub context_window: u64,
    pub output_tokens: u64,
}

pub const MAX_TURNS: usize = 32;
pub const DEFAULT_CONTEXT_WINDOW: u64 = 256 * 1024;
pub const CONTEXT_WINDOWS: std::ops::RangeInclusive<u64> = 16_384..=1_048_576;

impl Limits {
    /// Allow roughly one context window of output across a tool loop.
    /// Smaller models retain at least eight calls; a long loop shares a
    /// single deadline with compaction and remains owner-cancellable.
    pub fn for_conversation(mut self) -> Self {
        let turns = (self.context_window / self.output_tokens.max(1)).clamp(8, MAX_TURNS as u64);
        self.max_turns = turns as usize;
        self.timeout = Duration::from_secs((turns * 20).min(600));
        self
    }

    /// Serialized text ceiling after reserving room for output and this
    /// turn's images. Provider usage may trigger compaction earlier.
    pub fn input_text_bytes(&self, image_tokens: u64) -> usize {
        let available = self
            .context_window
            .saturating_sub(self.output_tokens)
            .saturating_sub(image_tokens);
        self.max_text_bytes
            .min(available.saturating_mul(4) as usize)
    }

    // Keep the byte guard independent of which profile window is the default.
    fn text_ceiling(tokens: u64) -> usize {
        (tokens.saturating_mul(120_000) / 32_768).min(1_000_000) as usize
    }

    pub fn with_context_window(mut self, tokens: u64) -> Self {
        self.context_window = tokens;
        self.max_text_bytes = Self::text_ceiling(tokens);
        self.output_tokens = self.output_tokens.min(tokens / 4);
        self
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_turns: 8,
            timeout: Duration::from_secs(150),
            max_text_bytes: Self::text_ceiling(DEFAULT_CONTEXT_WINDOW),
            context_window: DEFAULT_CONTEXT_WINDOW,
            output_tokens: 8192,
        }
    }
}

/// What to do after a successful tool result. Failures always allow correction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Completion {
    Continue,
    EndTurn,
    /// Resolve a nested call against these targets, inheriting their completion policy.
    Dispatch(Arc<[ToolSpec]>),
}

impl Completion {
    fn target(&self, args: &Value) -> Option<&ToolSpec> {
        let Self::Dispatch(targets) = self else {
            return None;
        };
        let name = args.get("name")?.as_str()?;
        targets.iter().find(|t| t.name == name)
    }

    fn ends_turn(&self, args: &Value) -> bool {
        matches!(self, Self::EndTurn)
            || self
                .target(args)
                .is_some_and(|t| t.completion == Self::EndTurn)
    }
}

/// Transport ceiling, large enough for the full extension registry plus
/// built-ins. The host must not silently truncate a tool list to fit.
pub const MAX_TOOLS: usize = 128;
/// Bound the result before counting a host call as successful.
pub const MAX_TOOL_RESULT_BYTES: usize = 64_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSpec {
    pub completion: Completion,
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

/// A prepared, metadata-free image owned by the host. Image bytes are sent only
/// for this owner-submitted turn; checkpoints retain an omission notice instead
/// of base64. The host keeps file references and explicitly reattaches evidence.
#[derive(Clone)]
pub struct ImageInput {
    pub mime_type: String,
    pub data: Vec<u8>,
}

/// Encode once, before the host credits plan progress or caches a result.
#[derive(Clone, Debug)]
pub struct ToolOutput(String);

impl ToolOutput {
    pub fn encode(value: Value) -> Result<Self, String> {
        let text = value.to_string();
        if text.len() > MAX_TOOL_RESULT_BYTES {
            return Err("assistant_tool_result_limit".into());
        }
        Ok(Self(text))
    }
}

/// Tool failures should be safe, user-facing codes, never raw network errors.
pub type ToolHandler =
    Arc<dyn Fn(String, Value) -> BoxFuture<'static, Result<ToolOutput, String>> + Send + Sync>;
pub type EventHandler = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Debug, Clone)]
pub enum Event {
    /// Native pi-rust display events. Checkpoint and compaction notifications
    /// below belong to the local session lifecycle.
    Agent(Box<AgentEvent>),
    /// Full transcript, including provider-native tool IDs and signatures.
    /// The host must persist this before accepting a subsequent turn.
    Checkpoint(Vec<Value>),
    /// Only the model's input window was shortened; the transcript remains intact.
    ContextTrimmed {
        messages: usize,
    },
    SummaryStarted,
    /// Cache against the archived source, never the active transcript.
    EarlierSummaryUpdated {
        segment_id: String,
        summary: ContextSummary,
    },
    /// Persist both fields atomically. The source prefix is part of this full history.
    SummaryUpdated {
        summary: ContextSummary,
        history: Vec<Value>,
    },
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub history: Vec<Value>,
    pub text: String,
    pub context_summary: Option<ContextSummary>,
    /// Provider requests in this turn, including context summaries.
    pub requests: usize,
    /// Native provider usage reported during the turn.
    pub usage: Usage,
}
