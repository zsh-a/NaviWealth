//! The user's own model account: where photos go and with which key. The
//! key lives only on this device and is sent only to the account's base
//! URL; there is no NaviWealth relay.

use serde::{Deserialize, Serialize};

pub use navi_assistant::Provider;

/// A configured account. The key is kept apart from the rest (it is never
/// serialized with it).
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ModelAccount {
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    #[serde(skip)]
    pub api_key: String,
}

impl std::fmt::Debug for ModelAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelAccount")
            .field("provider", &self.provider)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &"[REDACTED]")
            .finish()
    }
}

/// Which field of an account is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountError {
    /// Not an `https://` (or `http://`) URL with a host.
    BaseUrl,
    /// Empty, or containing spaces.
    Model,
    ContextWindow,
    /// Missing where the provider needs one.
    ApiKey,
}

impl ModelAccount {
    /// A single owner profile feeds both conversational and one-shot calls.
    pub fn assistant_config(
        &self,
        session_id: String,
        system_prompt: String,
        limits: navi_assistant::Limits,
        context_summary: Option<navi_assistant::ContextSummary>,
    ) -> navi_assistant::Config {
        navi_assistant::Config {
            session: Some(navi_assistant::ClientSession {
                user_agent: concat!("NaviWealth/", env!("CARGO_PKG_VERSION")),
                id: session_id,
            }),
            provider: self.provider,
            base_url: self.normalized_base_url(),
            api_key: self.api_key.clone(),
            model: self.model.trim().to_owned(),
            system_prompt,
            limits: match self.context_window {
                Some(tokens) => limits.with_context_window(tokens),
                None => limits,
            },
            context_summary,
            earlier_context: None,
        }
    }
    /// A new account of `provider` with its defaults and no key.
    pub fn new(provider: Provider) -> Self {
        Self {
            provider,
            base_url: provider.default_base_url().to_owned(),
            model: provider.default_model().to_owned(),
            context_window: None,
            api_key: String::new(),
        }
    }

    /// The base URL without surrounding spaces or a trailing slash.
    pub fn normalized_base_url(&self) -> String {
        self.base_url.trim().trim_end_matches('/').to_owned()
    }

    /// The host requests go to (`api.anthropic.com`), for people to read.
    pub fn host(&self) -> String {
        let base = self.normalized_base_url();
        let rest = base
            .strip_prefix("https://")
            .or_else(|| base.strip_prefix("http://"))
            .unwrap_or(&base);
        rest.split(['/', '?', '#'])
            .next()
            .unwrap_or(rest)
            .to_owned()
    }

    /// Whether requests would travel unencrypted.
    pub fn is_cleartext(&self) -> bool {
        self.normalized_base_url().starts_with("http://")
    }

    /// Every field's first problem, in the order the form shows them.
    pub fn validate(&self) -> Vec<AccountError> {
        let mut errors = Vec::new();
        let base = self.normalized_base_url();
        let scheme_ok = base.starts_with("https://") || base.starts_with("http://");
        if !scheme_ok
            || self.host().is_empty()
            || base.contains(char::is_whitespace)
            || !url::Url::parse(&base).is_ok_and(|url| {
                url.host().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none()
            })
        {
            errors.push(AccountError::BaseUrl);
        }
        let model = self.model.trim();
        if model.is_empty() || model.contains(char::is_whitespace) {
            errors.push(AccountError::Model);
        }
        if self
            .context_window
            .is_some_and(|n| !navi_assistant::CONTEXT_WINDOWS.contains(&n))
        {
            errors.push(AccountError::ContextWindow);
        }
        if self.provider.requires_key() && self.api_key.trim().is_empty() {
            errors.push(AccountError::ApiKey);
        }
        errors
    }

    /// Whether photos can be sent with it.
    pub fn is_ready(&self) -> bool {
        self.validate().is_empty()
    }

    fn service(&self) -> (&'static str, String) {
        let provider = match self.provider {
            Provider::Anthropic => "anthropic",
            Provider::OpenAiCompatible => "openai",
            Provider::OpenAiResponses => "openai_responses",
        };
        let base = self.normalized_base_url();
        // Only scheme/authority are case-insensitive. A gateway path can name
        // a different tenant, so changing its case requires fresh consent.
        let destination = if let Some((scheme, rest)) = base.split_once("://") {
            let boundary = rest.find('/').unwrap_or(rest.len());
            format!(
                "{}://{}{}",
                scheme.to_ascii_lowercase(),
                rest[..boundary].to_ascii_lowercase(),
                &rest[boundary..],
            )
        } else {
            base
        };
        (provider, destination)
    }

