//! Declared, bounded scalar contracts for owner-consented model tasks.
//! This module is runtime-independent: the host can validate durable receipts.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{PrivateField, PrivateFieldType, valid_extension_id};

pub const MAX_MODEL_TASKS: usize = 4;
pub const MAX_MODEL_FIELDS: usize = 16;
pub const MAX_MODEL_OBJECT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelField {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: PrivateFieldType,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_chars: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelTask {
    pub id: String,
    pub label: String,
    pub instructions: String,
    pub input: Vec<ModelField>,
    pub output: Vec<ModelField>,
    pub max_output_tokens: u16,
    /// Explicitly available for structured completion by the active assistant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub agent: bool,
}

fn bounded_text(value: &str, limit: usize) -> bool {
    value.chars().count() <= limit
        && !value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

impl ModelField {
    fn text_limit(&self) -> usize {
        usize::from(self.max_chars.unwrap_or(256))
    }

    fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.name)
            || self.max_chars.is_some_and(|count| {
                self.kind != PrivateFieldType::Text || !(1..=2000).contains(&count)
            })
        {
            return Err("invalid model field name or text bound".into());
        }
        Ok(())
    }

    fn accepts(&self, value: Option<&Value>) -> bool {
        if self.kind == PrivateFieldType::Text {
            return match value.filter(|value| !value.is_null()) {
                None => self.optional,
                Some(value) => value
                    .as_str()
                    .is_some_and(|text| bounded_text(text, self.text_limit())),
            };
        }
        PrivateField {
            name: self.name.clone(),
            kind: self.kind,
            optional: self.optional,
        }
        .accepts(value)
    }

    fn schema(&self) -> Value {
        let mut schema = match self.kind {
            PrivateFieldType::Text => json!({"type":"string","maxLength":self.text_limit()}),
            PrivateFieldType::Integer => json!({
                "type":"integer","minimum":-9_007_199_254_740_991_i64,"maximum":9_007_199_254_740_991_i64
            }),
            PrivateFieldType::Boolean => json!({"type":"boolean"}),
            PrivateFieldType::Day => {
                json!({"type":"string","pattern":r"^-?[0-9]{4}-[0-9]{2}-[0-9]{2}$"})
            }
            PrivateFieldType::Decimal => json!({
                "type":"string","maxLength":40,"pattern":r"^-?(0|[1-9][0-9]*)(\.[0-9]{1,18})?$"
            }),
        };
        if self.optional {
            let kind = schema["type"].clone();
            schema["type"] = json!([kind, "null"]);
        }
        schema
    }
}

fn check_fields(fields: &[ModelField]) -> Result<(), String> {
    if fields.len() > MAX_MODEL_FIELDS {
        return Err("too many model fields".into());
    }
    let mut names = BTreeSet::new();
    for field in fields {
        field.check()?;
        if !names.insert(&field.name) {
            return Err("duplicate model field".into());
        }
    }
    Ok(())
}

fn check_object(fields: &[ModelField], object: &Map<String, Value>) -> Result<(), String> {
    if serde_json::to_vec(object).map_or(true, |bytes| bytes.len() > MAX_MODEL_OBJECT_BYTES)
        || object
            .keys()
            .any(|name| !fields.iter().any(|field| &field.name == name))
        || fields
            .iter()
            .any(|field| !field.accepts(object.get(&field.name)))
    {
        return Err("model object does not satisfy declared fields or 16 KiB bound".into());
    }
    Ok(())
}

impl ModelTask {
    pub fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.id)
            || (self.agent && self.id.len() > crate::MAX_AGENT_MEMBER_ID)
            || self.label.trim().is_empty()
            || self.label.chars().count() > 80
            || self.label.chars().any(char::is_control)
            || self.instructions.trim().is_empty()
            || !bounded_text(&self.instructions, 2000)
            || self.instructions.len() > 8192
            || !(64..=2000).contains(&self.max_output_tokens)
            || self.output.is_empty()
        {
            return Err("invalid model task identity, instructions, output or token bound".into());
        }
        check_fields(&self.input)?;
        check_fields(&self.output)
    }

    pub fn check_input(&self, input: &Map<String, Value>) -> Result<(), String> {
        check_object(&self.input, input)
    }

    pub fn check_output(&self, value: &Map<String, Value>) -> Result<(), String> {
        check_object(&self.output, value)
    }

    /// Provider-facing closed schema. The exact scalar/date/decimal, control
    /// character and total byte checks still run locally before delivery.
    pub fn response_schema(&self) -> Value {
        fields_schema(&self.output)
    }

    pub fn input_schema(&self) -> Value {
        fields_schema(&self.input)
    }
}

