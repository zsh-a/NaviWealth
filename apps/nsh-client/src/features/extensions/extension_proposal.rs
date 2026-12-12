//! An assistant-generated package is an inert proposal, never an installation.
//! Only metadata and code are reviewed; no module executes before consent.

use navi_extensions::Package;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionDraft {
    pub summary: String,
    pub package: Package,
}

impl ExtensionDraft {
    pub fn check(&self) -> Result<(), String> {
        if self.summary.trim().is_empty()
            || self.summary.chars().count() > 400
            || self.summary.chars().any(|c| c.is_control() && c != '\n')
        {
            return Err("invalid_extension_summary".into());
        }
        self.package
            .encode()
            .map_err(|_| "invalid_extension_package")?;
        Ok(())
    }
}

/// A historical conversation receipt names the exact confirmed revision. It
/// is independent of the extension's current installation/enable state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionReceipt {
    pub id: String,
    pub name: String,
    pub version: String,
}

impl ExtensionReceipt {
    pub fn check(&self) -> bool {
        navi_extensions::valid_extension_id(&self.id)
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 40
            && !self.name.chars().any(char::is_control)
            && !self.version.is_empty()
            && self.version.len() <= 40
            && self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persisted_native_proposal_is_reviewed_metadata_not_executed_code() {
        let package = Package::parse(include_bytes!(
            "../../../../../crates/navi-extensions/examples/ccb-import.nshpkg"
        ))
        .unwrap();
        let mut draft = ExtensionDraft {
            summary: "Parse statements".into(),
            package,
        };
        draft.check().unwrap();
        let encoded = serde_json::to_string(&draft).unwrap();
        assert_eq!(
            serde_json::from_str::<ExtensionDraft>(&encoded).unwrap(),
            draft
        );
        draft.package.script.push_str("\n// changed after signing");
        assert_eq!(draft.check(), Err("invalid_extension_package".into()));
    }
}
