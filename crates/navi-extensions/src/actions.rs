//! Foreground non-view extension contracts. Every return is inert typed data;
//! only the owning app may confirm a private patch or use a statement hint.
use crate::{Fact, ImportRow, MAX_SAFE_INTEGER, Txn, valid_extension_id};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

pub const MAX_HOOK_BATCH_BYTES: usize = 1024 * 1024;
pub const MAX_HOOK_BATCHES: usize = 12;
fn text(value: &str, max: usize, empty: bool) -> bool {
    (empty || !value.trim().is_empty())
        && value.chars().count() <= max
        && !value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}
fn identity(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}
pub fn valid_hook_receipt(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn txn(row: &Txn, committed: bool) -> bool {
    row.day.parse::<jiff::civil::Date>().is_ok()
        && row.minor != 0
        && (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&row.minor)
        && row.payee.len() <= 1024
        && !row.payee.chars().any(char::is_control)
        && row.id.as_ref().is_none_or(|id| identity(id, 4096))
        && row
            .account
            .as_ref()
            .is_none_or(|account| identity(account, 1024))
        && (!committed || (row.id.is_some() && row.account.is_some()))
}
fn committed_rows(rows: &[Txn]) -> bool {
    let mut ids = HashSet::new();
    !rows.is_empty()
        && rows.len() <= crate::importer::MAX_IMPORT_CANDIDATES
        && rows
            .iter()
            .all(|row| txn(row, true) && ids.insert(row.id.as_ref().unwrap()))
}
/// Scalar value used by reviewed import preference patches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ControlValue {
    Bool(bool),
    Integer(i64),
    Text(String),
}
impl ControlValue {
    pub fn json(&self) -> serde_json::Value {
        match self {
            Self::Bool(value) => (*value).into(),
            Self::Integer(value) => (*value).into(),
            Self::Text(value) => value.clone().into(),
        }
    }
}

