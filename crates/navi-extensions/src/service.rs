//! Exact, owner-approved cross-extension read contracts. A service receives
//! only scalar arguments and an optional bounded projection of its own data.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    MAX_PRIVATE_ROW_BYTES, MAX_PRIVATE_ROWS, Manifest, PageRequest, PrivateDatabase, PrivateField,
    PrivateFieldType, PrivateSchema, Scope, io::civil, valid_extension_id,
};

pub const MAX_SERVICE_FIELDS: usize = 16;
pub const MAX_SERVICE_OBJECT_BYTES: usize = 4 * 1024;
pub const MAX_SERVICE_SAMPLES: usize = 16;
pub const MAX_SERVICES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSpec {
    pub id: String,
    pub version: String,
    pub label: String,
    pub input: Vec<PrivateField>,
    pub output: Vec<PrivateField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ServiceSource>,
}

/// A projection is declared by the provider, not assembled by a caller.
/// Binding keys identify private table fields; values identify input fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSource {
    pub table: String,
    pub index: Option<String>,
    pub bind: BTreeMap<String, String>,
    pub fields: Vec<String>,
    pub limit: u16,
    pub descending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_field: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSourceData {
    pub total: u32,
    pub items: Vec<Map<String, Value>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceCall {
    pub provider: String,
    pub service: String,
    pub version: String,
    pub input: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceCallResult {
    pub provider: String,
    pub service: String,
    pub version: String,
    pub input: Map<String, Value>,
    pub value: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSample {
    pub id: String,
    pub version: String,
    pub input: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ServiceSourceData>,
    pub expected: Map<String, Value>,
}

fn decimal_component(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|b| b.is_ascii_digit())
        && (value.len() == 1 || !value.starts_with('0'))
}

fn identifier_list(value: &str, prerelease: bool) -> bool {
    value.split('.').all(|part| {
        !part.is_empty()
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && (!prerelease || !part.bytes().all(|b| b.is_ascii_digit()) || decimal_component(part))
    })
}

/// Exact SemVer 2.0 syntax. No range, wildcard, or implicit compatibility.
pub(crate) fn exact_semver(version: &str) -> bool {
    if version.is_empty() || version.len() > 40 {
        return false;
    }
    let (version, build) = version
        .split_once('+')
        .map_or((version, None), |(v, b)| (v, Some(b)));
    if build.is_some_and(|build| !identifier_list(build, false)) {
        return false;
    }
    let (core, pre) = version
        .split_once('-')
        .map_or((version, None), |(v, p)| (v, Some(p)));
    if pre.is_some_and(|pre| !identifier_list(pre, true)) {
        return false;
    }
    let components = core.split('.').collect::<Vec<_>>();
    components.len() == 3 && components.into_iter().all(decimal_component)
}

fn valid_fields(fields: &[PrivateField]) -> bool {
    fields.len() <= MAX_SERVICE_FIELDS
        && fields.iter().enumerate().all(|(i, field)| {
            valid_extension_id(&field.name)
                && !fields[..i]
                    .iter()
                    .any(|previous| previous.name == field.name)
        })
}

fn field<'a>(fields: &'a [PrivateField], name: &str) -> Option<&'a PrivateField> {
    fields.iter().find(|field| field.name == name)
}

fn check_values(fields: &[PrivateField], values: &Map<String, Value>, max_bytes: usize) -> bool {
    values.keys().all(|key| field(fields, key).is_some())
        && fields
            .iter()
            .all(|field| field.accepts(values.get(&field.name)))
        && serde_json::to_vec(values).is_ok_and(|bytes| bytes.len() <= max_bytes)
}

pub(crate) fn check_services(services: &[ServiceSpec]) -> Result<(), String> {
    if services.len() > MAX_SERVICES
        || services.iter().enumerate().any(|(i, spec)| {
            services[..i]
                .iter()
                .any(|previous| previous.id == spec.id && previous.version == spec.version)
        })
    {
        return Err("services require unique id/version contracts, at most sixteen".into());
    }
    for spec in services {
        spec.check()?;
    }
    Ok(())
}

