//! Only the owner selects the endpoint and wire format. Tools supply one query.
use super::{Url, Value, json};
use reqwest::{
    Method, Request,
    header::{self, HeaderName, HeaderValue},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Provider {
    #[default]
    Brave,
    Tavily,
    Exa,
    SearXNG,
    Custom,
}

impl Provider {
    pub const ALL: [Self; 5] = [
        Self::Brave,
        Self::Tavily,
        Self::Exa,
        Self::SearXNG,
        Self::Custom,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Brave => "Brave",
            Self::Tavily => "Tavily",
            Self::Exa => "Exa",
            Self::SearXNG => "SearXNG",
            Self::Custom => crate::i18n::catalog::copy("Custom", "自定义"),
        }
    }
    pub fn needs_endpoint(self) -> bool {
        matches!(self, Self::Custom | Self::SearXNG)
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Config {
    pub provider: Provider,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub endpoint: String,
    pub key: String,
    #[serde(default, skip_serializing_if = "Mapping::is_default")]
    pub custom: Mapping,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mapping {
    pub post: bool,
    pub query: String,
    pub params: String,
    pub header: String,
    pub results: String,
    pub url: String,
    pub title: String,
    pub snippet: String,
}
impl Mapping {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }
}
impl Default for Mapping {
    fn default() -> Self {
        Self {
            post: false,
            query: "q".into(),
            params: String::new(),
            header: "Authorization".into(),
            results: "results".into(),
            url: "url".into(),
            title: "title".into(),
            snippet: "snippet".into(),
        }
    }
}

impl Config {
    pub fn endpoint(&self) -> &str {
        match self.provider {
            Provider::Brave => "https://api.search.brave.com/res/v1/web/search",
            Provider::Tavily => "https://api.tavily.com/search",
            Provider::Exa => "https://api.exa.ai/search",
            Provider::Custom | Provider::SearXNG => &self.endpoint,
        }
    }

    pub fn configured(&self) -> bool {
        if self.provider.needs_endpoint() {
            !self.endpoint.is_empty()
        } else {
            !self.key.is_empty()
        }
    }

    pub fn label(&self) -> String {
        if self.provider.needs_endpoint()
            && let Ok(url) = Url::parse(self.endpoint())
        {
            return url.host_str().unwrap_or_default().to_owned();
        }
        self.provider.name().into()
    }

    pub fn request(&self, query: &str) -> Result<Request, String> {
        if !self.configured() {
            return Err("search_not_configured".into());
        }
        if query.trim().is_empty() || query.chars().count() > 500 {
            return Err("invalid_search_query".into());
        }
        let mut url = Url::parse(self.endpoint()).map_err(|_| "invalid_search_url")?;
        if url.scheme() != "https"
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || self.endpoint().len() > 4096
            || self.endpoint().contains(char::is_whitespace)
        {
            return Err("invalid_search_url".into());
        }
        let (auth, body) = match self.provider {
            Provider::Brave => {
                url.query_pairs_mut()
                    .append_pair("q", query)
                    .append_pair("count", "5");
                ("X-Subscription-Token", None)
            }
            Provider::SearXNG => {
                url.query_pairs_mut()
                    .append_pair("q", query)
                    .append_pair("format", "json");
                ("Authorization", None)
            }
            Provider::Tavily => (
                "Authorization",
                Some(json!({"query":query,"max_results":5})),
            ),
            Provider::Exa => (
                "x-api-key",
                Some(
                    json!({"query":query,"numResults":5,"contents":{"text":{"maxCharacters":1800}}}),
                ),
            ),
            Provider::Custom => {
                let m = &self.custom;
                if m.query.is_empty() || m.url.is_empty() {
                    return Err("invalid_search_mapping".into());
                }
                let mut params = if m.params.is_empty() {
                    serde_json::Map::new()
                } else {
                    serde_json::from_str::<serde_json::Map<String, Value>>(&m.params)
                        .map_err(|_| "invalid_search_params")?
                };
                params.insert(m.query.clone(), Value::String(query.into()));
                let body = if m.post {
                    Some(Value::Object(params))
                } else {
                    for (name, value) in params {
                        if value.is_array() || value.is_object() || value.is_null() {
                            return Err("invalid_search_params".into());
                        }
                        let text = match value {
                            Value::String(s) => s,
                            v => v.to_string(),
                        };
                        url.query_pairs_mut().append_pair(&name, &text);
                    }
                    None
                };
                (m.header.as_str(), body)
            }
        };
        let mut request = Request::new(
            if body.is_some() {
                Method::POST
            } else {
                Method::GET
            },
            url,
        );
        request
            .headers_mut()
            .insert(header::ACCEPT, HeaderValue::from_static("application/json"));
        if let Some(body) = body {
            request.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            *request.body_mut() = Some(body.to_string().into());
        }
        if !self.key.is_empty() {
            let name =
                HeaderName::from_bytes(auth.as_bytes()).map_err(|_| "invalid_search_header")?;
            if matches!(
                name.as_str(),
                "host"
                    | "connection"
                    | "transfer-encoding"
                    | "content-length"
                    | "content-type"
                    | "accept"
                    | "upgrade"
                    | "proxy-authorization"
                    | "cookie"
                    | "te"
                    | "trailer"
            ) {
                return Err("invalid_search_header".into());
            }
            if self.key.len() > 4096 || self.key.chars().any(char::is_control) {
                return Err("invalid_search_key".into());
            }
            let value = if name == header::AUTHORIZATION {
                format!("Bearer {}", self.key)
            } else {
                self.key.clone()
            };
            let mut value = HeaderValue::from_str(&value).map_err(|_| "invalid_search_key")?;
            value.set_sensitive(true);
            request.headers_mut().insert(name, value);
        }
        Ok(request)
    }

    pub(super) fn entries<'a>(&self, data: &'a Value) -> Result<Vec<Hit<'a>>, String> {
        let (results, url, title, snippet) = match self.provider {
            Provider::Brave if data.is_object() && data.get("web").is_none() => return Ok(vec![]),
            Provider::Brave => ("web.results", "url", "title", "description"),
            Provider::Tavily | Provider::SearXNG => ("results", "url", "title", "content"),
            Provider::Exa => ("results", "url", "title", "text"),
            Provider::Custom => {
                let m = &self.custom;
                (
                    m.results.as_str(),
                    m.url.as_str(),
                    m.title.as_str(),
                    m.snippet.as_str(),
                )
            }
        };
        let entries = path(data, results)
            .and_then(Value::as_array)
            .ok_or("invalid_search_response")?;
        Ok(entries
            .iter()
            .map(|entry| {
                let field = |name| path(entry, name).and_then(Value::as_str);
                Hit {
                    url: field(url),
                    title: field(title),
                    snippet: field(snippet),
                }
            })
            .collect())
    }
}