    /// A grant covers models at one protocol and exact gateway path.
    pub fn service_key(&self) -> String {
        serde_json::to_string(&self.service()).expect("service identity")
    }

    /// Native transcripts, pending actions and retries still belong to one model.
    pub fn fingerprint(&self) -> String {
        let (provider, destination) = self.service();
        serde_json::to_string(&(provider, destination, self.model.trim())).expect("model identity")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_ready_once_keyed() {
        let mut account = ModelAccount::new(Provider::Anthropic);
        assert_eq!(account.validate(), vec![AccountError::ApiKey]);
        account.api_key = "sk-ant-123456".into();
        assert!(account.is_ready());
        assert_eq!(account.host(), "api.anthropic.com");
    }

    #[test]
    fn openai_compatible_servers_name_their_model_and_may_skip_the_key() {
        let mut account = ModelAccount::new(Provider::OpenAiCompatible);
        assert_eq!(account.validate(), vec![AccountError::Model]);
        account.model = "qwen-vl-max".into();
        account.base_url = "http://192.168.1.20:11434/v1/".into();
        assert!(account.is_ready());
        assert!(account.is_cleartext());
        assert_eq!(account.host(), "192.168.1.20:11434");
        assert_eq!(
            account.normalized_base_url(),
            "http://192.168.1.20:11434/v1"
        );
    }

    #[test]
    fn rejects_bad_urls_and_models() {
        let mut account = ModelAccount::new(Provider::Anthropic);
        account.api_key = "k".into();
        account.base_url = "ftp://example.com".into();
        account.model = "claude opus".into();
        assert_eq!(
            account.validate(),
            vec![AccountError::BaseUrl, AccountError::Model]
        );
        account.base_url = "https://".into();
        assert!(account.validate().contains(&AccountError::BaseUrl));
    }

    #[test]
    fn consent_follows_the_destination() {
        let mut a = ModelAccount::new(Provider::Anthropic);
        a.api_key = "one".into();
        let mut b = a.clone();
        b.api_key = "two".into();
        b.base_url = "https://API.anthropic.com/v1/".into();
        assert_eq!(a.fingerprint(), b.fingerprint());
        a.base_url = "https://gateway.example/v1/TeamA".into();
        b.base_url = "https://gateway.example/v1/teama".into();
        assert_ne!(a.fingerprint(), b.fingerprint());
        b.base_url = a.base_url.clone();
        b.model = "claude-haiku-5-5".into();
        assert_ne!(a.fingerprint(), b.fingerprint());
        a.base_url = "https://gateway.example/a|b".into();
        a.model = "c".into();
        b.base_url = "https://gateway.example/a".into();
        b.model = "b|c".into();
        assert_ne!(a.fingerprint(), b.fingerprint());
    }

    #[test]
    fn the_key_is_never_serialized() {
        let mut account = ModelAccount::new(Provider::Anthropic);
        account.api_key = "secret".into();
        let json = serde_json::to_string(&account).unwrap();
        assert!(!json.contains("secret"));
        assert!(!format!("{account:?}").contains("secret"));
        let back: ModelAccount = serde_json::from_str(&json).unwrap();
        assert!(back.api_key.is_empty());
    }
    #[test]
    fn openai_serialization_and_consent_use_the_same_identity() {
        let serialized = r#"{"provider":"open_ai_compatible","base_url":"https://api.openai.com/v1","model":"test-model"}"#;
        let account: ModelAccount = serde_json::from_str(serialized).unwrap();
        assert_eq!(serde_json::to_string(&account).unwrap(), serialized);
        assert_eq!(
            account.fingerprint(),
            r#"["openai","https://api.openai.com/v1","test-model"]"#
        );
        let mut responses = account.clone();
        responses.provider = Provider::OpenAiResponses;
        assert_ne!(responses.fingerprint(), account.fingerprint());
        assert_eq!(
            responses.fingerprint(),
            r#"["openai_responses","https://api.openai.com/v1","test-model"]"#
        );
    }

    #[test]
    fn responses_account_roundtrips_without_its_secret() {
        let mut account = ModelAccount::new(Provider::OpenAiResponses);
        assert_eq!(account.validate(), vec![AccountError::Model]);
        account.model = "test-model".into();
        assert!(account.is_ready());
        account.api_key = "synthetic-secret".into();
        let encoded = serde_json::to_string(&account).unwrap();
        assert!(encoded.contains("open_ai_responses"));
        assert!(!encoded.contains("synthetic-secret"));
        assert!(!format!("{account:?}").contains("synthetic-secret"));
        let decoded: ModelAccount = serde_json::from_str(&encoded).unwrap();
        assert!(decoded.api_key.is_empty());
        assert_eq!(decoded.fingerprint(), account.fingerprint());
    }
}