impl ServiceSpec {
    pub fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.id)
            || !exact_semver(&self.version)
            || self.label.trim().is_empty()
            || self.label.chars().count() > 80
            || self.label.chars().any(char::is_control)
            || !valid_fields(&self.input)
            || !valid_fields(&self.output)
        {
            return Err("invalid service identity, exact version or scalar contract".into());
        }
        if let Some(source) = &self.source {
            let mut projected = BTreeSet::new();
            if !valid_extension_id(&source.table)
                || source
                    .index
                    .as_deref()
                    .is_some_and(|index| !valid_extension_id(index))
                || (source.index.is_none() && !source.bind.is_empty())
                || source.bind.len() > 4
                || source.bind.iter().any(|(key, input)| {
                    !valid_extension_id(key) || field(&self.input, input).is_none()
                })
                || source.fields.len() > MAX_SERVICE_FIELDS
                || source
                    .fields
                    .iter()
                    .any(|name| !valid_extension_id(name) || !projected.insert(name))
                || !(1..=16).contains(&source.limit)
            {
                return Err("invalid service private source declaration".into());
            }
            if let Some(day) = &source.day_field
                && !source
                    .bind
                    .get(day)
                    .and_then(|name| field(&self.input, name))
                    .is_some_and(|input| input.kind == PrivateFieldType::Day && !input.optional)
            {
                return Err("service source day field must bind a required day input".into());
            }
        }
        Ok(())
    }

    /// Verify a source against the provider's installed private table definition.
    pub fn check_source(&self, schema: Option<&PrivateSchema>) -> Result<(), String> {
        self.check()?;
        let Some(source) = &self.source else {
            return Ok(());
        };
        let schema = schema.ok_or("service source needs declared private data")?;
        let table = schema
            .table(&source.table)
            .ok_or("unknown service source table")?;
        if source.fields.iter().any(|name| table.field(name).is_none()) {
            return Err("service projects an undeclared private field".into());
        }
        if let Some(index) = source.index.as_deref() {
            let index = table.index(index).ok_or("unknown service source index")?;
            if source.bind.len() > index.fields.len()
                || index.fields[..source.bind.len()]
                    .iter()
                    .any(|key| !source.bind.contains_key(key))
            {
                return Err("service source bindings must form an exact index prefix".into());
            }
        }
        for (name, input) in &source.bind {
            let descriptor = table
                .field(name)
                .ok_or("service binds undeclared table field")?;
            let input = field(&self.input, input).ok_or("service binds undeclared input")?;
            if descriptor.kind != input.kind || (!descriptor.optional && input.optional) {
                return Err("service source binding type or nullability does not match".into());
            }
        }
        let has_day = table
            .fields
            .iter()
            .any(|field| field.kind == PrivateFieldType::Day);
        if has_day != source.day_field.is_some()
            || source.day_field.as_ref().is_some_and(|day| {
                !table
                    .field(day)
                    .is_some_and(|field| field.kind == PrivateFieldType::Day)
            })
        {
            return Err("a dated private source requires its declared day field binding".into());
        }
        Ok(())
    }

    pub fn check_input(&self, input: &Map<String, Value>) -> Result<(), String> {
        if !check_values(&self.input, input, MAX_SERVICE_OBJECT_BYTES) {
            return Err("invalid service input object or size".into());
        }
        Ok(())
    }

    pub fn check_output(&self, output: &Map<String, Value>) -> Result<(), String> {
        if !check_values(&self.output, output, MAX_SERVICE_OBJECT_BYTES) {
            return Err("invalid service output object or size".into());
        }
        Ok(())
    }

    fn equals(&self, source: &ServiceSource, input: &Map<String, Value>) -> Map<String, Value> {
        source
            .bind
            .iter()
            .map(|(field, name)| {
                (
                    field.clone(),
                    input.get(name).cloned().unwrap_or(Value::Null),
                )
            })
            .collect()
    }

    /// Project only declared fields and count, never a private row identity.
    pub fn source_projection(
        &self,
        db: Option<&PrivateDatabase>,
        input: &Map<String, Value>,
    ) -> Result<Option<ServiceSourceData>, String> {
        self.check_input(input)?;
        self.check_source(db.map(|db| &db.schema))?;
        let Some(source) = &self.source else {
            return Ok(None);
        };
        let db = db.ok_or("service source private data unavailable")?;
        let equals = self.equals(source, input);
        let page = db
            .query(
                &source.table,
                source.index.as_deref(),
                &equals,
                &PageRequest {
                    offset: 0,
                    limit: source.limit as u8,
                },
                source.descending,
            )?
            .page;
        let projected = ServiceSourceData {
            total: page.total,
            items: page
                .items
                .into_iter()
                .map(|row| {
                    source
                        .fields
                        .iter()
                        .filter_map(|key| {
                            row.values
                                .get(key)
                                .map(|value| (key.clone(), value.clone()))
                        })
                        .collect()
                })
                .collect(),
        };
        Ok(Some(projected))
    }

    /// Verify live/sample source shape against the same provider declaration.
    pub fn check_source_data(
        &self,
        schema: Option<&PrivateSchema>,
        input: &Map<String, Value>,
        data: Option<&ServiceSourceData>,
    ) -> Result<(), String> {
        self.check_source(schema)?;
        self.check_input(input)?;
        let Some(source) = &self.source else {
            return if data.is_none() {
                Ok(())
            } else {
                Err("pure service cannot receive private source data".into())
            };
        };
        let schema = schema.ok_or("service source private schema unavailable")?;
        let table = schema
            .table(&source.table)
            .ok_or("unknown service source table")?;
        let data = data.ok_or("service requires its declared source data")?;
        if data.total > MAX_PRIVATE_ROWS as u32
            || data.items.len() != data.total.min(u32::from(source.limit)) as usize
        {
            return Err("invalid service source page count".into());
        }
        let fields = source
            .fields
            .iter()
            .map(|name| table.field(name).expect("checked projected field").clone())
            .collect::<Vec<_>>();
        let equals = self.equals(source, input);
        for item in &data.items {
            if !check_values(&fields, item, MAX_PRIVATE_ROW_BYTES)
                || equals.iter().any(|(key, value)| {
                    field(&fields, key).is_some_and(|descriptor| {
                        descriptor.compare(item.get(key), Some(value)) != Ordering::Equal
                    })
                })
            {
                return Err("service source violates projection field or visible binding".into());
            }
        }
        Ok(())
    }
}

