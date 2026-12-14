use super::{Day, MemoryRule};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<MemoryRule>,
    pub revision: String,
    pub valid_from: Day,
    #[serde(default)]
    pub preference: bool,
    pub id: String,
    pub text: String,
    /// Provenance, not a foreign key: deleting a chat does not silently forget
    /// a separately approved fact. The owner can delete memories explicitly.
    pub source_session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<Day>,
    pub updated_at_ms: i64,
}

impl Memory {
    pub fn receipt_id(&self) -> &str {
        &self.revision
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Create,
    Revise,
    Correct,
    Revoke,
    Restore,
}

impl Operation {
    pub fn name(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Revise => "revise",
            Self::Correct => "correct",
            Self::Revoke => "revoke",
            Self::Restore => "restore",
        }
    }

    pub fn parse(name: &str) -> Result<Self, String> {
        [
            Self::Create,
            Self::Revise,
            Self::Correct,
            Self::Revoke,
            Self::Restore,
        ]
        .into_iter()
        .find(|op| op.name() == name)
        .ok_or_else(|| "Invalid memory operation".into())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Version {
    pub number: i64,
    pub operation: Operation,
    pub memory: Memory,
}
