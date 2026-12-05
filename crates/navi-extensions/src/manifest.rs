//! The extension manifest: identity, the host API version it targets, the slots it contributes
//! to, the inputs it needs and the permissions those inputs require.

use serde::{Deserialize, Serialize};

use crate::view::Slot;

/// The host API version this crate implements.
pub const API_VERSION: &str = "1";

/// A capability the owner grants per extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    /// Read transactions (date-bounded, read-only snapshot).
    ReadFinance,
    /// Publish facts the Review reading may cite.
    PublishFacts,
}

/// Inputs an extension asks the host to prepare for each run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputSpec {
    /// Days of transactions before today (needs [`Permission::ReadFinance`]).
    #[serde(default)]
    pub transactions_days: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: String,
    pub slots: Vec<Slot>,
    #[serde(default)]
    pub inputs: InputSpec,
    #[serde(default)]
    pub permissions: Vec<Permission>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    #[error("manifest is not valid: {0}")]
    Invalid(String),
    #[error("extension targets host API {found}; this app implements {API_VERSION}")]
    Incompatible { found: String },
}

impl Manifest {
    /// Parses and validates a manifest.
    pub fn parse(json: &str) -> Result<Self, ManifestError> {
        let m: Manifest =
            serde_json::from_str(json).map_err(|e| ManifestError::Invalid(e.to_string()))?;
        if m.api != API_VERSION {
            return Err(ManifestError::Incompatible { found: m.api });
        }
        let id_ok = !m.id.is_empty()
            && m.id.len() <= 40
            && m.id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            return Err(ManifestError::Invalid(
                "id must be 1–40 of a–z, 0–9 and '-'".into(),
            ));
        }
        if m.name.trim().is_empty() || m.name.chars().count() > 40 {
            return Err(ManifestError::Invalid(
                "name must be 1–40 characters".into(),
            ));
        }
        if m.slots.is_empty() {
            return Err(ManifestError::Invalid(
                "an extension contributes to at least one slot".into(),
            ));
        }
        if let Some(days) = m.inputs.transactions_days {
            if days == 0 || days > 366 {
                return Err(ManifestError::Invalid(
                    "transactions_days must be 1–366".into(),
                ));
            }
            if !m.permissions.contains(&Permission::ReadFinance) {
                return Err(ManifestError::Invalid(
                    "transactions need the read-finance permission".into(),
                ));
            }
        }
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = r#"{"id":"subs","name":"订阅追踪","version":"1.0.0","api":"1","slots":["today-cards"],
        "inputs":{"transactions_days":90},"permissions":["read-finance","publish-facts"]}"#;

    #[test]
    fn parses_a_valid_manifest() {
        let m = Manifest::parse(OK).unwrap();
        assert_eq!(m.slots, vec![Slot::TodayCards]);
        assert_eq!(m.inputs.transactions_days, Some(90));
    }

    #[test]
    fn rejects_other_api_versions_unknown_fields_and_missing_permissions() {
        assert!(matches!(
            Manifest::parse(&OK.replace(r#""api":"1""#, r#""api":"2""#)),
            Err(ManifestError::Incompatible { .. })
        ));
        assert!(Manifest::parse(&OK.replace(r#""slots""#, r#""shell":true,"slots""#)).is_err());
        assert!(Manifest::parse(&OK.replace(r#""read-finance","#, "")).is_err());
        assert!(Manifest::parse(&OK.replace(r#""id":"subs""#, r#""id":"../etc""#)).is_err());
        assert!(
            Manifest::parse(&OK.replace(r#""slots":["today-cards"]"#, r#""slots":[]"#)).is_err()
        );
    }
}
