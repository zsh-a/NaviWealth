//! A checked read-only request to a fixed host source and its bounded result.
//! URLs are returned as inert text; extensions never receive network access.

use serde::{Deserialize, Serialize};

use crate::valid_extension_id;

pub const MAX_SOURCE_TASKS: usize = 4;
pub const MAX_SOURCE_HITS: usize = 5;
pub const MAX_SOURCE_RESULT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    PublicSearch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceTask {
    pub id: String,
    pub label: String,
    pub source: SourceKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceInput {
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceResult {
    pub query: String,
    pub results: Vec<SearchHit>,
    pub truncated: bool,
}

fn check_query(query: &str) -> Result<(), String> {
    if query.is_empty()
        || query.trim() != query
        || query.chars().count() > 160
        || query.chars().any(char::is_control)
    {
        return Err("invalid source search query".into());
    }
    Ok(())
}

impl SourceTask {
    pub fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.id)
            || self.label.trim().is_empty()
            || self.label.chars().count() > 80
            || self.label.chars().any(char::is_control)
        {
            return Err("invalid source task identity or label".into());
        }
        Ok(())
    }

    pub fn check_input(&self, input: &SourceInput) -> Result<(), String> {
        match self.source {
            SourceKind::PublicSearch => check_query(&input.query),
        }
    }

    pub fn check_result(&self, value: &SourceResult) -> Result<(), String> {
        match self.source {
            SourceKind::PublicSearch => check_query(&value.query)?,
        }
        if value.results.len() > MAX_SOURCE_HITS
            || value.results.iter().any(|hit| {
                hit.title.chars().count() > 160
                    || hit.snippet.chars().count() > 160
                    || hit.title.chars().any(char::is_control)
                    || hit.snippet.chars().any(char::is_control)
                    || hit.url.len() > 2048
                    || hit.url.chars().any(char::is_control)
                    || !hit
                        .url
                        .strip_prefix("https://")
                        .or_else(|| hit.url.strip_prefix("http://"))
                        .is_some_and(|rest| !rest.is_empty())
            })
            || serde_json::to_vec(value).map_or(true, |bytes| bytes.len() > MAX_SOURCE_RESULT_BYTES)
        {
            return Err("source result exceeds hit, text, URL or byte bounds".into());
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Effect, Interaction, Package, Permission, Scope, Slot};
    use serde_json::json;

    pub(crate) fn package() -> Package {
        let source = json!({
            "format":1,"manifest":{
                "id":"source-test","name":"Source","version":"1","api":"2",
                "slots":["extension-page"],"permissions":["source-tasks"],
                "source_tasks":[{"id":"search","label":"Search","source":"public-search"}]
            },
            "script":r#"
                function handle({slot,api}) {
                    const event=api.event;
                    if (event?.type==='source-result') {
                        if (event.value.query==='again') return {effect:{type:'source',id:'lookup',task:'search',input:{query:'Again'}}};
                        if (event.value.query==='write') return {storage:{result:event.value}};
                        return {views:[{slot,view:{type:'text',text:event.value.query+':'+Object.isFrozen(event.value)}}],
                            state:{count:event.value.results.length}};
                    }
                    if (event?.type==='action'||api.state.automatic)
                        return {effect:{type:'source',id:'lookup',task:'search',input:{query:'local history'}}};
                    return {views:[{slot,view:{type:'button',label:'Search',action:'start'}}]};
                }"#,
            "contracts":[
                {"id":"source-task-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                    "event":{"type":"action","id":"start"},
                    "expected":{"effect":{"type":"source","id":"lookup","task":"search","input":{"query":"local history"}}}}},
                {"id":"source-task-view-2","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                    "event":{"type":"source-result","id":"lookup","task":"search","value":{
                    "query":"local history","results":[{"url":"https://example.com","title":"History","snippet":""}],"truncated":false}},
                    "expected":{"views":[{"slot":"extension-page","view":{"type":"text","text":"local history:true"}}],"state":{"count":1}}}}
            ]
        });
        Package::parse(source.to_string().as_bytes()).unwrap()
    }

    fn input(query: &str) -> SourceInput {
        SourceInput {
            query: query.into(),
        }
    }

    fn result(query: &str, results: Vec<SearchHit>) -> SourceResult {
        SourceResult {
            query: query.into(),
            results,
            truncated: false,
        }
    }

    fn hit(url: &str, title: &str, snippet: &str) -> SearchHit {
        SearchHit {
            url: url.into(),
            title: title.into(),
            snippet: snippet.into(),
        }
    }

    #[test]
    fn search_query_hit_and_aggregate_byte_bounds_are_exact() {
        let task = &package().manifest.source_tasks[0];
        assert!(task.check_input(&input(&"界".repeat(160))).is_ok());
        assert!(task.check_input(&input("A phrase")).is_ok());
        for bad in ["", " abc", "abc ", "abc\nxyz", "abc\0", &"界".repeat(161)] {
            assert!(task.check_input(&input(bad)).is_err());
            assert!(task.check_result(&result(bad, vec![])).is_err());
        }
        assert!(task.check_result(&result("query", vec![])).is_ok());
        let valid = hit("http://example.com", "", "");
        assert!(
            task.check_result(&result("query", vec![valid.clone(); 5]))
                .is_ok()
        );
        assert!(task.check_result(&result("query", vec![valid; 6])).is_err());
        for bad in [
            hit("http://", "", ""),
            hit("file:///example", "", ""),
            hit("https://example.com\n", "", ""),
            hit(&format!("https://example.com/{}", "a".repeat(2048)), "", ""),
            hit("https://example.com", &"界".repeat(161), ""),
            hit("https://example.com", "line\nbreak", ""),
            hit("https://example.com", "", "line\tbreak"),
            hit("https://example.com", "", &"界".repeat(161)),
        ] {
            assert!(task.check_result(&result("query", vec![bad])).is_err());
        }
        let url = format!("https://{}", "x".repeat(2048 - "https://".len()));
        let wide = hit(&url, &"🌿".repeat(160), &"🌿".repeat(160));
        assert!(
            task.check_result(&result("query", vec![wide.clone()]))
                .is_ok()
        );
        assert!(task.check_result(&result("query", vec![wide; 5])).is_err());
    }

    #[test]
    fn declarations_and_query_matched_samples_are_required() {
        assert!(
            serde_json::from_value::<SourceTask>(
                json!({"id":"query","label":"Query","source":"arbitrary-http"})
            )
            .is_err()
        );
        let mut pkg = package();
        pkg.manifest.permissions.clear();
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest.slots = vec![Slot::RecordDetails];
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest
            .source_tasks
            .push(pkg.manifest.source_tasks[0].clone());
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest.source_tasks[0].label.clear();
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.contracts.pop();
        assert!(pkg.encode().is_err());
        let mut pkg = package();
        if let Some(Interaction::SourceResult { value, .. }) = &mut pkg.view_case_mut(1).event {
            value.query = "another valid query".into();
        }
        assert!(pkg.encode().is_err());
        let mut pkg = package();
        if let Some(Interaction::SourceResult { id, .. }) = &mut pkg.view_case_mut(1).event {
            *id = "other".into();
        }
        assert!(pkg.encode().is_err());
        let mut pkg = package();
        pkg.resize_view_cases(16);
        assert!(pkg.encode().is_ok());
        pkg.push_view_case(pkg.view_case(0).clone());
        assert!(pkg.encode().is_err());
        let mut pkg = package();
        let model = crate::model_task::tests::package();
        let file = crate::file_task::tests::package();
        pkg.manifest
            .permissions
            .extend([Permission::ModelTasks, Permission::FileTasks]);
        pkg.manifest.model_tasks = model.manifest.model_tasks;
        pkg.manifest.file_tasks = file.manifest.file_tasks;
        pkg.contracts.extend(model.contracts);
        pkg.contracts.extend(file.contracts);
        pkg.resize_view_cases(32);
        assert!(pkg.encode().is_ok());
        pkg.push_view_case(pkg.view_case(0).clone());
        assert!(pkg.encode().is_err());
    }

    #[test]
    fn source_grant_scope_and_terminal_output_are_enforced() {
        let pkg = package();
        let manifest = &pkg.manifest;
        let request = pkg.view_case(0);
        let result = pkg.view_case(1);
        let effect = request.expected.effect.as_ref().unwrap();
        let event = result.event.as_ref().unwrap();
        let grants = [Permission::SourceTasks];
        assert!(
            effect
                .check_context(manifest, &grants, &request.inputs, request.event.as_ref())
                .is_ok()
        );
        assert!(
            effect
                .check_context(manifest, &[], &request.inputs, request.event.as_ref())
                .is_err()
        );
        assert!(
            effect
                .check_context(manifest, &grants, &request.inputs, None)
                .is_err()
        );
        assert!(
            effect
                .check_context(manifest, &grants, &request.inputs, Some(event))
                .is_err()
        );
        let mut inputs = request.inputs.clone();
        inputs.scope = Scope::Account {
            id: "account".into(),
        };
        assert!(
            effect
                .check_context(manifest, &grants, &inputs, request.event.as_ref())
                .is_err()
        );
        assert!(
            event
                .check(manifest, &grants, &result.inputs, Slot::ExtensionPage)
                .is_ok()
        );
        assert!(
            event
                .check(manifest, &[], &result.inputs, Slot::ExtensionPage)
                .is_err()
        );
        assert!(
            event
                .check(manifest, &grants, &result.inputs, Slot::AccountDetails)
                .is_err()
        );
        for output in [
            json!({"storage":{}}),
            json!({"state":{}}),
            json!({"views":[{"slot":"extension-page","view":{"type":"text","text":"extra"}}]}),
        ] {
            let mut output = output.as_object().unwrap().clone();
            output.insert("effect".into(), serde_json::to_value(effect).unwrap());
            assert!(
                crate::Outputs::parse(
                    &json!(output).to_string(),
                    manifest,
                    &grants,
                    Slot::ExtensionPage
                )
                .is_err()
            );
        }
        let bad = Effect::Source {
            id: "lookup".into(),
            task: "unknown".into(),
            input: input("abc"),
        };
        assert!(
            bad.check_context(manifest, &grants, &request.inputs, request.event.as_ref())
                .is_err()
        );
        let mut invalid = pkg.clone();
        invalid.view_case_mut(1).expected.storage = Some(Default::default());
        assert!(invalid.encode().is_err());
        let mut invalid = pkg;
        invalid.view_case_mut(1).expected.effect = Some(bad);
        assert!(invalid.encode().is_err());
    }
}
