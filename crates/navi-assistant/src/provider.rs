use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;
use rpi_ai::{
    AssistantMessageEventStream, Context, InputModality, Model, Provider as PiProvider,
    SimpleStreamOptions,
    providers::{
        anthropic::AnthropicProvider, openai_completions::OpenAiCompletionsProvider,
        openai_responses::OpenAiResponsesProvider,
    },
};
use rpi_runtime::{ModelRequest, ProviderDeclaration, ProviderRegistry, RuntimeConfig};

use crate::{Config, Provider};

const OWNER_PROVIDER: &str = "navi-owned";

/// Runtime bindings are immutable: the request's modalities and compatibility
/// must be declared before resolution, not mutated on the public descriptor.
#[derive(Clone, Copy)]
pub(crate) enum Purpose {
    Text,
    Multimodal,
    Single,
}

pub(crate) fn build(
    config: &Config,
    purpose: Purpose,
) -> Result<(Model, Arc<dyn PiProvider>), String> {
    if (config.provider.requires_key() && config.api_key.trim().is_empty())
        || !crate::CONTEXT_WINDOWS.contains(&config.limits.context_window)
        || config.model.trim().is_empty()
        || config.model.len() > 256
    {
        return Err("assistant_configuration".into());
    }
    let base = normalize_base(config.provider, &config.base_url)?;
    let api = config.provider.api();
    let key = (!config.api_key.trim().is_empty()).then_some(config.api_key.as_str());
    let mut model = Model::new(
        &config.model,
        &config.model,
        api.clone(),
        OWNER_PROVIDER,
        base.clone(),
    );
    model.context_window = config.limits.context_window;
    model.max_tokens = config.limits.output_tokens.clamp(256, 16_384);
    if matches!(purpose, Purpose::Multimodal) {
        model.input.push(InputModality::Image);
    }
    if config.provider == Provider::Anthropic && matches!(purpose, Purpose::Single) {
        model.compat = Some(rpi_ai::model::StreamingProtocolCompat::AnthropicMessages(
            rpi_ai::model::AnthropicMessagesCompat {
                supports_strict_tools: Some(true),
                ..Default::default()
            },
        ));
    }
    // Responses v0.29 requires a header name even for anonymous servers.
    if config.provider == Provider::OpenAiResponses && key.is_none() {
        model.headers = Some(BTreeMap::from([("Authorization".into(), String::new())]));
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(std::time::Duration::from_secs(20))
        .timeout(config.limits.timeout)
        .build()
        .map_err(|_| "assistant_configuration")?;
    // Pi owns model and credential resolution. The host registers the HTTP
    // transport because its consent contract forbids redirects and ambient
    // proxy/environment credentials. The bound runtime supplies credentials.
    let transport: Arc<dyn PiProvider> = match config.provider {
        Provider::Anthropic => Arc::new(AnthropicProvider::with_models_without_env_api_key(
            None,
            client,
            Vec::new(),
        )),
        Provider::OpenAiCompatible if key.is_none() => Arc::new(
            OpenAiCompletionsProvider::with_models_without_auth(OWNER_PROVIDER, client, Vec::new()),
        ),
        Provider::OpenAiCompatible => {
            Arc::new(OpenAiCompletionsProvider::with_models_without_env_api_key(
                OWNER_PROVIDER,
                None,
                client,
                Vec::new(),
            ))
        }
        Provider::OpenAiResponses => {
            Arc::new(OpenAiResponsesProvider::with_models_without_env_api_key(
                OWNER_PROVIDER,
                None,
                client,
                Vec::new(),
            ))
        }
    };
    let mut registry = ProviderRegistry::default();
    registry.declare(ProviderDeclaration {
        id: OWNER_PROVIDER.into(),
        models: vec![model],
        api_key_env: None,
        requires_auth: key.is_some() || config.provider.requires_key(),
    });
    registry.register(Arc::new(OwnerTransport(transport)), api.clone());
    let resolved = RuntimeConfig::default()
        .resolve(
            &ModelRequest {
                provider: Some(OWNER_PROVIDER),
                api: Some(api),
                model: Some(&config.model),
                thinking: Some(rpi_ai::ThinkingLevel::Off),
                api_key: key,
                base_url: None,
            },
            &registry,
            &BTreeMap::<String, String>::new(),
        )
        .map_err(|_| "assistant_configuration")?;
    // The selected model must be exactly the owner-authorized destination;
    // catalog fallback or pattern expansion may never silently switch it.
    if resolved.model.id != config.model || resolved.model.base_url != base {
        return Err("assistant_configuration".into());
    }
    Ok((resolved.model, resolved.provider))
}

/// A single stable provider namespace for the owner account, independent of
/// the concrete wire adapter's built-in provider name.
struct OwnerTransport(Arc<dyn PiProvider>);

#[async_trait]
impl PiProvider for OwnerTransport {
    fn id(&self) -> &str {
        OWNER_PROVIDER
    }
    fn models(&self) -> &[Model] {
        self.0.models()
    }
    async fn stream_simple(
        &self,
        model: &Model,
        context: &Context,
        options: &SimpleStreamOptions,
    ) -> AssistantMessageEventStream {
        self.0.stream_simple(model, context, options).await
    }
}

fn normalize_base(provider: Provider, base: &str) -> Result<String, String> {
    let url = url::Url::parse(base.trim()).map_err(|_| "assistant_configuration")?;
    // The host owns endpoint consent, including explicit HTTP on the owner's
    // LAN. This is not a model-selected web-fetch URL. Never downgrade HTTPS.
    if !matches!(url.scheme(), "https" | "http")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("assistant_configuration".into());
    }
    let base = url.as_str().trim_end_matches('/');
    // pi-rust's Anthropic adapter appends /v1/messages itself; the two OpenAI
    // adapters accept both a root and a /v1 prefix.
    Ok(if provider == Provider::Anthropic {
        base.strip_suffix("/v1").unwrap_or(base)
    } else {
        base
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_profile_prefixes_and_credential_boundaries() {
        assert_eq!(
            normalize_base(Provider::Anthropic, "https://example.com/proxy/v1/").unwrap(),
            "https://example.com/proxy"
        );
        for provider in [Provider::OpenAiCompatible, Provider::OpenAiResponses] {
            assert_eq!(
                normalize_base(provider, "https://example.com/proxy/v1/").unwrap(),
                "https://example.com/proxy/v1"
            );
        }
        for bad in [
            "https://secret@example.com/v1",
            "https://example.com/v1?key=secret",
            "file:///tmp/model",
        ] {
            assert!(normalize_base(Provider::Anthropic, bad).is_err());
        }
        assert!(normalize_base(Provider::OpenAiCompatible, "http://127.0.0.1:1234/v1").is_ok());
        assert!(normalize_base(Provider::OpenAiCompatible, "http://192.168.1.2:1234/v1").is_ok());
    }
}