impl ServiceCall {
    /// Resolve the exact service contract declared by the reader, before
    /// dispatch. The owning app/host separately checks current pair grants.
    pub(crate) fn check_contract<'a>(
        &self,
        manifest: &'a Manifest,
    ) -> Result<&'a ServiceSpec, String> {
        let spec = manifest
            .dependencies
            .iter()
            .find(|dep| dep.provider == self.provider)
            .and_then(|dep| {
                dep.services
                    .iter()
                    .find(|spec| spec.id == self.service && spec.version == self.version)
            })
            .ok_or("service call does not match a declared provider contract")?;
        spec.check_input(&self.input)?;
        Ok(spec)
    }

    pub fn check<'a>(
        &self,
        manifest: &'a Manifest,
        scope: &Scope,
    ) -> Result<&'a ServiceSpec, String> {
        let spec = self.check_contract(manifest)?;
        if let Scope::Review { from, to } = scope {
            let (from, to) = civil(from)
                .zip(civil(to))
                .filter(|(from, to)| from <= to)
                .ok_or("invalid service Review interval")?;
            for input in &spec.input {
                if input.kind == PrivateFieldType::Day
                    && self
                        .input
                        .get(&input.name)
                        .and_then(Value::as_str)
                        .is_some_and(|day| {
                            !civil(day).is_some_and(|day| (from..=to).contains(&day))
                        })
                {
                    return Err("service day input exceeds selected Review interval".into());
                }
            }
        }
        Ok(spec)
    }
}

impl ServiceCallResult {
    pub fn check(&self, manifest: &Manifest, scope: &Scope) -> Result<(), String> {
        ServiceCall {
            provider: self.provider.clone(),
            service: self.service.clone(),
            version: self.version.clone(),
            input: self.input.clone(),
        }
        .check(manifest, scope)?
        .check_output(&self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).unwrap()
    }

