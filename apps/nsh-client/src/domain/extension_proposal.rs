//! An assistant-generated package is an inert proposal, never an installation.
//! Its preview is produced by the host on package-owned sample input only.

use navi_extensions::{Package, SlotView};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionDraft {
    pub summary: String,
    pub package: Package,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<SlotView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion_preview: Option<navi_extensions::Suggestion>,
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
        // Native package consent is metadata-only. It is not an equivalent
        // substitute for the sample-checked AI authoring contract.
        if self.package.is_native_module() {
            return Err("extension_sample_required".into());
        }
        // An AI-drafted scripted contribution must demonstrate its contract
        // on sample data, rather than asking the owner to install blind.
        if self.package.manifest.slots.iter().any(|slot| {
            !self
                .package
                .view_contracts()
                .any(|(_, sample)| sample.slot == *slot)
        }) {
            return Err("extension_sample_required".into());
        }
        if let Some(preview) = &self.preview {
            if !self.package.manifest.slots.contains(&preview.slot)
                || !self
                    .package
                    .view_contracts()
                    .any(|(_, sample)| sample.expected.views.contains(preview))
            {
                return Err("invalid_extension_preview".into());
            }
            preview
                .view
                .check()
                .map_err(|_| "invalid_extension_preview")?;
        }
        if let Some(suggestion) = &self.suggestion_preview
            && !self
                .package
                .view_contracts()
                .any(|(_, sample)| sample.expected.suggestions.contains(suggestion))
        {
            return Err("invalid_extension_preview".into());
        }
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
    fn native_handler_cannot_bypass_assistant_sample_review() {
        let package = Package::parse(include_bytes!(
            "../../../../crates/navi-extensions/examples/ccb-import.nwx"
        ))
        .unwrap();
        let draft = ExtensionDraft {
            summary: "Parse statements".into(),
            package,
            preview: None,
            suggestion_preview: None,
        };
        assert_eq!(draft.check(), Err("extension_sample_required".into()));
    }

    #[test]
    fn persisted_proposal_requires_its_sample_contract_and_matching_preview() {
        let package = Package::parse(include_bytes!(
            "../../../../crates/navi-extensions/examples/caffeine.nwx"
        ))
        .unwrap();
        let preview = package.view_contracts().next().unwrap().1.expected.views[0].clone();
        let mut draft = ExtensionDraft {
            summary: "Track caffeine".into(),
            package,
            preview: Some(preview),
            suggestion_preview: None,
        };
        draft.check().unwrap();
        let encoded = serde_json::to_string(&draft).unwrap();
        assert_eq!(
            serde_json::from_str::<ExtensionDraft>(&encoded).unwrap(),
            draft
        );
        draft.preview.as_mut().unwrap().view = navi_extensions::View::Text {
            text: "Unchecked".into(),
        };
        assert!(draft.check().is_err());
        draft.preview = None;
        draft
            .package
            .contracts
            .retain(|contract| !matches!(contract, navi_extensions::Contract::View { .. }));
        assert_eq!(draft.check(), Err("extension_sample_required".into()));
    }
}