fn fields_schema(fields: &[ModelField]) -> Value {
    let properties = fields
        .iter()
        .map(|field| (field.name.clone(), field.schema()))
        .collect::<Map<String, Value>>();
    let required: Vec<_> = fields
        .iter()
        .filter(|field| !field.optional)
        .map(|field| &field.name)
        .collect();
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false,"maxProperties":fields.len()})
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Package, Slot};

    pub(crate) fn package() -> Package {
        let source = json!({
            "format":2,"manifest":{
                "id":"model-test","name":"Model","version":"1","api":"3",
                "slots":["extension-page"],"permissions":["model-tasks"],
                "model_tasks":[{
                    "id":"summarize","label":"Summarize","instructions":"Summarize this text.",
                    "input":[{"name":"text","type":"text","max_chars":2000}],
                    "output":[{"name":"summary","type":"text"},{"name":"count","type":"integer","optional":true}],
                    "max_output_tokens":128
                }]
            },
            "script":"export function Page() {}",
            "contracts":[]
        });
        Package::parse(source.to_string().as_bytes()).unwrap()
    }

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn shape_and_bounds_are_exact_in_both_directions() {
        let task = &package().manifest.model_tasks[0];
        assert!(
            task.check_input(&object(json!({"text":"hello\n\t世界"})))
                .is_ok()
        );
        for bad in [
            json!({}),
            json!({"text":null}),
            json!({"text":true}),
            json!({"text":"hello\r"}),
            json!({"text":"x".repeat(2001)}),
            json!({"text":"yes","extra":0}),
        ] {
            assert!(task.check_input(&object(bad)).is_err());
        }
        for good in [
            json!({"summary":"ok"}),
            json!({"summary":"ok","count":null}),
            json!({"summary":"ok","count":9_007_199_254_740_991_i64}),
        ] {
            assert!(task.check_output(&object(good)).is_ok());
        }
        for bad in [
            json!({"summary":"x".repeat(257)}),
            json!({"summary":"ok","count":9_007_199_254_740_992_i64}),
            json!({"summary":"ok","count":1.0}),
            json!({"summary":"ok","extra":true}),
        ] {
            assert!(task.check_output(&object(bad)).is_err());
        }

        let mut many = task.clone();
        many.input = (0..16)
            .map(|i| ModelField {
                name: format!("field-{i}"),
                kind: PrivateFieldType::Text,
                optional: false,
                max_chars: Some(2000),
            })
            .collect();
        assert!(many.check().is_ok());
        let too_large = many
            .input
            .iter()
            .map(|field| (field.name.clone(), json!("界".repeat(2000))))
            .collect();
        assert!(many.check_input(&too_large).is_err());
    }

    #[test]
    fn response_schema_is_closed_and_scalar_types_remain_local_authority() {
        let mut task = package().manifest.model_tasks.remove(0);
        for (name, kind) in [
            ("day", PrivateFieldType::Day),
            ("amount", PrivateFieldType::Decimal),
            ("ok", PrivateFieldType::Boolean),
        ] {
            task.output.push(ModelField {
                name: name.into(),
                kind,
                optional: false,
                max_chars: None,
            });
        }
        let schema = task.response_schema();
        assert_eq!(
            schema["required"],
            json!(["summary", "day", "amount", "ok"])
        );
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["properties"]["summary"]["maxLength"], 256);
        assert_eq!(
            schema["properties"]["count"]["type"],
            json!(["integer", "null"])
        );
        assert_eq!(
            schema["properties"]["count"]["maximum"],
            9_007_199_254_740_991_i64
        );
        let valid = object(json!({"summary":"ok","day":"2026-12-06","amount":"12.3400","ok":true}));
        assert!(task.check_output(&valid).is_ok());
        for (key, value) in [
            ("day", json!("2026-02-30")),
            ("amount", json!("-0.00")),
            ("amount", json!(12.34)),
            ("ok", json!(1)),
        ] {
            let mut invalid = valid.clone();
            invalid.insert(key.into(), value);
            assert!(task.check_output(&invalid).is_err());
        }
    }

    #[test]
    fn declaration_and_both_sample_directions_are_required() {
        let mut pkg = package();
        pkg.manifest.permissions.clear();
        assert!(pkg.encode().is_err());
        let mut pkg = package();
        pkg.manifest.slots = vec![Slot::RecordDetails];
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest
            .model_tasks
            .push(pkg.manifest.model_tasks[0].clone());
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest.model_tasks[0].output[1].max_chars = Some(1);
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest.model_tasks[0].instructions = "界".repeat(2001);
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.script.clear();
        assert!(pkg.encode().is_err());
    }
}