    fn schema() -> PrivateSchema {
        serde_json::from_value(json!({
            "version":1,"tables":[{"name":"tasks","fields":[
                {"name":"day","type":"day"},{"name":"title","type":"text"},
                {"name":"done","type":"boolean"},{"name":"note","type":"text","optional":true}
            ],"indexes":[{"name":"by-day","fields":["day","done"]}]}]
        }))
        .unwrap()
    }

    fn spec() -> ServiceSpec {
        serde_json::from_value(json!({
            "id":"count","version":"1.0.0","label":"Count",
            "input":[{"name":"day","type":"day"},{"name":"done","type":"boolean"}],
            "output":[{"name":"count","type":"integer"}],
            "source":{"table":"tasks","index":"by-day","bind":{"day":"day","done":"done"},
                "fields":["done","title","note"],"limit":1,"descending":false,"day_field":"day"}
        }))
        .unwrap()
    }

    fn call() -> ServiceCall {
        ServiceCall {
            provider: "tasks".into(),
            service: "count".into(),
            version: "1.0.0".into(),
            input: map(json!({"day":"2026-12-06","done":true})),
        }
    }

    fn reader(spec: &ServiceSpec) -> Manifest {
        Manifest::parse(&json!({
            "id":"reader","name":"Reader","version":"1","api":"2","slots":["extension-page","review-sections"],
            "dependencies":[{"provider":"tasks","services":[spec]}]
        }).to_string()).unwrap()
    }

    #[test]
    fn exact_semver_scalar_contract_and_object_size_are_checked() {
        for valid in ["0.0.0", "1.2.3", "1.2.3-alpha.1", "1.0.0-rc.1+build.000"] {
            assert!(exact_semver(valid), "{valid}");
        }
        for invalid in [
            "1",
            "1.0",
            "v1.0.0",
            "01.0.0",
            "1.00.0",
            "1.0.01",
            "1.0.0-01",
            "1.0.0-",
            "1.0.0+",
            "1.0.0+a+b",
            "^1.0.0",
            "1.2.*",
            "1.2.3.4",
            "1.2.3-why..not",
        ] {
            assert!(!exact_semver(invalid), "{invalid}");
        }
        let mut spec = spec();
        assert!(spec.check().is_ok());
        spec.input.push(PrivateField {
            name: "day".into(),
            kind: PrivateFieldType::Day,
            optional: false,
        });
        assert!(spec.check().is_err());
        let mut spec = super::tests::spec();
        spec.source = None;
        spec.input = vec![PrivateField {
            name: "optional".into(),
            kind: PrivateFieldType::Text,
            optional: true,
        }];
        assert!(spec.check_input(&map(json!({}))).is_ok());
        assert!(spec.check_input(&map(json!({"optional":null}))).is_ok());
        assert!(
            spec.check_input(&map(json!({"optional":"字".repeat(256)})))
                .is_ok()
        );
        assert!(
            spec.check_input(&map(json!({"optional":"字".repeat(257)})))
                .is_err()
        );
        assert!(spec.check_input(&map(json!({"optional":[] }))).is_err());
        assert!(spec.check_input(&map(json!({"unknown":"x"}))).is_err());
        spec.output = (0..8)
            .map(|n| PrivateField {
                name: format!("text-{n}"),
                kind: PrivateFieldType::Text,
                optional: false,
            })
            .collect();
        let large = spec
            .output
            .iter()
            .map(|field| (field.name.clone(), json!("字".repeat(256))))
            .collect::<Map<_, _>>();
        assert!(spec.check_output(&large).is_err());
    }