fn scalar(value: &ControlValue) -> bool {
    match value {
        ControlValue::Bool(_) => true,
        ControlValue::Integer(n) => (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(n),
        ControlValue::Text(s) => text(s, 1024, true),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookInput {
    pub today: String,
    pub receipt_id: String,
    pub rows: Vec<Txn>,
    pub transactions: Vec<Txn>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub account_keys: BTreeMap<String, String>,
    pub storage: Map<String, Value>,
}
impl HookInput {
    pub fn check(&self) -> Result<(), String> {
        let mut seen = self
            .rows
            .iter()
            .filter_map(|row| row.id.as_ref())
            .collect::<HashSet<_>>();
        if self.today.parse::<jiff::civil::Date>().is_err()
            || !valid_hook_receipt(&self.receipt_id)
            || !committed_rows(&self.rows)
            || self.transactions.len() > 8192
            || !self.transactions.iter().all(|row| txn(row, false))
            || self
                .transactions
                .iter()
                .filter_map(|row| row.id.as_ref())
                .any(|id| !seen.insert(id))
            || serde_json::to_vec(&self.storage)
                .map_or(true, |body| body.len() > crate::MAX_STORAGE)
            || serde_json::to_vec(self).map_or(true, |body| body.len() > 2 * MAX_HOOK_BATCH_BYTES)
        {
            return Err("invalid import-committed snapshot".into());
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageChange {
    pub key: String,
    #[serde(default)]
    pub expected: Option<ControlValue>,
    pub value: ControlValue,
}
impl StorageChange {
    pub fn check(&self) -> bool {
        !self.key.is_empty()
            && self.key.len() <= 80
            && self
                .key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && self.expected.as_ref().is_none_or(scalar)
            && scalar(&self.value)
    }
    pub fn matches(&self, storage: &Map<String, Value>) -> bool {
        match &self.expected {
            Some(expected) => storage.get(&self.key) == Some(&expected.json()),
            None => !storage.contains_key(&self.key),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookSuggestion {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub patch: Vec<StorageChange>,
}
impl HookSuggestion {
    pub fn check(&self) -> Result<(), String> {
        let mut keys = HashSet::new();
        if !identity(&self.key, 120)
            || !text(&self.title, 160, false)
            || !text(&self.subtitle, 160, true)
            || self.patch.len() > 8
            || !self
                .patch
                .iter()
                .all(|change| change.check() && keys.insert(&change.key))
        {
            return Err("invalid import hook suggestion".into());
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookOutput {
    #[serde(default)]
    pub suggestions: Vec<HookSuggestion>,
}
impl HookOutput {
    pub fn check(&self, storage: &Map<String, Value>) -> Result<(), String> {
        check_suggestions(&self.suggestions)?;
        for suggestion in &self.suggestions {
            if suggestion
                .patch
                .iter()
                .any(|change| !change.matches(storage))
            {
                return Err("hook patch expected value differs from own storage snapshot".into());
            }
        }
        Ok(())
    }
}
fn check_suggestions(suggestions: &[HookSuggestion]) -> Result<(), String> {
    if suggestions.len() > 12 {
        return Err("too many import hook suggestions".into());
    }
    let mut keys = HashSet::new();
    for suggestion in suggestions {
        suggestion.check()?;
        if !keys.insert(&suggestion.key) {
            return Err("duplicate import hook suggestion key".into());
        }
    }
    Ok(())
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredHookBatch {
    pub version: String,
    pub rows: Vec<Txn>,
    pub suggestions: Vec<HookSuggestion>,
}
impl StoredHookBatch {
    pub fn check(&self) -> Result<(), String> {
        if self.version.is_empty()
            || self.version.len() > 40
            || !self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
            || !committed_rows(&self.rows)
            || self.suggestions.is_empty()
            || serde_json::to_vec(self).map_or(true, |body| body.len() > MAX_HOOK_BATCH_BYTES)
        {
            return Err("invalid stored hook batch".into());
        }
        check_suggestions(&self.suggestions)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnrichmentInput {
    pub row: ImportRow,
}
impl EnrichmentInput {
    pub fn check(&self) -> Result<(), String> {
        if self.row.line == 0 {
            return Err("invalid statement row identity".into());
        }
        self.row.check()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnrichmentSuggestion {
    #[serde(default)]
    pub payee: Option<String>,
    #[serde(default)]
    pub category_hint: Option<String>,
    pub reason: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnrichmentOutput {
    #[serde(default)]
    pub suggestions: Vec<EnrichmentSuggestion>,
}
impl EnrichmentOutput {
    pub fn check(&self) -> Result<(), String> {
        if self.suggestions.len() > 3
            || self.suggestions.iter().enumerate().any(|(i, s)| {
                (s.payee.is_none() && s.category_hint.is_none())
                    || s.payee
                        .as_ref()
                        .is_some_and(|v| !text(v, 120, false) || v.chars().any(char::is_control))
                    || s.category_hint
                        .as_ref()
                        .is_some_and(|v| !text(v, 80, false) || v.chars().any(char::is_control))
                    || !text(&s.reason, 160, false)
                    || self.suggestions[..i]
                        .iter()
                        .any(|old| old.payee == s.payee && old.category_hint == s.category_hint)
            })
        {
            return Err("invalid statement enrichment suggestion".into());
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolSpec {
    pub id: String,
    pub label: String,
    pub description: String,
}
impl ToolSpec {
    pub fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.id)
            || self.id.len() > 19
            || !text(&self.label, 40, false)
            || !text(&self.description, 240, false)
        {
            return Err("invalid assistant tool declaration".into());
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolOutput {
    pub text: String,
    #[serde(default)]
    pub facts: Vec<Fact>,
}
impl ToolOutput {
    pub fn check(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        if !text(&self.text, 500, !self.facts.is_empty())
            || self.facts.len() > 8
            || self.facts.iter().any(|f| {
                !valid_extension_id(&f.id)
                    || !text(&f.label, 80, false)
                    || !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&f.value)
                    || !ids.insert(&f.id)
            })
        {
            return Err("invalid assistant tool output".into());
        }
        Ok(())
    }
}
