//! The portable .nwx package. Installation contracts use only the packaged example data.

use serde::{Deserialize, Serialize};

use crate::{Inputs, Manifest, Outputs, Slot};

pub const MAX_PACKAGE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub format: u8,
    pub manifest: Manifest,
    pub script: String,
    pub contracts: Vec<Contract>,
}

pub const PACKAGE_FORMAT: u8 = 1;
/// Compiled NSH ES module, loaded by the application's native runtime.
pub const NATIVE_PACKAGE_FORMAT: u8 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Contract {
    View {
        id: String,
        case: Box<ViewCase>,
    },
    Import {
        id: String,
        case: Box<crate::ImportCase>,
    },
    Hook {
        id: String,
        case: Box<crate::HookCase>,
    },
    Enrichment {
        id: String,
        case: Box<crate::EnrichmentCase>,
    },
    Tool {
        id: String,
        case: Box<crate::ToolCase>,
    },
    Event {
        id: String,
        case: Box<crate::EventCase>,
    },
    Service {
        id: String,
        case: Box<crate::ServiceCase>,
    },
}

impl Contract {
    pub fn id(&self) -> &str {
        match self {
            Self::View { id, .. }
            | Self::Import { id, .. }
            | Self::Hook { id, .. }
            | Self::Enrichment { id, .. }
            | Self::Tool { id, .. }
            | Self::Event { id, .. }
            | Self::Service { id, .. } => id,
        }
    }
}

fn valid_contract_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.as_bytes()[0].is_ascii_lowercase()
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewCase {
    pub slot: Slot,
    pub inputs: Inputs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<crate::Interaction>,
    pub expected: Outputs,
}

impl Package {
    pub fn is_native_module(&self) -> bool {
        self.format == NATIVE_PACKAGE_FORMAT
    }

    pub fn view_contracts(&self) -> impl Iterator<Item = (&str, &ViewCase)> {
        self.contracts.iter().filter_map(|contract| match contract {
            Contract::View { id, case } => Some((id.as_str(), case.as_ref())),
            _ => None,
        })
    }

    pub fn import_contracts(&self) -> impl Iterator<Item = (&str, &crate::ImportCase)> {
        self.contracts.iter().filter_map(|contract| match contract {
            Contract::Import { id, case } => Some((id.as_str(), case.as_ref())),
            _ => None,
        })
    }

    pub fn hook_contracts(&self) -> impl Iterator<Item = (&str, &crate::HookCase)> {
        self.contracts.iter().filter_map(|contract| match contract {
            Contract::Hook { id, case } => Some((id.as_str(), case.as_ref())),
            _ => None,
        })
    }

    pub fn enrichment_contracts(&self) -> impl Iterator<Item = (&str, &crate::EnrichmentCase)> {
        self.contracts.iter().filter_map(|contract| match contract {
            Contract::Enrichment { id, case } => Some((id.as_str(), case.as_ref())),
            _ => None,
        })
    }

    pub fn tool_contracts(&self) -> impl Iterator<Item = (&str, &crate::ToolCase)> {
        self.contracts.iter().filter_map(|contract| match contract {
            Contract::Tool { id, case } => Some((id.as_str(), case.as_ref())),
            _ => None,
        })
    }

    pub fn event_contracts(&self) -> impl Iterator<Item = (&str, &crate::EventCase)> {
        self.contracts.iter().filter_map(|contract| match contract {
            Contract::Event { id, case } => Some((id.as_str(), case.as_ref())),
            _ => None,
        })
    }

    pub fn service_contracts(&self) -> impl Iterator<Item = (&str, &crate::ServiceCase)> {
        self.contracts.iter().filter_map(|contract| match contract {
            Contract::Service { id, case } => Some((id.as_str(), case.as_ref())),
            _ => None,
        })
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_PACKAGE_BYTES {
            return Err("package over 256 KB".into());
        }
        let package: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        package.validate()?;
        Ok(package)
    }

    /// Check the package against the identity of its active or archived revision.
    pub fn parse_revision(bytes: &[u8], id: &str, version: Option<&str>) -> Result<Self, String> {
        let package = Self::parse(bytes)?;
        if package.manifest.id != id
            || version.is_some_and(|version| package.manifest.version != version)
        {
            return Err("package identity does not match revision".into());
        }
        Ok(package)
    }

