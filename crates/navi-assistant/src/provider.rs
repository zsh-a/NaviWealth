use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rpi_ai::{
    AssistantMessageEventStream, Context, InputModality, Model, Provider as PiProvider,
    SimpleStreamOptions,
    providers::{
        anthropic::AnthropicProvider, openai_completions::OpenAiCompletionsProvider,
        openai_responses::OpenAiResponsesProvider,
    },
};
use rpi_runtime::{ModelRequest, ProviderDeclaration, ProviderRegistry, RuntimeConfig};

use sha2::{Digest, Sha256};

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
    bind(config, request_model(config, purpose)?)
}

fn request_model(config: &Config, purpose: Purpose) -> Result<Model, String> {
    if (config.provider.requires_key() && config.api_key.trim().is_empty())
        || !crate::CONTEXT_WINDOWS.contains(&config.limits.context_window)
        || config.model.trim().is_empty()
        || config.model.len() > 256
    {
        return Err("assistant_configuration".into());
    }
    let base = normalize_base(config.provider, &config.base_url)?;
    let mut model = Model::new(
        &config.model,
        &config.model,
        config.provider.api(),
        OWNER_PROVIDER,
        base,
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
    if config.provider == Provider::OpenAiResponses && config.api_key.trim().is_empty() {
        model.headers = Some(BTreeMap::from([("Authorization".into(), String::new())]));
    }
    let headers = routing_headers(config, &model.base_url)?;
    if !headers.is_empty() {
        model
            .headers
            .get_or_insert_with(BTreeMap::new)
            .extend(headers);
    }
    Ok(model)
}

pub(crate) fn routing_headers(
    config: &Config,
    base: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut headers = BTreeMap::new();
    // Match the normalized HTTPS origin and path segments, never model names
    // or gateway suffixes. Pi's session_id changes prompt caching on other
    // protocols and does not set OpenCode's routing header.
    if is_opencode_go(base) {
        let session = config
            .session
            .as_ref()
            .filter(|s| !s.id.is_empty())
            .ok_or("assistant_configuration")?;
        headers.insert("user-agent".into(), session.user_agent.into());
        // Local segment IDs contain creation times; send only a provider-scoped alias.
        let alias = Sha256::new()
            .chain_update(b"opencode-go:")
            .chain_update(session.id.as_bytes())
            .finalize();
        headers.insert("x-opencode-session".into(), URL_SAFE_NO_PAD.encode(alias));
    }
    Ok(headers)
}

pub(crate) fn http_client(config: &Config) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(std::time::Duration::from_secs(20))
        .timeout(config.limits.timeout)
        .build()
        .map_err(|_| "assistant_configuration".to_owned())
}

fn bind(config: &Config, model: Model) -> Result<(Model, Arc<dyn PiProvider>), String> {
    let api = config.provider.api();
    let key = (!config.api_key.trim().is_empty()).then_some(config.api_key.as_str());
    let base = model.base_url.clone();
    let client = http_client(config)?;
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

fn is_opencode_go(base: &str) -> bool {
    [
        "https://opencode.ai/inference/go",
        "https://opencode.ai/zen/go",
    ]
    .iter()
    .any(|root| {
        base.strip_prefix(root)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

pub(crate) fn normalize_base(provider: Provider, base: &str) -> Result<String, String> {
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

    fn account(provider: Provider, base: &str, id: &str) -> Config {
        Config {
            session: Some(crate::ClientSession {
                user_agent: "NaviWealth/1.2.3",
                id: id.into(),
            }),
            provider,
            base_url: base.into(),
            api_key: "fixture-key".into(),
            model: "fixture-model".into(),
            system_prompt: String::new(),
            limits: crate::Limits::default(),
            context_summary: None,
            earlier_context: None,
        }
    }

    #[test]
    fn go_routing_is_scoped_to_the_official_https_service() {
        let headers = |base, id| {
            request_model(
                &account(Provider::OpenAiCompatible, base, id),
                Purpose::Text,
            )
            .unwrap()
            .headers
        };
        for base in [
            "http://opencode.ai/inference/go",
            "https://opencode.ai:444/inference/go/v1",
            "https://opencode.ai.example.org/zen/go",
            "https://gateway.example/opencode.ai/inference/go",
            "https://opencode.ai/zen/v1",
            "https://opencode.ai/zen/gopher/v1",
        ] {
            assert!(headers(base, "one").is_none(), "{base}");
        }
        let legacy = headers("https://opencode.ai/zen/go/v1/", "one").unwrap();
        let current = "https://OPENCODE.AI:443/inference/go";
        assert_eq!(legacy, headers(current, "one").unwrap());
        assert_ne!(
            legacy["x-opencode-session"],
            headers(current, "two").unwrap()["x-opencode-session"]
        );
        let mut keyless = account(Provider::OpenAiResponses, current, "one");
        keyless.api_key.clear();
        let merged = request_model(&keyless, Purpose::Single)
            .unwrap()
            .headers
            .unwrap();
        assert_eq!(merged["Authorization"], "");
        assert_eq!(merged["x-opencode-session"], legacy["x-opencode-session"]);
    }

    #[tokio::test]
    async fn go_routing_reaches_every_wire_protocol_without_exporting_the_local_id() {
        use rpi_ai::types::UserMessage;
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let mut previous = None;
        for provider in Provider::ALL {
            let cfg = account(
                provider,
                "https://opencode.ai/inference/go/v1",
                "assistant-local-123",
            );
            let mut model = request_model(&cfg, Purpose::Multimodal).unwrap();
            // Resolve the real gateway metadata, then send only to this loopback socket.
            let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            model.base_url = format!("http://{}", server.local_addr().unwrap());
            let (model, transport) = bind(&cfg, model).unwrap();
            let options = SimpleStreamOptions {
                max_retries: Some(0),
                ..Default::default()
            };
            let context = Context::new(vec![UserMessage::new("hello", 0).into()]);
            let _stream = transport.stream_simple(&model, &context, &options).await;
            let headers = tokio::time::timeout(std::time::Duration::from_secs(5), async {
                let (socket, _) = server.accept().await.unwrap();
                let mut reader = BufReader::new(socket);
                let mut fields = Vec::new();
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).await.unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    fields.push(line.trim().to_owned());
                }
                reader
                    .get_mut()
                    .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
                    .await
                    .unwrap();
                fields
            })
            .await
            .unwrap();
            let values = |key: &str| {
                headers
                    .iter()
                    .filter_map(|s| s.split_once(": "))
                    .filter(|(k, _)| k.eq_ignore_ascii_case(key))
                    .map(|(_, v)| v)
                    .collect::<Vec<_>>()
            };
            assert_eq!(values("user-agent"), ["NaviWealth/1.2.3"]);
            let ids = values("x-opencode-session");
            assert_eq!(ids.len(), 1);
            assert_eq!(ids[0].len(), 43);
            assert!(!headers.iter().any(|h| h.contains("assistant-local-123")));
            assert_eq!(previous.get_or_insert_with(|| ids[0].to_owned()), ids[0]);
        }
    }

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
