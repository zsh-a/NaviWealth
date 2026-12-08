//! Owner-authorized external integration contracts. The host owns request
//! transport, credential injection, task leases and observation persistence.

use std::collections::HashSet;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{WearableDayInput, io::civil, valid_extension_id};

pub const MAX_INTEGRATION_STATE_BYTES: usize = 32 * 1024;
pub const MAX_INTEGRATION_INPUT_BYTES: usize = 4 * 1024;
pub const MAX_INTEGRATION_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_INTEGRATION_OBSERVATIONS: usize = 31;
pub const MAX_INTEGRATION_HISTORY_DAYS: i32 = 366;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationCredential {
    pub label: String,
    pub placeholder: String,
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationSpec {
    pub origins: Vec<String>,
    pub credential: IntegrationCredential,
    pub foreground: bool,
    pub tasks: Vec<String>,
    pub health_observations: bool,
}

fn display_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

// Require canonical, ASCII HTTPS origins. There is no wildcard, user-info,
// escaped authority, ambiguous port, implicit host or path-prefix grant.
fn canonical_origin(value: &str) -> bool {
    let Some(authority) = value.strip_prefix("https://") else {
        return false;
    };
    if authority.is_empty() || authority.len() > 253 || !authority.is_ascii() {
        return false;
    }
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };
    if let Some(port) = port
        && port
            .parse::<u16>()
            .ok()
            .is_none_or(|n| n == 0 || n.to_string() != port)
    {
        return false;
    }
    // DNS names only, with at least one alphabetic character in the final
    // label: reject numeric/non-canonical IP spelling and origin ambiguity.
    host.rsplit('.')
        .next()
        .is_some_and(|label| label.as_bytes().first().is_some_and(u8::is_ascii_lowercase))
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

impl IntegrationSpec {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=8).contains(&self.origins.len())
            || self.origins.iter().any(|origin| !canonical_origin(origin))
            || self.origins.iter().collect::<HashSet<_>>().len() != self.origins.len()
        {
            return Err("integration requires 1–8 unique canonical HTTPS origins".into());
        }
        if !display_text(&self.credential.label, 80)
            || !display_text(&self.credential.placeholder, 100)
            || !display_text(&self.credential.hint, 240)
        {
            return Err("invalid integration credential description".into());
        }
        if self.tasks.len() > 8
            || self.tasks.iter().collect::<HashSet<_>>().len() != self.tasks.len()
            || self.tasks.iter().any(|task| {
                !valid_extension_id(task) || matches!(task.as_str(), "connect" | "foreground")
            })
        {
            return Err("integration requires at most eight unique explicit task ids".into());
        }
        Ok(())
    }

    /// Explicit commands cannot invoke the host-only connect/foreground tasks.
    pub fn allows_task(&self, task: &str) -> bool {
        self.tasks.iter().any(|declared| declared == task)
    }

    pub fn allows_url(&self, url: &str) -> bool {
        if url.len() > 4096
            || !url
                .bytes()
                .all(|b| b.is_ascii_graphic() && b != b'\\' && b != b'#')
        {
            return false;
        }
        let Some(rest) = url.strip_prefix("https://") else {
            return false;
        };
        let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
        let origin = &url[.."https://".len() + authority_end];
        canonical_origin(origin) && self.origins.iter().any(|allowed| allowed == origin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum IntegrationMethod {
    Get,
    Post,
}

impl IntegrationMethod {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }
}

/// The textual representation an integration requests from its service.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IntegrationAccept {
    #[default]
    Any,
    Json,
    Text,
}