    #[test]
    fn source_contract_requires_exact_prefix_projection_types_and_day_binding() {
        let schema = schema();
        let spec = spec();
        assert!(spec.check_source(Some(&schema)).is_ok());
        assert!(spec.check_source(None).is_err());
        let mut bad = spec.clone();
        bad.source.as_mut().unwrap().fields.push("private".into());
        assert!(bad.check_source(Some(&schema)).is_err());
        let mut bad = spec.clone();
        bad.source.as_mut().unwrap().bind.remove("day");
        assert!(bad.check_source(Some(&schema)).is_err());
        let mut bad = spec.clone();
        bad.source.as_mut().unwrap().day_field = None;
        assert!(bad.check_source(Some(&schema)).is_err());
        let mut bad = spec.clone();
        bad.source.as_mut().unwrap().index = None;
        assert!(bad.check_source(Some(&schema)).is_err());
        let mut bad = spec.clone();
        bad.source
            .as_mut()
            .unwrap()
            .bind
            .insert("title".into(), "day".into());
        assert!(bad.check_source(Some(&schema)).is_err());
        let mut bad = spec.clone();
        bad.input[1].kind = PrivateFieldType::Text;
        assert!(bad.check_source(Some(&schema)).is_err());
        let mut bad = spec.clone();
        bad.input[0].optional = true;
        assert!(bad.check_source(Some(&schema)).is_err());
        let mut bad = spec.clone();
        bad.source.as_mut().unwrap().limit = 17;
        assert!(bad.check().is_err());
        let mut count_only = spec.clone();
        count_only.source.as_mut().unwrap().fields.clear();
        assert!(count_only.check_source(Some(&schema)).is_ok());

        let mut no_day = schema;
        no_day.tables[0].fields.retain(|field| field.name != "day");
        no_day.tables[0].indexes[0].fields.remove(0);
        let mut spec = spec;
        let source = spec.source.as_mut().unwrap();
        source.bind.remove("day");
        source.day_field = None;
        assert!(spec.check_source(Some(&no_day)).is_ok());
    }

    #[test]
    fn projection_count_and_fields_are_exact_without_private_row_ids() {
        let db = PrivateDatabase::new(schema()).unwrap();
        let row = |id: &str, day: &str, done: bool, title: &str| crate::PrivateOperation::Insert {
            table: "tasks".into(),
            row: crate::PrivateRow {
                id: id.into(),
                values: map(json!({"day":day,"done":done,"title":title})),
            },
        };
        let db = db
            .transact(&[
                row("a", "2026-12-06", true, "First"),
                row("b", "2026-12-06", true, "Second"),
                row("c", "2026-12-06", false, "No"),
                row("d", "2026-12-05", true, "Old"),
            ])
            .unwrap();
        let input = call().input;
        let spec = spec();
        let data = spec.source_projection(Some(&db), &input).unwrap().unwrap();
        assert_eq!(data.total, 2);
        assert_eq!(data.items, vec![map(json!({"done":true,"title":"First"}))]);
        assert!(
            spec.check_source_data(Some(&db.schema), &input, Some(&data))
                .is_ok()
        );
        let mut changed = data.clone();
        changed.items[0].insert("id".into(), json!("a"));
        assert!(
            spec.check_source_data(Some(&db.schema), &input, Some(&changed))
                .is_err()
        );
        let mut changed = data.clone();
        changed.items[0].insert("done".into(), json!(false));
        assert!(
            spec.check_source_data(Some(&db.schema), &input, Some(&changed))
                .is_err()
        );
        let mut changed = data.clone();
        changed.total = 0;
        assert!(
            spec.check_source_data(Some(&db.schema), &input, Some(&changed))
                .is_err()
        );
        let mut changed = data.clone();
        changed.items[0].remove("title");
        assert!(
            spec.check_source_data(Some(&db.schema), &input, Some(&changed))
                .is_err()
        );
        assert!(
            spec.check_source_data(Some(&db.schema), &input, None)
                .is_err()
        );

        let mut reverse = spec.clone();
        reverse.source.as_mut().unwrap().descending = true;
        assert_eq!(
            reverse
                .source_projection(Some(&db), &input)
                .unwrap()
                .unwrap()
                .items,
            vec![map(json!({"done":true,"title":"Second"}))]
        );
        let mut count_only = spec.clone();
        count_only.source.as_mut().unwrap().fields.clear();
        let projected = count_only
            .source_projection(Some(&db), &input)
            .unwrap()
            .unwrap();
        assert_eq!(projected.items, vec![Map::new()]);
        assert_eq!(projected.total, 2);
        let mut pure = spec;
        pure.source = None;
        assert_eq!(pure.source_projection(None, &input).unwrap(), None);
        assert!(pure.check_source_data(None, &input, Some(&data)).is_err());
    }

