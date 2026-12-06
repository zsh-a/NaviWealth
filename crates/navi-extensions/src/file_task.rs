//! A bounded, owner-picked UTF-8 file. Neither a path nor a file handle
//! crosses the extension boundary.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::valid_extension_id;

pub const MAX_FILE_TASKS: usize = 4;
pub const MAX_TEXT_FILE_BYTES: u32 = 65_536;
const EXTENSIONS: [&str; 5] = ["txt", "csv", "tsv", "json", "md"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileTask {
    pub id: String,
    pub label: String,
    pub extensions: Vec<String>,
    pub max_bytes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextFile {
    pub name: String,
    pub text: String,
}

impl FileTask {
    pub fn check(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        if !valid_extension_id(&self.id)
            || self.label.trim().is_empty()
            || self.label.chars().count() > 80
            || self.label.chars().any(char::is_control)
            || !(1..=MAX_TEXT_FILE_BYTES).contains(&self.max_bytes)
            || self.extensions.is_empty()
            || self.extensions.len() > EXTENSIONS.len()
            || self
                .extensions
                .iter()
                .any(|ext| !EXTENSIONS.contains(&ext.as_str()) || !seen.insert(ext))
        {
            return Err("invalid file task identity, extension list or byte bound".into());
        }
        Ok(())
    }

    pub fn check_file(&self, file: &TextFile) -> Result<(), String> {
        if file.name.is_empty()
            || file.name.chars().count() > 160
            || file
                .name
                .chars()
                .any(|c| matches!(c, '/' | '\\') || c.is_control())
            || !file.name.rsplit_once('.').is_some_and(|(stem, extension)| {
                !stem.is_empty()
                    && self
                        .extensions
                        .iter()
                        .any(|allowed| allowed.eq_ignore_ascii_case(extension))
            })
            || file.text.len() > self.max_bytes as usize
            || file
                .text
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
        {
            return Err("invalid text file basename, suffix, content or byte limit".into());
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
                "id":"file-test","name":"File","version":"1","api":"2",
                "slots":["extension-page"],"permissions":["file-tasks"],
                "file_tasks":[{"id":"inspect","label":"Inspect","extensions":["csv","txt"],"max_bytes":65536}]
            },
            "script":r#"
                function handle({slot,api}) {
                    const event=api.event;
                    if (event?.type==='file-result') {
                        if (event.file.text==='again') return {effect:{type:'file',id:'read',task:'inspect'}};
                        if (event.file.text==='write') return {storage:{file:event.file.text}};
                        return {views:[{slot,view:{type:'text',text:event.file.name+':'+Object.isFrozen(event.file)}}],
                            state:{text:event.file.text}};
                    }
                    if (event?.type==='action'||api.state.automatic)
                        return {effect:{type:'file',id:'read',task:'inspect'}};
                    return {views:[{slot,view:{type:'button',label:'Read',action:'start'}}]};
                }"#,
            "contracts":[
                {"id":"file-task-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                    "event":{"type":"action","id":"start"},
                    "expected":{"effect":{"type":"file","id":"read","task":"inspect"}}}},
                {"id":"file-task-view-2","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                    "event":{"type":"file-result","id":"read","task":"inspect","file":{"name":"Example.CSV","text":"a,b\r\n1,2"}},
                    "expected":{"views":[{"slot":"extension-page","view":{"type":"text","text":"Example.CSV:true"}}],"state":{"text":"a,b\r\n1,2"}}}}
            ]
        });
        Package::parse(source.to_string().as_bytes()).unwrap()
    }

    fn file(name: &str, text: &str) -> TextFile {
        TextFile {
            name: name.into(),
            text: text.into(),
        }
    }

    #[test]
    fn declared_file_suffix_and_utf8_byte_bounds_are_exact() {
        let task = &package().manifest.file_tasks[0];
        for good in [
            file("notes.CsV", "\u{feff}日期\t数值\r\n"),
            file("a.TXT", ""),
            file("a.txt", &"x".repeat(65_536)),
            file("a.txt", &format!("{}x", "界".repeat(21_845))),
            file(&format!("{}.txt", "一".repeat(156)), "ok"),
        ] {
            assert!(task.check_file(&good).is_ok(), "{:?}", good.name);
        }
        for bad in [
            file("", ""),
            file("folder/notes.csv", ""),
            file("folder\\notes.txt", ""),
            file("notes.csv\n", ""),
            file(".csv", ""),
            file("notes.csv.zip", ""),
            file("notes.json", ""),
            file(&format!("{}.txt", "一".repeat(157)), ""),
            file("notes.txt", "\0"),
            file("notes.txt", "\u{0085}"),
            file("notes.csv", &"界".repeat(21_846)),
        ] {
            assert!(task.check_file(&bad).is_err(), "{:?}", bad.name);
        }
        let mut short = task.clone();
        short.max_bytes = 3;
        assert!(short.check_file(&file("a.txt", "界")).is_ok());
        assert!(short.check_file(&file("a.txt", "界x")).is_err());
    }

    #[test]
    fn manifest_and_matching_sample_pairs_are_required_for_each_one_shot_kind() {
        for extensions in [
            vec![],
            vec!["CSV".into()],
            vec!["csv".into(), "csv".into()],
            vec!["pdf".into()],
        ] {
            let mut pkg = package();
            pkg.manifest.file_tasks[0].extensions = extensions;
            assert!(pkg.manifest.check().is_err());
        }
        for bytes in [0, 65_537] {
            let mut pkg = package();
            pkg.manifest.file_tasks[0].max_bytes = bytes;
            assert!(pkg.manifest.check().is_err());
        }
        let mut pkg = package();
        pkg.manifest.permissions.clear();
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest.slots = vec![Slot::RecordDetails];
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.manifest
            .file_tasks
            .push(pkg.manifest.file_tasks[0].clone());
        assert!(pkg.manifest.check().is_err());
        let mut pkg = package();
        pkg.contracts.pop();
        assert!(pkg.encode().is_err());
        let mut pkg = package();
        if let Some(Interaction::FileResult { id, .. }) = &mut pkg.view_case_mut(1).event {
            *id = "other".into();
        }
        assert!(pkg.encode().is_err());
        let mut pkg = crate::model_task::tests::package();
        if let Some(Interaction::ModelResult { id, .. }) = &mut pkg.view_case_mut(1).event {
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
        pkg.manifest.permissions.push(Permission::ModelTasks);
        pkg.manifest.model_tasks = model.manifest.model_tasks;
        pkg.contracts.extend(model.contracts);
        pkg.resize_view_cases(24);
        assert!(pkg.encode().is_ok());
        pkg.push_view_case(pkg.view_case(0).clone());
        assert!(pkg.encode().is_err());
    }

    #[test]
    fn one_shot_file_grant_scope_and_terminal_output_are_enforced() {
        let pkg = package();
        let manifest = &pkg.manifest;
        let request = pkg.view_case(0);
        let result = pkg.view_case(1);
        let effect = request.expected.effect.as_ref().unwrap();
        let event = result.event.as_ref().unwrap();
        let grants = [Permission::FileTasks];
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
        let bad = Effect::File {
            id: "read".into(),
            task: "unknown".into(),
        };
        assert!(
            bad.check_context(manifest, &grants, &request.inputs, request.event.as_ref())
                .is_err()
        );
        let mut invalid = pkg.clone();
        invalid.view_case_mut(1).expected.effect = Some(bad);
        assert!(invalid.encode().is_err());
        let mut invalid = pkg.clone();
        invalid.view_case_mut(1).expected.storage = Some(Default::default());
        assert!(invalid.encode().is_err());
        let mut invalid = pkg;
        if let Some(Interaction::FileResult { file, .. }) = &mut invalid.view_case_mut(1).event {
            file.name = "../secret.csv".into();
        }
        assert!(invalid.encode().is_err());
    }
}