impl IntegrationAccept {
    pub const fn as_header(self) -> &'static str {
        match self {
            Self::Any => "*/*",
            Self::Json => "application/json",
            Self::Text => "text/plain",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum IntegrationAuth {
    Credential { prefix: String },
    Bearer { token: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationRequest {
    pub method: IntegrationMethod,
    pub url: String,
    #[serde(default)]
    pub accept: IntegrationAccept,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<IntegrationAuth>,
}

impl IntegrationRequest {
    pub fn check(&self, spec: &IntegrationSpec) -> Result<(), String> {
        if !spec.allows_url(&self.url) {
            return Err("integration request is outside declared HTTPS origins".into());
        }
        if self.auth.as_ref().is_some_and(|auth| match auth {
            IntegrationAuth::Credential { prefix } => {
                prefix.len() > 64 || !prefix.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
            }
            IntegrationAuth::Bearer { token } => {
                token.is_empty()
                    || token.len() > 8192
                    || !token.bytes().all(|b| b.is_ascii_graphic())
            }
        }) {
            return Err("invalid integration authorization".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationResponse {
    pub status: u16,
    pub body: String,
}

pub(crate) fn check_input(value: &Value) -> Result<(), String> {
    bounded_object(value, MAX_INTEGRATION_INPUT_BYTES, "integration task input")
}

fn bounded_object(value: &Value, max: usize, name: &str) -> Result<(), String> {
    if !value.is_object() || !serde_json::to_vec(value).is_ok_and(|bytes| bytes.len() <= max) {
        return Err(format!("{name} must be a bounded JSON object"));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationTaskInput {
    pub ticket: String,
    pub task: String,
    pub input: Value,
    pub today: String,
    pub now_ms: i64,
    pub state: Value,
    pub connected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationProgress {
    pub completed: usize,
    pub total: usize,
}
impl IntegrationProgress {
    pub fn check(&self) -> Result<(), String> {
        if self.total == 0 || self.total > 10_000 || self.completed > self.total {
            return Err("invalid integration progress".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationCoverage {
    pub from: String,
    pub to: String,
}

fn in_history(day: Date, today: Date) -> bool {
    day <= today && (today - day).get_days() < MAX_INTEGRATION_HISTORY_DAYS
}

impl IntegrationCoverage {
    fn dates(&self, today: Date) -> Result<(Date, Date), String> {
        let first = civil(&self.from).ok_or("invalid integration coverage start")?;
        let last = civil(&self.to).ok_or("invalid integration coverage end")?;
        if first > last
            || !in_history(first, today)
            || !in_history(last, today)
            || (last - first).get_days() >= MAX_INTEGRATION_OBSERVATIONS as i32
        {
            return Err("integration coverage exceeds authorized history or 31 days".into());
        }
        Ok((first, last))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observations: Option<Vec<WearableDayInput>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<IntegrationProgress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage: Option<IntegrationCoverage>,
}

impl IntegrationPatch {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let today = civil(today).ok_or("invalid integration reference day")?;
        if let Some(state) = &self.state {
            bounded_object(state, MAX_INTEGRATION_STATE_BYTES, "integration state")?;
        }
        if let Some(progress) = self.progress {
            progress.check()?;
        }
        let coverage = self
            .coverage
            .as_ref()
            .map(|coverage| coverage.dates(today))
            .transpose()?;
        if let Some(rows) = &self.observations {
            let mut days = HashSet::new();
            if rows.len() > MAX_INTEGRATION_OBSERVATIONS
                || rows.iter().any(|row| {
                    !row.valid_fields()
                        || !row.measured()
                        || !days.insert(row.day.as_str())
                        || civil(&row.day).is_none_or(|day| {
                            !in_history(day, today)
                                || coverage.is_some_and(|(from, to)| day < from || day > to)
                        })
                })
            {
                return Err("integration observations must be unique measured days in the authorized history".into());
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationTaskResult {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl IntegrationTaskResult {
    pub fn check(&self) -> Result<(), String> {
        if self
            .message
            .as_ref()
            .is_some_and(|text| !display_text(text, 240))
        {
            return Err("invalid integration result message".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationStatus {
    pub connected: bool,
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub state: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<IntegrationProgress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_success_ms: Option<i64>,
}
impl Default for IntegrationStatus {
    fn default() -> Self {
        Self {
            connected: false,
            running: false,
            error: None,
            state: json!({}),
            progress: None,
            last_success_ms: None,
        }
    }
}
impl IntegrationStatus {
    pub fn check(&self) -> Result<(), String> {
        bounded_object(
            &self.state,
            MAX_INTEGRATION_STATE_BYTES,
            "integration state",
        )?;
        if self
            .error
            .as_ref()
            .is_some_and(|text| !display_text(text, 240))
        {
            return Err("invalid integration status message".into());
        }
        if let Some(progress) = self.progress {
            progress.check()?;
        }
        if self
            .last_success_ms
            .is_some_and(|value| value < 0 || jiff::Timestamp::from_millisecond(value).is_err())
        {
            return Err("invalid integration last success time".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> IntegrationSpec {
        IntegrationSpec {
            origins: vec!["https://service.example".into()],
            credential: IntegrationCredential {
                label: "Key".into(),
                placeholder: "Your key".into(),
                hint: "Owner-approved API connection".into(),
            },
            foreground: true,
            tasks: vec!["sync".into()],
            health_observations: true,
        }
    }

    #[test]
    fn integration_request_requires_declared_exact_https_origin() {
        let spec = spec();
        spec.check().unwrap();
        let request = |url: &str| IntegrationRequest {
            url: url.into(),
            method: IntegrationMethod::Post,
            accept: IntegrationAccept::Any,
            auth: Some(IntegrationAuth::Credential {
                prefix: "ApiKey ".into(),
            }),
        };
        assert!(
            request("https://service.example/api?from=2026-12-01")
                .check(&spec)
                .is_ok()
        );
        for url in [
            "http://service.example",
            "https://other.example",
            "https://service.example:443/api",
            "https://service.example/api space",
            "https://service.example/api#fragment",
            "https://service.example.evil.example/api",
            "https://service.example@other.example/api",
        ] {
            assert!(request(url).check(&spec).is_err(), "{url}");
        }
        let mut invalid = spec.clone();
        invalid.origins = vec!["https://service.example/".into()];
        assert!(invalid.check().is_err());
        invalid.origins = vec!["https://*.example".into()];
        assert!(invalid.check().is_err());
        invalid.origins = spec.origins.clone();
        invalid.tasks = vec!["foreground".into()];
        assert!(invalid.check().is_err());
        assert!(spec.allows_task("sync"));
        assert!(!spec.allows_task("connect"));
        assert!(!spec.allows_task("foreground"));
    }

    #[test]
    fn integration_accept_is_closed_and_defaults_to_any_representation() {
        let request = |accept: Option<&str>| {
            let mut wire = json!({"method":"POST", "url":"https://service.example/token"});
            if let Some(accept) = accept {
                wire["accept"] = json!(accept);
            }
            serde_json::from_value::<IntegrationRequest>(wire)
        };
        assert_eq!(request(None).unwrap().accept.as_header(), "*/*");
        for (accept, header) in [
            ("any", "*/*"),
            ("json", "application/json"),
            ("text", "text/plain"),
        ] {
            let request = request(Some(accept)).unwrap();
            assert_eq!(request.accept.as_header(), header);
            assert!(request.check(&spec()).is_ok());
        }
        assert!(request(Some("application/json\r\nAuthorization: injected")).is_err());
    }

    #[test]
    fn integration_patch_bounds_observations_coverage_and_state() {
        let today = "2026-12-08";
        let row = WearableDayInput {
            day: today.into(),
            steps: Some(1223),
            ..Default::default()
        };
        let patch = IntegrationPatch {
            observations: Some(vec![row.clone()]),
            coverage: Some(IntegrationCoverage {
                from: "2026-12-01".into(),
                to: today.into(),
            }),
            state: Some(json!({"coverage": ["2026-12-01", today]})),
            progress: Some(IntegrationProgress {
                completed: 1,
                total: 1,
            }),
        };
        assert!(patch.check(today).is_ok());
        let mut invalid = patch.clone();
        invalid.observations = Some(vec![row.clone(), row.clone()]);
        assert!(invalid.check(today).is_err());
        invalid.observations = Some(vec![WearableDayInput {
            day: "2026-12-09".into(),
            ..row.clone()
        }]);
        assert!(invalid.check(today).is_err());
        invalid.observations = Some(vec![WearableDayInput {
            day: "2026-11-30".into(),
            ..row.clone()
        }]);
        assert!(invalid.check(today).is_err());
        invalid.observations = Some(vec![WearableDayInput {
            steps: Some(1_000_001),
            ..row
        }]);
        assert!(invalid.check(today).is_err());
        invalid = patch.clone();
        invalid.coverage.as_mut().unwrap().from = "2026-10-01".into();
        assert!(invalid.check(today).is_err());
        invalid = patch.clone();
        invalid.state = Some(json!({"data": "x".repeat(MAX_INTEGRATION_STATE_BYTES)}));
        assert!(invalid.check(today).is_err());
        invalid = patch;
        invalid.progress = Some(IntegrationProgress {
            completed: 2,
            total: 1,
        });
        assert!(invalid.check(today).is_err());
    }
}