pub(super) struct Hit<'a> {
    pub url: Option<&'a str>,
    pub title: Option<&'a str>,
    pub snippet: Option<&'a str>,
}

fn path<'a>(mut value: &'a Value, path: &str) -> Option<&'a Value> {
    if !path.is_empty() {
        for key in path.split('.') {
            value = value.get(key)?;
        }
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_send_the_expected_query_and_normalize_snippets() {
        for (provider, header, token, field) in [
            (
                Provider::Tavily,
                "authorization",
                "Bearer synthetic",
                "content",
            ),
            (Provider::Exa, "x-api-key", "synthetic", "text"),
        ] {
            let config = Config {
                provider,
                key: "synthetic".into(),
                ..Default::default()
            };
            let request = config.request("a & b").unwrap();
            assert_eq!(request.method(), Method::POST);
            assert_eq!(request.headers()[header], token);
            assert_eq!(request.url().as_str(), config.endpoint());
            let body: Value =
                serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
            assert_eq!(body["query"], "a & b");
            let data = json!({"results":[{"url":"https://example.org",field:"excerpt"}]});
            assert_eq!(config.entries(&data).unwrap()[0].snippet, Some("excerpt"));
        }
        let config = Config {
            provider: Provider::SearXNG,
            endpoint: "https://example.org/search".into(),
            ..Default::default()
        };
        let request = config.request("a & b").unwrap();
        assert_eq!(request.url().query(), Some("q=a+%26+b&format=json"));
        assert!(!request.headers().contains_key("authorization"));
    }

    #[test]
    fn custom_mapping_limits_tool_input_to_one_field() {
        let mut config = Config {
            provider: Provider::Custom,
            endpoint: "https://example.org/api".into(),
            key: "fixture".into(),
            custom: Mapping {
                query: "term".into(),
                params: r#"{"limit":3}"#.into(),
                header: "X-Token".into(),
                results: "data.items".into(),
                url: "source.link".into(),
                title: "name".into(),
                snippet: "abstract".into(),
                ..Default::default()
            },
        };
        let request = config.request("tea&limit=90").unwrap();
        assert_eq!(request.url().query_pairs().count(), 2);
        assert_eq!(request.headers()["x-token"], "fixture");
        let data = json!({"data":{"items":[{"source":{"link":"https://example.org"},"name":"Tea","abstract":"Notes"}]}});
        let hits = config.entries(&data).unwrap();
        assert_eq!(hits[0].url, Some("https://example.org"));
        assert_eq!(hits[0].title, Some("Tea"));
        assert_eq!(hits[0].snippet, Some("Notes"));
        config.custom.post = true;
        let request = config.request("tea&limit=90").unwrap();
        let body: Value =
            serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body, json!({"limit":3,"term":"tea&limit=90"}));
        config.custom.header = "Host".into();
        assert!(config.request("test").is_err());
        config.key.clear();
        for url in [
            "http://example.org",
            "https://key@example.org",
            "https://example.org?q=secret",
        ] {
            config.endpoint = url.into();
            assert!(config.request("test").is_err());
        }
    }
}
