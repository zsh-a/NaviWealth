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
    use crate::{Package, Slot};
    use serde_json::json;

    pub(crate) fn package() -> Package {
        let source = json!({
            "format":2,"manifest":{
                "id":"source-test","name":"Source","version":"1","api":"2",
                "slots":["extension-page"],"permissions":["source-tasks"],
                "source_tasks":[{"id":"search","label":"Search","source":"public-search"}]
            },
            "script":"export function Page() {}",
            "contracts":[]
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
        pkg.script.clear();
        assert!(pkg.encode().is_err());
    }
}