    pub fn encode(&self) -> Result<String, String> {
        self.validate()?;
        let encoded = serde_json::to_string(self).map_err(|e| e.to_string())?;
        if encoded.len() > MAX_PACKAGE_BYTES {
            return Err("package over 256 KB".into());
        }
        Ok(encoded)
    }

    fn validate(&self) -> Result<(), String> {
        if self.is_native_module() {
            self.manifest.check().map_err(|e| e.to_string())?;
            if self.manifest.slots.is_empty()
                || self.manifest.slots.iter().any(|slot| {
                    !matches!(
                        slot,
                        Slot::ExtensionPage
                            | Slot::TodayCards
                            | Slot::ReviewSections
                            | Slot::AccountDetails
                            | Slot::HoldingDetails
                    )
                })
                || self.manifest.importer.is_some()
                || self.manifest.import_committed
                || self.manifest.statement_enricher
                || !self.manifest.tools.is_empty()
                || !self.manifest.subscriptions.is_empty()
                || !self.manifest.services.is_empty()
                || !self.manifest.model_tasks.is_empty()
                || !self.manifest.file_tasks.is_empty()
                || !self.manifest.source_tasks.is_empty()
                || self
                    .manifest
                    .dependencies
                    .iter()
                    .any(|dependency| !dependency.services.is_empty())
                || !self.contracts.is_empty()
            {
                return Err("native modules currently declare page or supported contribution components only".into());
            }
            if self.script.trim().is_empty() || self.script.len() > 128 * 1024 {
                return Err(
                    "native module must contain 1–128 KB of compiled ES module source".into(),
                );
            }
            return Ok(());
        }
        if self.format != PACKAGE_FORMAT {
            return Err(format!("unsupported NWX format {}", self.format));
        }
        let mut ids = std::collections::HashSet::new();
        for contract in &self.contracts {
            let id = contract.id();
            if !valid_contract_id(id) {
                return Err(format!("invalid contract ID {id:?}"));
            }
            if !ids.insert(id) {
                return Err(format!("duplicate contract ID {id:?}"));
            }
        }
        self.manifest.check().map_err(|e| e.to_string())?;
        if self.script.len() > 128 * 1024 {
            return Err("script over 128 KB".into());
        }
        if (self.manifest.slots.is_empty()
            && self.manifest.importer.is_none()
            && !self.manifest.import_committed
            && !self.manifest.statement_enricher
            && self.manifest.tools.is_empty()
            && self.manifest.subscriptions.is_empty()
            && self.manifest.services.is_empty())
            != self.script.trim().is_empty()
        {
            return Err("script is required for declared script slots only".into());
        }
        if let Some(importer) = &self.manifest.importer {
            if self.import_contracts().next().is_none() || self.import_contracts().count() > 4 {
                return Err("an importer requires one to four sample contracts".into());
            }
            for (id, sample) in self.import_contracts() {
                check_case(id, || {
                    sample.file.check(importer)?;
                    sample.expected.check_file(&sample.file)?;
                    Ok(())
                })?;
            }
        } else if let Some((id, _)) = self.import_contracts().next() {
            return Err(format!("contract {id}: import sample requires an importer"));
        }
        if !self.manifest.import_committed
            && let Some((id, _)) = self.hook_contracts().next()
        {
            return Err(format!(
                "contract {id}: hook contract not declared in manifest"
            ));
        }
        if self.manifest.import_committed == self.hook_contracts().next().is_none()
            || self.hook_contracts().count() > 4
        {
            return Err("an import hook requires one to four sample contracts".into());
        }
        for (id, sample) in self.hook_contracts() {
            check_case(id, || {
                sample.input.check()?;
                sample.expected.check(&sample.input.storage)?;
                Ok(())
            })?;
        }
        if !self.manifest.statement_enricher
            && let Some((id, _)) = self.enrichment_contracts().next()
        {
            return Err(format!(
                "contract {id}: enrichment contract not declared in manifest"
            ));
        }
        if self.manifest.statement_enricher == self.enrichment_contracts().next().is_none()
            || self.enrichment_contracts().count() > 4
        {
            return Err("a statement enricher requires one to four sample contracts".into());
        }
        for (id, sample) in self.enrichment_contracts() {
            check_case(id, || {
                sample.input.check()?;
                sample.expected.check()?;
                Ok(())
            })?;
        }
        if self.tool_contracts().count() > 8
            || self.manifest.tools.iter().any(|tool| {
                !self
                    .tool_contracts()
                    .any(|(_, sample)| sample.tool_id == tool.id)
            })
        {
            return Err(
                "each assistant tool requires a sample contract, at most eight total".into(),
            );
        }
        for (id, sample) in self.tool_contracts() {
            check_case(id, || {
                if !self
                    .manifest
                    .tools
                    .iter()
                    .any(|tool| tool.id == sample.tool_id)
                    || sample.inputs.scope != crate::Scope::Today
                {
                    return Err("sample for undeclared tool or non-Today scope".into());
                }
                sample.inputs.check_state(None)?;
                validate_inputs(&self.manifest, &sample.inputs)?;
                sample.expected.check()?;
                Ok(())
            })?;
        }
        if self.event_contracts().count() > crate::MAX_EVENT_CONTRACTS
            || self.manifest.subscriptions.iter().any(|kind| {
                !self
                    .event_contracts()
                    .any(|(_, sample)| sample.event.kind() == *kind)
            })
        {
            return Err(
                "each foreground subscription needs a sample contract, at most twelve total".into(),
            );
        }
        for (id, sample) in self.event_contracts() {
            check_case(id, || {
                if !self.manifest.subscriptions.contains(&sample.event.kind()) {
                    return Err("foreground sample for an undeclared subscription".into());
                }
                sample.event.check()?;
                sample.expected.check(&self.manifest)?;
                Ok(())
            })?;
        }
        if self.service_contracts().count() > crate::MAX_SERVICE_CONTRACTS
            || self.manifest.services.iter().any(|service| {
                !self
                    .service_contracts()
                    .any(|(_, sample)| sample.id == service.id && sample.version == service.version)
            })
        {
            return Err(
                "each published service needs a sample contract, at most sixteen total".into(),
            );
        }
        for (id, sample) in self.service_contracts() {
            check_case(id, || {
                let service = self
                    .manifest
                    .services
                    .iter()
                    .find(|spec| spec.id == sample.id && spec.version == sample.version)
                    .ok_or("sample for undeclared service contract")?;
                service.check_source_data(
                    self.manifest.private_data.as_ref(),
                    &sample.input,
                    sample.source.as_ref(),
                )?;
                service.check_output(&sample.expected)?;
                Ok(())
            })?;
        }
        use crate::effects::OneShotKind;
        let families = [
            !self.manifest.model_tasks.is_empty(),
            !self.manifest.file_tasks.is_empty(),
            !self.manifest.source_tasks.is_empty(),
        ];
        // Multiple semantic pages need distinct shape/action fixtures. Keep
        // the base and one-shot budgets; at most eight additional samples
        // must actually belong to another declared semantic route.
        let supplemental_routes: Vec<_> = self
            .manifest
            .entry_points
            .first()
            .map(|primary| {
                self.manifest
                    .entry_points
                    .iter()
                    .skip(1)
                    .filter(|entry| entry.route != primary.route)
                    .map(|entry| entry.route.as_str())
                    .collect()
            })
            .unwrap_or_default();
        let semantic_samples = self.view_contracts().filter(|(_, sample)| {
            sample.slot == Slot::ExtensionPage && matches!(&sample.inputs.scope, crate::Scope::Feature { route, params }
                if supplemental_routes.contains(&route.as_str()) && self.manifest.route(route, params).is_ok())
        }).count().min(8);
        let sample_limit =
            8 + 8 * families.iter().filter(|present| **present).count() + semantic_samples;
        if self.view_contracts().count() > sample_limit {
            return Err(format!("at most {sample_limit} sample contracts"));
        }
        let tasks = self
            .manifest
            .model_tasks
            .iter()
            .map(|task| (OneShotKind::Model, task.id.as_str()))
            .chain(
                self.manifest
                    .file_tasks
                    .iter()
                    .map(|task| (OneShotKind::File, task.id.as_str())),
            )
            .chain(
                self.manifest
                    .source_tasks
                    .iter()
                    .map(|task| (OneShotKind::Source, task.id.as_str())),
            );
        for (kind, task) in tasks {
            if !self.view_contracts().any(|(_, sample)| {
                if !matches!(sample.event, Some(crate::Interaction::Action { .. })) {
                    return false;
                }
                let Some(effect) = &sample.expected.effect else {
                    return false;
                };
                let Some((family, _, task_id)) = effect.one_shot() else {
                    return false;
                };
                family == kind
                    && task_id == task
                    && self
                        .view_contracts()
                        .map(|(_, sample)| sample)
                        .any(|response| {
                            response
                                .event
                                .as_ref()
                                .is_some_and(|event| effect.matches_one_shot_result(event))
                        })
            }) {
                return Err("each one-shot task needs an action request and matching synthetic result sample".into());
            }
        }
        for (id, sample) in self.view_contracts() {
            check_case(id, || {
                if !self.manifest.slots.contains(&sample.slot) {
                    return Err("sample for undeclared slot".into());
                }
                if !sample.inputs.scope.allowed_for(&self.manifest, sample.slot) {
                    return Err("sample scope must match its slot".into());
                }
                sample.inputs.check_state(Some(sample.slot))?;
                validate_inputs(&self.manifest, &sample.inputs)?;
                Outputs::parse(
                    &serde_json::to_string(&sample.expected).map_err(|e| e.to_string())?,
                    &self.manifest,
                    &self.manifest.permissions,
                    sample.slot,
                )?;
                sample.expected.check_interaction(sample.event.as_ref())?;
                sample
                    .expected
                    .check_view_context(&self.manifest, &sample.inputs)?;
                sample.expected.check_control_bindings(&sample.inputs)?;
                if let Some(event) = &sample.event {
                    event.check(
                        &self.manifest,
                        &self.manifest.permissions,
                        &sample.inputs,
                        sample.slot,
                    )?;
                }
                if let Some(effect) = &sample.expected.effect {
                    effect.check_context(
                        &self.manifest,
                        &self.manifest.permissions,
                        &sample.inputs,
                        sample.event.as_ref(),
                    )?;
                }
                Ok(())
            })?;
        }
        if let Some(spec) = &self.manifest.inputs.health {
            for kind in &spec.series {
                if !self
                    .view_contracts()
                    .map(|(_, sample)| &sample.inputs)
                    .chain(self.tool_contracts().map(|(_, sample)| &sample.inputs))
                    .any(|input| {
                        input
                            .health
                            .as_ref()
                            .is_some_and(|health| health.includes(*kind))
                    })
                    && !self.view_contracts().any(|(_, sample)| {
                        sample
                            .event
                            .as_ref()
                            .and_then(crate::Interaction::health_sample)
                            .is_some_and(|series| series.includes(*kind))
                    })
                {
                    return Err("each declared health series requires a matching sample".into());
                }
            }
        }
        if let Some(spec) = &self.manifest.inputs.health_records {
            for kind in &spec.kinds {
                if !self.view_contracts().any(|(_, sample)| {
                    sample.slot == Slot::RecordDetails
                        && sample
                            .inputs
                            .record
                            .as_ref()
                            .and_then(crate::RecordInput::health_kind)
                            == Some(*kind)
                }) {
                    return Err(
                        "each declared selected health record kind requires a matching sample"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
}

fn check_case(id: &str, check: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    check().map_err(|error| format!("contract {id}: {error}"))
}

fn validate_inputs(manifest: &Manifest, inputs: &Inputs) -> Result<(), String> {
    for (i, shared) in inputs.shared.iter().enumerate() {
        let dep = manifest
            .dependencies
            .iter()
            .find(|dep| dep.provider == shared.provider)
            .ok_or("sample for undeclared dependency")?;
        if inputs.shared[..i]
            .iter()
            .any(|old| old.provider == shared.provider)
        {
            return Err("duplicate shared sample".into());
        }
        shared.check(dep)?;
    }
    if let Some(health) = &inputs.health {
        let spec = manifest
            .inputs
            .health
            .as_ref()
            .filter(|_| inputs.scope.allows_health_series())
            .ok_or("sample health series require a declared non-object scope")?;
        health.check_sample(spec)?;
    }
    if let Some(record) = &inputs.record
        && !record.allowed(
            manifest,
            &inputs.scope,
            &inputs.today,
            &manifest.permissions,
            None,
            &inputs.shared,
        )
    {
        return Err(
            "sample selected record does not match its declared scope, kind or date".into(),
        );
    }
    if serde_json::to_vec(&inputs.storage)
        .map_err(|e| e.to_string())?
        .len()
        > crate::MAX_STORAGE
    {
        return Err("sample storage over 64 KB".into());
    }
    Ok(())
}

#[cfg(test)]
impl Package {
    pub(crate) fn view_case(&self, index: usize) -> &ViewCase {
        self.view_contracts().nth(index).unwrap().1
    }

    pub(crate) fn view_case_mut(&mut self, index: usize) -> &mut ViewCase {
        self.contracts
            .iter_mut()
            .filter_map(|contract| match contract {
                Contract::View { case, .. } => Some(case.as_mut()),
                _ => None,
            })
            .nth(index)
            .unwrap()
    }

    pub(crate) fn push_view_case(&mut self, case: ViewCase) {
        self.contracts.push(Contract::View {
            id: format!("extra-view-{}", self.contracts.len()),
            case: Box::new(case),
        });
    }

    pub(crate) fn resize_view_cases(&mut self, size: usize) {
        while self.contracts.len() < size {
            self.push_view_case(self.view_case(0).clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn native_page_package_uses_module_source_not_view_contracts() {
        let valid = json!({
            "format": 2,
            "manifest": {"id":"native-page","name":"Native page","version":"1","api":"2","slots":["extension-page"]},
            "script":"export function Page() {}",
            "contracts": []
        });
        let parse = |body: &serde_json::Value| Package::parse(body.to_string().as_bytes());
        let package = parse(&valid).unwrap();
        assert!(package.is_native_module());
        assert_eq!(
            Package::parse(package.encode().unwrap().as_bytes()).unwrap(),
            package
        );
        let mut unsupported = valid.clone();
        unsupported["manifest"]["slots"] = json!(["today-cards"]);
        unsupported["script"] = json!("export function Contribution() {}");
        assert!(parse(&unsupported).is_ok());
        unsupported["manifest"]["slots"] = json!(["settings"]);
        assert!(parse(&unsupported).is_err());
        let mut empty = valid;
        empty["script"] = json!("");
        assert!(parse(&empty).is_err());
    }

    #[test]
    fn package_format_roundtrips_and_rejects_unknown_fields_or_permissions() {
        let bundle = br#"{
            "format":1,"manifest":{"id":"hello","name":"Hello","version":"1.0.0","api":"2","slots":["today-cards"]},
            "script":"function handle() { return {}; }",
            "contracts":[
                {"id":"package-view-1","type":"view","case":{"slot":"today-cards","inputs":{"today":"2026-12-05","storage":{}},"expected":{}}}
            ]
        }"#;
        let package = Package::parse(bundle).unwrap();
        assert_eq!(
            Package::parse_revision(bundle, "hello", None).unwrap(),
            package
        );
        assert_eq!(
            Package::parse_revision(bundle, "hello", Some("1.0.0")).unwrap(),
            package
        );
        assert!(Package::parse_revision(bundle, "another", None).is_err());
        assert!(Package::parse_revision(bundle, "hello", Some("2.0.0")).is_err());
        assert_eq!(
            Package::parse(package.encode().unwrap().as_bytes()).unwrap(),
            package
        );
        let mut json: serde_json::Value = serde_json::from_slice(bundle).unwrap();
        json["manifest"]["permissions"] = serde_json::json!(["network"]);
        assert!(Package::parse(json.to_string().as_bytes()).is_err());
        let mut json: serde_json::Value = serde_json::from_slice(bundle).unwrap();
        json["contracts"][0]["case"]["expected"]["facts"] =
            serde_json::json!([{"id":"x","label":"Count","value":1}]);
        assert!(Package::parse(json.to_string().as_bytes()).is_err());
    }

    #[test]
    fn rejects_legacy_envelopes_unknown_fields_versions_and_bad_contract_ids() {
        let original = json!({
            "format": 1,
            "manifest": {"id":"hello","name":"Hello","version":"1.0.0","api":"2","slots":["today-cards"]},
            "script":"function handle() { return {}; }",
            "contracts":[{"id":"today-default","type":"view","case":{
                "slot":"today-cards","inputs":{"today":"2026-12-05","storage":{}},"expected":{}}}]
        });
        let parse = |value: &serde_json::Value| Package::parse(value.to_string().as_bytes());
        assert!(parse(&original).is_ok());
        for field in ["format", "contracts"] {
            let mut missing = original.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(parse(&missing).is_err(), "missing {field}");
        }
        let mut legacy = original.clone();
        legacy["samples"] = json!([]);
        assert!(parse(&legacy).is_err());
        let mut unknown_format = original.clone();
        unknown_format["format"] = json!(3);
        assert_eq!(
            parse(&unknown_format).unwrap_err(),
            "unsupported NWX format 3"
        );
        let mut unknown_kind = original.clone();
        unknown_kind["contracts"][0]["type"] = json!("unknown");
        assert!(parse(&unknown_kind).is_err());
        let mut unknown_field = original.clone();
        unknown_field["contracts"][0]["note"] = json!("extra");
        assert!(parse(&unknown_field).is_err());
        let mut unknown_case_field = original.clone();
        unknown_case_field["contracts"][0]["case"]["note"] = json!("extra");
        assert!(parse(&unknown_case_field).is_err());
        for id in [
            "",
            "a-",
            "-a",
            "1-a",
            "a--b",
            "a_b",
            "A",
            "中文",
            &"a".repeat(65),
        ] {
            let mut bad = original.clone();
            bad["contracts"][0]["id"] = json!(id);
            assert!(
                parse(&bad).unwrap_err().contains("invalid contract ID"),
                "{id}"
            );
        }
        let mut repeat = original.clone();
        repeat["contracts"]
            .as_array_mut()
            .unwrap()
            .push(original["contracts"][0].clone());
        assert!(
            parse(&repeat)
                .unwrap_err()
                .contains("duplicate contract ID \"today-default\"")
        );
        let mut invalid = original;
        invalid["contracts"][0]["case"]["slot"] = json!("extension-page");
        assert!(
            parse(&invalid)
                .unwrap_err()
                .contains("contract today-default:")
        );
    }

    fn view_contracts(samples: Vec<serde_json::Value>) -> serde_json::Value {
        json!(
            samples
                .into_iter()
                .enumerate()
                .map(|(index, case)| {
                    json!({"id":format!("view-{index}"),"type":"view","case":case})
                })
                .collect::<Vec<_>>()
        )
    }

    #[test]
    fn additional_semantic_sample_budget_is_bounded_and_scope_specific() {
        let primary = json!({"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"feature","route":"valuation","params":{"security":"","currency":"USD","section":"rates"}},"storage":{}},"expected":{}});
        let additional = json!({"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"feature","route":"historical-rate","params":{"currency":"USD","from":"2026-11-01","to":"2026-12-05"}},"storage":{}},"expected":{}});
        let own_page = json!({"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"feature","route":"other","params":{}},"storage":{}},"expected":{}});
        let mut package = json!({
            "format":1,"manifest":{"id":"valuation","name":"Valuation","version":"1","api":"2","slots":["extension-page"],"permissions":["read-valuation-records"],"routes":[
                {"id":"valuation","title":"Valuation","params":{"security":"text","currency":"text","section":"text"}},
                {"id":"historical-rate","title":"Historical rate","params":{"currency":"text","from":"day","to":"day"}},
                {"id":"other","title":"Other","params":{}}
            ],"entry_points":[{"kind":"valuation-maintenance","route":"valuation"},{"kind":"historical-rate","route":"historical-rate"}]},
            "script":"function handle() { return {}; }"
        });
        for (base, scoped, extra, accepted) in [
            (8, 0, 0, true),
            (8, 8, 0, true),
            (8, 1, 0, true),
            (9, 7, 0, false),
            (8, 9, 0, false),
            (8, 0, 1, false),
            (7, 1, 1, true),
        ] {
            let samples: Vec<_> = std::iter::repeat_n(primary.clone(), base)
                .chain(std::iter::repeat_n(additional.clone(), scoped))
                .chain(std::iter::repeat_n(own_page.clone(), extra))
                .collect();
            package["contracts"] = view_contracts(samples);
            assert_eq!(
                Package::parse(package.to_string().as_bytes()).is_ok(),
                accepted,
                "base {base}, supplemental {scoped}, own page {extra}"
            );
        }
        package["contracts"] = view_contracts(
            std::iter::repeat_n(primary, 8)
                .chain([{
                    let mut wrong = additional;
                    wrong["inputs"]["scope"]["params"]["currency"] = json!("CNY");
                    wrong
                }])
                .collect::<Vec<_>>(),
        );
        assert!(Package::parse(package.to_string().as_bytes()).is_err());
    }
}
