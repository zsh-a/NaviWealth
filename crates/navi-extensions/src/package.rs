//! The portable .nwx package. Sample contracts use only the packaged example data.

use serde::{Deserialize, Serialize};

use crate::{Inputs, Manifest, Outputs, Slot};

pub const MAX_PACKAGE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub manifest: Manifest,
    pub script: String,
    #[serde(default)]
    pub samples: Vec<Sample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub import_samples: Vec<crate::ImportSample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hook_samples: Vec<crate::HookSample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enrichment_samples: Vec<crate::EnrichmentSample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_samples: Vec<crate::ToolSample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_samples: Vec<crate::ForegroundSample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub service_samples: Vec<crate::ServiceSample>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub slot: Slot,
    pub inputs: Inputs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<crate::Interaction>,
    pub expected: Outputs,
}

impl Package {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_PACKAGE_BYTES {
            return Err("package over 256 KB".into());
        }
        let package: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        package.validate()?;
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
            if self.import_samples.is_empty() || self.import_samples.len() > 4 {
                return Err("an importer requires one to four sample contracts".into());
            }
            for sample in &self.import_samples {
                sample.file.check(importer)?;
                sample.expected.check_file(&sample.file)?;
            }
        } else if !self.import_samples.is_empty() {
            return Err("import sample requires an importer".into());
        }
        if self.manifest.import_committed == self.hook_samples.is_empty()
            || self.hook_samples.len() > 4
        {
            return Err("an import hook requires one to four sample contracts".into());
        }
        for sample in &self.hook_samples {
            sample.input.check()?;
            sample.expected.check(&sample.input.storage)?;
        }
        if self.manifest.statement_enricher == self.enrichment_samples.is_empty()
            || self.enrichment_samples.len() > 4
        {
            return Err("a statement enricher requires one to four sample contracts".into());
        }
        for sample in &self.enrichment_samples {
            sample.input.check()?;
            sample.expected.check()?;
        }
        if self.tool_samples.len() > 8
            || self.manifest.tools.iter().any(|tool| {
                !self
                    .tool_samples
                    .iter()
                    .any(|sample| sample.tool_id == tool.id)
            })
        {
            return Err(
                "each assistant tool requires a sample contract, at most eight total".into(),
            );
        }
        for sample in &self.tool_samples {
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
        }
        if self.event_samples.len() > crate::MAX_FOREGROUND_SAMPLES
            || self.manifest.subscriptions.iter().any(|kind| {
                !self
                    .event_samples
                    .iter()
                    .any(|sample| sample.event.kind() == *kind)
            })
        {
            return Err(
                "each foreground subscription needs a sample contract, at most twelve total".into(),
            );
        }
        for sample in &self.event_samples {
            if !self.manifest.subscriptions.contains(&sample.event.kind()) {
                return Err("foreground sample for an undeclared subscription".into());
            }
            sample.event.check()?;
            sample.expected.check(&self.manifest)?;
        }
        if self.service_samples.len() > crate::MAX_SERVICE_SAMPLES
            || self.manifest.services.iter().any(|service| {
                !self
                    .service_samples
                    .iter()
                    .any(|sample| sample.id == service.id && sample.version == service.version)
            })
        {
            return Err(
                "each published service needs a sample contract, at most sixteen total".into(),
            );
        }
        for sample in &self.service_samples {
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
        let semantic_samples = self.samples.iter().filter(|sample| {
            sample.slot == Slot::ExtensionPage && matches!(&sample.inputs.scope, crate::Scope::Feature { route, params }
                if supplemental_routes.contains(&route.as_str()) && self.manifest.route(route, params).is_ok())
        }).count().min(8);
        let sample_limit =
            8 + 8 * families.iter().filter(|present| **present).count() + semantic_samples;
        if self.samples.len() > sample_limit {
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
            if !self.samples.iter().any(|sample| {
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
                    && self.samples.iter().any(|response| {
                        response
                            .event
                            .as_ref()
                            .is_some_and(|event| effect.matches_one_shot_result(event))
                    })
            }) {
                return Err("each one-shot task needs an action request and matching synthetic result sample".into());
            }
        }
        for sample in &self.samples {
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
        }
        if let Some(spec) = &self.manifest.inputs.health {
            for kind in &spec.series {
                if !self
                    .samples
                    .iter()
                    .map(|sample| &sample.inputs)
                    .chain(self.tool_samples.iter().map(|sample| &sample.inputs))
                    .any(|input| {
                        input
                            .health
                            .as_ref()
                            .is_some_and(|health| health.includes(*kind))
                    })
                    && !self.samples.iter().any(|sample| {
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
                if !self.samples.iter().any(|sample| {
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
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn package_format_roundtrips_and_rejects_unknown_fields_or_permissions() {
        let bundle = br#"{
            "manifest":{"id":"hello","name":"Hello","version":"1.0.0","api":"2","slots":["today-cards"]},
            "script":"function handle() { return {}; }",
            "samples":[{"slot":"today-cards","inputs":{"today":"2026-12-05","storage":{}},"expected":{}}]
        }"#;
        let package = Package::parse(bundle).unwrap();
        assert_eq!(
            Package::parse(package.encode().unwrap().as_bytes()).unwrap(),
            package
        );
        let mut json: serde_json::Value = serde_json::from_slice(bundle).unwrap();
        json["manifest"]["permissions"] = serde_json::json!(["network"]);
        assert!(Package::parse(json.to_string().as_bytes()).is_err());
        let mut json: serde_json::Value = serde_json::from_slice(bundle).unwrap();
        json["samples"][0]["expected"]["facts"] =
            serde_json::json!([{"id":"x","label":"Count","value":1}]);
        assert!(Package::parse(json.to_string().as_bytes()).is_err());
    }

    #[test]
    fn additional_semantic_sample_budget_is_bounded_and_scope_specific() {
        let primary = json!({"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"feature","route":"valuation","params":{"security":"","currency":"USD","section":"rates"}},"storage":{}},"expected":{}});
        let additional = json!({"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"feature","route":"historical-rate","params":{"currency":"USD","from":"2026-11-01","to":"2026-12-05"}},"storage":{}},"expected":{}});
        let own_page = json!({"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"feature","route":"other","params":{}},"storage":{}},"expected":{}});
        let mut package = json!({
            "manifest":{"id":"valuation","name":"Valuation","version":"1","api":"2","slots":["extension-page"],"permissions":["read-valuation-records"],"routes":[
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
            package["samples"] = json!(samples);
            assert_eq!(
                Package::parse(package.to_string().as_bytes()).is_ok(),
                accepted,
                "base {base}, supplemental {scoped}, own page {extra}"
            );
        }
        package["samples"] = json!(
            std::iter::repeat_n(primary, 8)
                .chain([{
                    let mut wrong = additional;
                    wrong["inputs"]["scope"]["params"]["currency"] = json!("CNY");
                    wrong
                }])
                .collect::<Vec<_>>()
        );
        assert!(Package::parse(package.to_string().as_bytes()).is_err());
    }
}
