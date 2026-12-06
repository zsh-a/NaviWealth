//! What an extension receives (a snapshot filtered by its grants) and what it returns.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    manifest::{Manifest, Permission},
    view::{Slot, View},
};

/// One spending or income line: negative minor units are spending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Txn {
    pub day: String,
    pub payee: String,
    pub minor: i64,
}

/// The snapshot an extension runs on. Absent fields were not granted (or not asked for).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Inputs {
    pub today: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transactions: Option<Vec<Txn>>,
    pub storage: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotView {
    pub slot: Slot,
    pub view: View,
}

/// A named number the extension publishes; values are integers (minor units or counts).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub id: String,
    pub label: String,
    pub value: i64,
    /// How the app formats `value`; a count unless stated.
    #[serde(default)]
    pub unit: FactUnit,
}

/// The unit of a published fact: the app formats it, the extension never does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactUnit {
    #[default]
    Count,
    /// CNY minor units (fen).
    CnyMinor,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outputs {
    #[serde(default)]
    pub views: Vec<SlotView>,
    #[serde(default)]
    pub facts: Vec<Fact>,
    /// Replaces the extension's own storage when present.
    #[serde(default)]
    pub storage: Option<Map<String, Value>>,
}

const MAX_STORAGE: usize = 64 * 1024;

impl Outputs {
    /// Parses a run's result and checks it against the manifest and the grants.
    pub fn parse(json: &str, manifest: &Manifest, granted: &[Permission]) -> Result<Self, String> {
        let out: Outputs = serde_json::from_str(json).map_err(|e| e.to_string())?;
        for v in &out.views {
            if !manifest.slots.contains(&v.slot) {
                return Err(format!("view for undeclared slot {:?}", v.slot));
            }
            v.view.check()?;
        }
        if !out.facts.is_empty() && !granted.contains(&Permission::PublishFacts) {
            return Err("publishing facts needs the publish-facts permission".into());
        }
        let storage_len =
            |s: &Map<String, Value>| serde_json::to_string(s).map_or(usize::MAX, |t| t.len());
        if out
            .storage
            .as_ref()
            .is_some_and(|s| storage_len(s) > MAX_STORAGE)
        {
            return Err("storage over 64 KB".into());
        }
        Ok(out)
    }
}