    #[test]
    fn reader_contract_and_result_are_exact_and_review_day_scoped() {
        let spec = spec();
        let manifest = reader(&spec);
        let call = call();
        assert_eq!(call.check(&manifest, &Scope::Page).unwrap(), &spec);
        let mut wrong = call.clone();
        wrong.provider = "not-granted".into();
        assert!(wrong.check(&manifest, &Scope::Page).is_err());
        wrong = call.clone();
        wrong.version = "1.0.1".into();
        assert!(wrong.check(&manifest, &Scope::Page).is_err());
        wrong = call.clone();
        wrong.input.remove("day");
        assert!(wrong.check(&manifest, &Scope::Page).is_err());
        wrong = call.clone();
        wrong.input.insert("extra".into(), json!(1));
        assert!(wrong.check(&manifest, &Scope::Page).is_err());
        let review = Scope::Review {
            from: "2026-12-01".into(),
            to: "2026-12-05".into(),
        };
        assert!(call.check(&manifest, &review).is_err());
        let mut in_period = call.clone();
        in_period.input.insert("day".into(), json!("2026-12-05"));
        assert!(in_period.check(&manifest, &review).is_ok());
        let result = ServiceCallResult {
            provider: call.provider.clone(),
            service: call.service.clone(),
            version: call.version.clone(),
            input: call.input.clone(),
            value: map(json!({"count":3})),
        };
        assert!(result.check(&manifest, &Scope::Page).is_ok());
        assert!(result.check(&manifest, &review).is_err());
        let mut bad = result.clone();
        bad.value = map(json!({"count":"3"}));
        assert!(bad.check(&manifest, &Scope::Page).is_err());
        bad.value = map(json!({"count":3,"effect":{}}));
        assert!(bad.check(&manifest, &Scope::Page).is_err());
        let mut multiple_days = spec.clone();
        multiple_days.input.push(PrivateField {
            name: "other".into(),
            kind: PrivateFieldType::Day,
            optional: true,
        });
        let manifest = reader(&multiple_days);
        in_period.input.insert("other".into(), json!("2026-12-06"));
        assert!(in_period.check(&manifest, &review).is_err());
    }

    #[test]
    fn service_only_package_requires_publish_grant_and_samples_for_every_exact_contract() {
        let spec = spec();
        let bundle = json!({
            "format":1,"manifest":{"id":"tasks","name":"Tasks","version":"1","api":"2","slots":[],
                "permissions":["publish-services"],"services":[spec],"private_data":schema()},
            "script":"function handle(){return {count:0}}",
            "contracts":[
                {"id":"service-service-1","type":"service","case":{"id":"count","version":"1.0.0","input":call().input,
                    "source":{"total":0,"items":[]},"expected":{"count":0}}}
            ]
        });
        let parse = |value: &Value| crate::Package::parse(value.to_string().as_bytes());
        let package = parse(&bundle).unwrap();
        assert_eq!(
            crate::Package::parse(package.encode().unwrap().as_bytes()).unwrap(),
            package
        );
        let mut bad = bundle.clone();
        bad["manifest"]["permissions"] = json!([]);
        assert!(parse(&bad).is_err());
        let mut bad = bundle.clone();
        bad["contracts"] = json!([]);
        assert!(parse(&bad).is_err());
        let mut bad = bundle.clone();
        bad["contracts"][0]["case"]["version"] = json!("1.0.1");
        assert!(parse(&bad).is_err());
        let mut bad = bundle.clone();
        bad["script"] = json!("");
        assert!(parse(&bad).is_err());
        let mut bad = bundle.clone();
        bad["contracts"][0]["case"]["source"] = json!(null);
        assert!(parse(&bad).is_err());
        let mut bad = bundle;
        bad["contracts"][0]["case"]["expected"] = json!({"count":0,"effect":{}});
        assert!(parse(&bad).is_err());
    }
}
