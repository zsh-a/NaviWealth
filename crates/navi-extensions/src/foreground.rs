//! Observer requests contain occurrence metadata only. A foreground handler
//! may return inert owner-reviewed suggestions; it cannot query or write.

use std::collections::BTreeSet;

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};

use crate::{Manifest, PrivateOperation, io::civil};

pub const MAX_FOREGROUND_SUGGESTIONS: usize = 4;
pub const MAX_FOREGROUND_SAMPLES: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ForegroundEventKind {
    AppForeground,
    PageOpened,
    RecordConfirmed,
    ImportCommitted,
    HoldingUpdated,
    PeriodClosed,
}

/// Page category only. No account, record or package identity is disclosed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ForegroundPage {
    Today,
    Records,
    Assets,
    Review,
    Extension,
    Settings,
    Assistant,
    Detail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConfirmedRecordKind {
    Transaction,
    Meal,
    Weight,
    Event,
    Trade,
    Balance,
    Price,
    Note,
    Account,
    Budget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HoldingChange {
    Add,
    Edit,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClosedPeriod {
    Week,
    Month,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ForegroundEventPayload {
    AppForeground {},
    PageOpened {
        page: ForegroundPage,
    },
    RecordConfirmed {
        kinds: Vec<ConfirmedRecordKind>,
        count: u16,
    },
    ImportCommitted {
        count: u32,
    },
    HoldingUpdated {
        action: HoldingChange,
    },
    PeriodClosed {
        period: ClosedPeriod,
        from: String,
        to: String,
    },
}

impl ForegroundEventPayload {
    pub const fn kind(&self) -> ForegroundEventKind {
        match self {
            Self::AppForeground { .. } => ForegroundEventKind::AppForeground,
            Self::PageOpened { .. } => ForegroundEventKind::PageOpened,
            Self::RecordConfirmed { .. } => ForegroundEventKind::RecordConfirmed,
            Self::ImportCommitted { .. } => ForegroundEventKind::ImportCommitted,
            Self::HoldingUpdated { .. } => ForegroundEventKind::HoldingUpdated,
            Self::PeriodClosed { .. } => ForegroundEventKind::PeriodClosed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForegroundEvent {
    pub id: String,
    pub day: String,
    pub payload: ForegroundEventPayload,
}

impl ForegroundEvent {
    pub const fn kind(&self) -> ForegroundEventKind {
        self.payload.kind()
    }

    pub fn check(&self) -> Result<(), String> {
        if self.id.len() != 32
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("invalid foreground occurrence identity".into());
        }
        let day = event_day(&self.day).ok_or("invalid foreground occurrence day")?;
        match &self.payload {
            ForegroundEventPayload::RecordConfirmed { kinds, count } => {
                let unique = kinds.iter().copied().collect::<BTreeSet<_>>();
                if kinds.is_empty()
                    || unique.len() != kinds.len()
                    || usize::from(*count) < kinds.len()
                {
                    return Err(
                        "foreground record confirmation requires positive count and unique kinds"
                            .into(),
                    );
                }
            }
            ForegroundEventPayload::ImportCommitted { count: 0 } => {
                return Err("foreground import confirmation count must be positive".into());
            }
            ForegroundEventPayload::PeriodClosed { period, from, to } => {
                let expected = previous_period(day, *period).ok_or("invalid completed period")?;
                if event_day(from).zip(event_day(to)) != Some(expected) {
                    return Err(
                        "foreground period must be the previous completed calendar period".into(),
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn event_day(value: &str) -> Option<Date> {
    // The wire is the four-digit local civil calendar date, never a timestamp.
    (value.len() == 10).then(|| civil(value)).flatten()
}

fn previous_period(day: Date, period: ClosedPeriod) -> Option<(Date, Date)> {
    let current_start = match period {
        ClosedPeriod::Week => day
            .checked_sub(Span::new().days(i64::from(day.weekday().to_monday_zero_offset())))
            .ok()?,
        ClosedPeriod::Month => day.first_of_month(),
    };
    let to = current_start.checked_sub(Span::new().days(1)).ok()?;
    let from = match period {
        ClosedPeriod::Week => to.checked_sub(Span::new().days(6)).ok()?,
        ClosedPeriod::Month => to.first_of_month(),
    };
    Some((from, to))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForegroundSuggestion {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    /// These inert own-namespace operations are applied only after the app
    /// displays the suggestion and the owner accepts it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub operations: Vec<PrivateOperation>,
}

fn bounded_text(value: &str, empty: bool) -> bool {
    (empty || !value.trim().is_empty())
        && value.chars().count() <= 160
        && !value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

impl ForegroundSuggestion {
    pub fn check(&self, manifest: &Manifest) -> Result<(), String> {
        if self.key.is_empty()
            || self.key.len() > 120
            || self.key.chars().any(char::is_control)
            || !bounded_text(&self.title, false)
            || !bounded_text(&self.subtitle, true)
        {
            return Err("invalid foreground suggestion key or text".into());
        }
        if !self.operations.is_empty() {
            manifest
                .private_data
                .as_ref()
                .ok_or("foreground suggested operations need declared private data")?
                .check_operations(&self.operations)?;
        }
        Ok(())
    }
}

/// The handler has no view, query, command, state, or direct-storage output.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForegroundOutput {
    #[serde(default)]
    pub suggestions: Vec<ForegroundSuggestion>,
}

impl ForegroundOutput {
    pub fn check(&self, manifest: &Manifest) -> Result<(), String> {
        if self.suggestions.len() > MAX_FOREGROUND_SUGGESTIONS {
            return Err("too many foreground suggestions".into());
        }
        let mut keys = BTreeSet::new();
        for suggestion in &self.suggestions {
            suggestion.check(manifest)?;
            if !keys.insert(&suggestion.key) {
                return Err("duplicate foreground suggestion key".into());
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForegroundSample {
    pub event: ForegroundEvent,
    pub expected: ForegroundOutput,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn event(day: &str, payload: Value) -> Value {
        json!({"id":ID,"day":day,"payload":payload})
    }

    fn valid(value: Value) -> bool {
        serde_json::from_value::<ForegroundEvent>(value).is_ok_and(|event| event.check().is_ok())
    }

    #[test]
    fn occurrence_metadata_is_exact_and_never_contains_raw_record_data() {
        for payload in [
            json!({"type":"app-foreground"}),
            json!({"type":"page-opened","page":"detail"}),
            json!({"type":"record-confirmed","kinds":["transaction","meal"],"count":2}),
            json!({"type":"import-committed","count":1}),
            json!({"type":"holding-updated","action":"edit"}),
        ] {
            assert!(valid(event("2026-12-06", payload)));
        }
        for payload in [
            json!({"type":"app-foreground","api":{}}),
            json!({"type":"page-opened","page":"holding"}),
            json!({"type":"page-opened","page":"detail","id":"holding"}),
            json!({"type":"record-confirmed","kinds":[],"count":1}),
            json!({"type":"record-confirmed","kinds":["weight","weight"],"count":2}),
            json!({"type":"record-confirmed","kinds":["meal","weight"],"count":1}),
            json!({"type":"record-confirmed","kinds":["meal"],"count":0}),
            json!({"type":"record-confirmed","kinds":["draft"],"count":1}),
            json!({"type":"record-confirmed","kinds":["transaction"],"count":1,"amount":100}),
            json!({"type":"import-committed","count":0}),
            json!({"type":"import-committed","count":4294967296u64}),
            json!({"type":"import-committed","count":1,"rows":[]}),
            json!({"type":"holding-updated","action":"rename"}),
        ] {
            assert!(!valid(event("2026-12-06", payload.clone())), "{payload}");
        }
        for day in ["2026-2-01", "2026-12-32", "2026-12-06T00:00:00Z"] {
            assert!(!valid(event(day, json!({"type":"app-foreground"}))));
        }
        let mut malformed = event("2026-12-06", json!({"type":"app-foreground"}));
        malformed["id"] = json!("0123456789ABCDEF0123456789abcdef");
        assert!(!valid(malformed.clone()));
        malformed["id"] = json!("1234");
        assert!(!valid(malformed.clone()));
        malformed["id"] = json!(ID);
        malformed["raw"] = json!({"record":"private"});
        assert!(!valid(malformed));
    }

    #[test]
    fn closed_period_is_the_previous_complete_local_calendar_period() {
        let period = |day: &str, kind: &str, from: &str, to: &str| {
            valid(event(
                day,
                json!({
                    "type":"period-closed","period":kind,"from":from,"to":to
                }),
            ))
        };
        assert!(period("2026-12-06", "week", "2026-11-23", "2026-11-29"));
        assert!(period("2026-12-07", "week", "2026-11-30", "2026-12-06"));
        assert!(period("2026-12-10", "week", "2026-11-30", "2026-12-06"));
        assert!(!period("2026-12-06", "week", "2026-11-30", "2026-12-06"));
        assert!(!period("2026-12-07", "week", "2026-12-01", "2026-12-07"));
        assert!(!period("2026-12-07", "week", "2026-11-23", "2026-11-29"));
        assert!(period("2027-01-01", "month", "2026-12-01", "2026-12-31"));
        assert!(period("2024-03-01", "month", "2024-02-01", "2024-02-29"));
        assert!(!period("2024-03-01", "month", "2024-02-01", "2024-02-28"));
        assert!(!period("2026-12-07", "month", "2026-12-01", "2026-12-31"));
    }

    fn manifest(private: bool) -> Manifest {
        let mut value = json!({
            "id":"observer","name":"Observer","version":"1","api":"2","slots":[],
            "permissions":["observe-events"],"subscriptions":["record-confirmed"]
        });
        if private {
            value["private_data"] = json!({"version":1,"tables":[{
                "name":"journal","fields":[{"name":"count","type":"integer"}],"indexes":[]
            }]});
        }
        Manifest::parse(&value.to_string()).unwrap()
    }

    #[test]
    fn only_inert_suggestions_with_declared_private_operations_are_allowed() {
        let parse = |value: Value, manifest: &Manifest| {
            serde_json::from_value::<ForegroundOutput>(value)
                .is_ok_and(|out| out.check(manifest).is_ok())
        };
        let info = json!({"key":"recent","title":"Recent activity","subtitle":"Please review"});
        let mut suggestion = info.clone();
        suggestion["operations"] = json!([{"type":"insert","table":"journal","row":{
            "id":"row","values":{"count":2}
        }}]);
        assert!(parse(json!({"suggestions":[info]}), &manifest(false)));
        assert!(parse(json!({"suggestions":[suggestion]}), &manifest(true)));
        assert!(!parse(
            json!({"suggestions":[suggestion]}),
            &manifest(false)
        ));
        let mut malformed = suggestion.clone();
        malformed["operations"][0]["table"] = json!("other");
        assert!(!parse(json!({"suggestions":[malformed]}), &manifest(true)));
        let mut malformed = suggestion.clone();
        malformed["operations"][0]["row"]["values"]["count"] = json!("2");
        assert!(!parse(json!({"suggestions":[malformed]}), &manifest(true)));
        assert!(!parse(
            json!({"suggestions":[suggestion.clone(),suggestion.clone()]}),
            &manifest(true)
        ));
        let five = (0..5)
            .map(|n| json!({"key":format!("key-{n}"),"title":"Title","subtitle":""}))
            .collect::<Vec<_>>();
        assert!(!parse(json!({"suggestions":five}), &manifest(false)));
        for (field, value) in [
            ("key", json!("x".repeat(121))),
            ("key", json!("bad\nkey")),
            ("title", json!(" ")),
            ("title", json!("字".repeat(161))),
            ("subtitle", json!("x".repeat(161))),
        ] {
            let mut malformed = suggestion.clone();
            malformed[field] = value;
            assert!(!parse(json!({"suggestions":[malformed]}), &manifest(true)));
        }
        for field in ["views", "facts", "state", "storage", "effect", "command"] {
            let mut out = json!({"suggestions":[]});
            out[field] = json!({});
            assert!(!parse(out, &manifest(true)), "{field}");
        }
        let mut malformed = suggestion;
        malformed["operations"][0]["type"] = json!("propose-records");
        assert!(!parse(json!({"suggestions":[malformed]}), &manifest(true)));
    }

    #[test]
    fn event_only_packages_require_exact_permission_and_each_subscription_sample() {
        let occurrence = event("2026-12-06", json!({"type":"app-foreground"}));
        let bundle = json!({
            "format":1,"manifest":{"id":"observer","name":"Observer","version":"1","api":"2","slots":[],
                "permissions":["observe-events"],"subscriptions":["app-foreground"]},
            "script":"function handle(){return {}}",
            "contracts":[
                {"id":"foreground-event-1","type":"event","case":{"event":occurrence,"expected":{}}}
            ]
        });
        let parse = |value: &Value| crate::Package::parse(value.to_string().as_bytes());
        let package = parse(&bundle).unwrap();
        assert_eq!(
            crate::Package::parse(package.encode().unwrap().as_bytes()).unwrap(),
            package
        );
        let mut changed = bundle.clone();
        changed["manifest"]["permissions"] = json!([]);
        assert!(parse(&changed).is_err());
        let mut changed = bundle.clone();
        changed["manifest"]["subscriptions"] = json!([]);
        assert!(parse(&changed).is_err());
        let mut changed = bundle.clone();
        changed["manifest"]["subscriptions"] = json!(["app-foreground", "app-foreground"]);
        assert!(parse(&changed).is_err());
        let mut changed = bundle.clone();
        changed["manifest"]["subscriptions"] = json!(["app-foreground", "page-opened"]);
        assert!(parse(&changed).is_err());
        let mut changed = bundle.clone();
        changed["contracts"][0]["case"]["event"]["payload"] =
            json!({"type":"page-opened","page":"today"});
        assert!(parse(&changed).is_err());
        let mut changed = bundle.clone();
        changed["script"] = json!("");
        assert!(parse(&changed).is_err());
        let mut changed = bundle.clone();
        changed["contracts"] = json!(
            (0..13)
                .map(|i| {
                    let mut contract = bundle["contracts"][0].clone();
                    contract["id"] = json!(format!("event-{i}"));
                    contract
                })
                .collect::<Vec<_>>()
        );
        assert!(parse(&changed).is_err());
        let mut changed = bundle;
        changed["contracts"][0]["case"]["expected"] = json!({"storage":{}});
        assert!(parse(&changed).is_err());
    }
}
