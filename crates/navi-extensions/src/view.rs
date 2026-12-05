//! Slots (where extensions may contribute) and the view vocabulary the app renders with its own
//! components. Views are data: unknown node types and fields are rejected, and strings are text.

use serde::{Deserialize, Serialize};

/// A place in the app an extension may contribute to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Slot {
    /// Cards on Today.
    TodayCards,
}

/// A node of an extension view. Adding a node is one variant here and one arm in the app's
/// renderer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum View {
    Card {
        title: String,
        children: Vec<View>,
    },
    Metric {
        value: String,
        #[serde(default)]
        caption: Option<String>,
    },
    List {
        items: Vec<Item>,
    },
    Text {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub title: String,
    #[serde(default)]
    pub sub: Option<String>,
    pub value: String,
}

const MAX_DEPTH: usize = 4;
const MAX_CHILDREN: usize = 24;
const MAX_TEXT: usize = 160;

impl View {
    /// Checks the bounds a well-formed view must stay within.
    pub fn check(&self) -> Result<(), String> {
        fn text(s: &str) -> Result<(), String> {
            if s.chars().count() > MAX_TEXT {
                Err(format!("text over {MAX_TEXT} characters"))
            } else {
                Ok(())
            }
        }
        fn walk(v: &View, depth: usize) -> Result<(), String> {
            if depth > MAX_DEPTH {
                return Err(format!("view nested deeper than {MAX_DEPTH}"));
            }
            match v {
                View::Card { title, children } => {
                    text(title)?;
                    if children.len() > MAX_CHILDREN {
                        return Err(format!("more than {MAX_CHILDREN} children"));
                    }
                    children.iter().try_for_each(|c| walk(c, depth + 1))
                }
                View::Metric { value, caption } => {
                    text(value)?;
                    caption.as_deref().map_or(Ok(()), text)
                }
                View::List { items } => {
                    if items.len() > MAX_CHILDREN {
                        return Err(format!("more than {MAX_CHILDREN} items"));
                    }
                    items.iter().try_for_each(|i| {
                        text(&i.title)?;
                        text(&i.value)?;
                        i.sub.as_deref().map_or(Ok(()), text)
                    })
                }
                View::Text { text: t } => text(t),
            }
        }
        walk(self, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_types_fields_and_deep_or_long_views() {
        let parse = |s: &str| serde_json::from_str::<View>(s);
        assert!(parse(r#"{"type":"html","html":"<script>alert(1)</script>"}"#).is_err());
        assert!(parse(r#"{"type":"text","text":"hi","onclick":"x()"}"#).is_err());
        let markup = parse(r#"{"type":"text","text":"<img src=x onerror=alert(1)>"}"#).unwrap();
        assert!(
            markup.check().is_ok(),
            "markup is just text; the app never interprets it"
        );
        let deep = (0..5).fold(r#"{"type":"text","text":"x"}"#.to_string(), |acc, _| {
            format!(r#"{{"type":"card","title":"t","children":[{acc}]}}"#)
        });
        assert!(parse(&deep).unwrap().check().is_err());
        let long = format!(
            r#"{{"type":"text","text":"{}"}}"#,
            "字".repeat(MAX_TEXT + 1)
        );
        assert!(parse(&long).unwrap().check().is_err());
    }
}
