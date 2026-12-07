//! UI projection of the selected transcript. A model delta can change the
//! current reply and its trace without rebuilding the date/capture index or
//! copying every historical message (including inactive conversations).

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use nsh_core::prelude::*;

use crate::{
    data::{
        assistant,
        assistant_store::{Message, Session},
        capture, clock,
    },
    domain::capture::Status,
};

#[derive(Default, PartialEq, Eq)]
struct Structure {
    session: Option<String>,
    messages: Vec<MessageMeta>,
}

#[derive(PartialEq, Eq)]
struct MessageMeta {
    id: String,
    capture_id: Option<String>,
    created_at_ms: i64,
    has_content: bool,
}

impl MessageMeta {
    fn from_message(message: &Message) -> Self {
        Self {
            id: message.id.clone(),
            capture_id: message.capture_id.clone(),
            created_at_ms: message.created_at_ms,
            has_content: !message.text.is_empty() || !message.images.is_empty(),
        }
    }

    fn matches(&self, message: &Message) -> bool {
        self.id == message.id
            && self.capture_id == message.capture_id
            && self.created_at_ms == message.created_at_ms
            && self.has_content == (!message.text.is_empty() || !message.images.is_empty())
    }
}

impl Structure {
    fn update(old: &mut Rc<Self>, session: Option<&Session>) -> Rc<Self> {
        match session {
            Some(session) => {
                if old.session.as_ref() != Some(&session.id)
                    || old.messages.len() != session.messages.len()
                    || !old
                        .messages
                        .iter()
                        .zip(&session.messages)
                        .all(|(old, message)| old.matches(message))
                {
                    *old = Rc::new(Self {
                        session: Some(session.id.clone()),
                        messages: session
                            .messages
                            .iter()
                            .map(MessageMeta::from_message)
                            .collect(),
                    });
                }
            }
            None if old.session.is_some() => *old = Rc::new(Self::default()),
            None => {}
        }
        Rc::clone(old)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct IndexedRow {
    position: usize,
    capture_id: Option<String>,
    latest_capture: bool,
    date_start: bool,
}

fn indexed_rows<D: PartialEq>(
    source: &Structure,
    show_capture: impl Fn(&str) -> bool,
    day: impl Fn(i64) -> D,
) -> Vec<IndexedRow> {
    let mut seen = HashSet::new();
    let mut rows: Vec<_> = source
        .messages
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(position, message)| {
            let latest_capture = message
                .capture_id
                .as_deref()
                .is_some_and(|id| seen.insert(id));
            // Keep the newest adoption link when it has a card, receipt or a
            // failure. Empty superseded links are not conversational turns.
            let visible = message.has_content
                || message
                    .capture_id
                    .as_deref()
                    .is_none_or(|id| latest_capture && show_capture(id));
            visible.then(|| IndexedRow {
                position,
                capture_id: message.capture_id.clone(),
                latest_capture,
                date_start: false,
            })
        })
        .collect();
    rows.reverse();
    let mut previous = None;
    for row in &mut rows {
        let current = day(source.messages[row.position].created_at_ms);
        row.date_start = previous.as_ref() != Some(&current);
        previous = Some(current);
    }
    rows
}

#[derive(Clone)]
pub(super) struct DisplayRow {
    pub message: Rc<Message>,
    pub latest_capture: bool,
    pub date_start: bool,
}

impl PartialEq for DisplayRow {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.message, &other.message)
            && self.latest_capture == other.latest_capture
            && self.date_start == other.date_start
    }
}

/// Only the drawn window retains copied UI messages. Their payloads are
/// reused across model deltas, while a changed row gets its own new pointer.
fn project_rows(
    cache: &mut HashMap<String, Rc<Message>>,
    messages: &[Message],
    index: &[IndexedRow],
    shown: usize,
) -> Vec<DisplayRow> {
    let mut previous = std::mem::take(cache);
    let mut rows = Vec::with_capacity(shown.min(index.len()));
    for row in &index[index.len().saturating_sub(shown)..] {
        let message = &messages[row.position];
        let message = previous
            .remove(&message.id)
            .filter(|old| old.as_ref() == message)
            .unwrap_or_else(|| Rc::new(message.clone()));
        cache.insert(message.id.clone(), message.clone());
        rows.push(DisplayRow {
            message,
            latest_capture: row.latest_capture,
            date_start: row.date_start,
        });
    }
    rows
}

#[derive(Clone, Copy)]
pub(super) struct ThreadView {
    index: Memo<Vec<IndexedRow>>,
    pub rows: Memo<Vec<DisplayRow>>,
}

impl ThreadView {
    pub(super) fn new(shown: Signal<usize>) -> Self {
        let source = stored(Rc::new(Structure::default()));
        let structure = computed(move || {
            assistant::with_current(|session| source.with(|old| Structure::update(old, session)))
        });
        let hidden_drafts = computed(|| {
            capture::project(|drafts| {
                drafts
                    .iter()
                    .filter(|draft| draft.records.is_empty() && draft.status != Status::Failed)
                    .map(|draft| draft.id.clone())
                    .collect::<HashSet<_>>()
            })
        });
        let index = computed(move || {
            structure.with(|source| {
                hidden_drafts
                    .with(|hidden| indexed_rows(source, |id| !hidden.contains(id), clock::day_of))
            })
        });
        let cache = stored(HashMap::new());
        let rows = computed(move || {
            let shown = shown.get();
            index.with(|index| {
                assistant::with_current(|session| {
                    cache.with(|cache| {
                        project_rows(
                            cache,
                            session.map_or(&[], |session| session.messages.as_slice()),
                            index,
                            shown,
                        )
                    })
                })
            })
        });
        Self { index, rows }
    }

    pub(super) fn count(self) -> usize {
        self.index.with(Vec::len)
    }

    /// Number of visible rows needed to reveal an exact historical search hit.
    pub(super) fn history_for_message(self, id: &str) -> Option<usize> {
        self.index.with(|rows| {
            assistant::with_current(|session| {
                let messages = &session?.messages;
                rows.iter()
                    .position(|row| {
                        messages
                            .get(row.position)
                            .is_some_and(|message| message.id == id)
                    })
                    .map(|position| rows.len() - position)
            })
        })
    }

    /// Number of history rows to reveal for the newest link to a record.
    pub(super) fn history_for_capture(self, id: &str) -> Option<usize> {
        self.index.with(|rows| {
            rows.iter()
                .rposition(|row| row.capture_id.as_deref() == Some(id))
                .map(|position| rows.len() - position)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: usize, text: &str, capture_id: Option<&str>, day: i64) -> Message {
        Message {
            id: id.to_string(),
            text: text.into(),
            capture_id: capture_id.map(str::to_owned),
            created_at_ms: day,
            ..Message::default()
        }
    }

    #[test]
    fn stream_changes_only_copy_the_changed_row_and_keep_the_index() {
        let mut session = Session {
            id: "session".into(),
            messages: (0..2000)
                .map(|n| message(n, "a historical response", None, (n / 100) as i64))
                .collect(),
            ..Session::default()
        };
        let mut source = Rc::new(Structure::default());
        let before = Structure::update(&mut source, Some(&session));
        let index = indexed_rows(&before, |_| false, |day| day);
        let mut cache = HashMap::new();
        let first = project_rows(&mut cache, &session.messages, &index, 40);
        session
            .messages
            .last_mut()
            .unwrap()
            .text
            .push_str(" more tokens");
        let after = Structure::update(&mut source, Some(&session));
        assert!(Rc::ptr_eq(&before, &after));
        let second = project_rows(&mut cache, &session.messages, &index, 40);
        assert_eq!(cache.len(), 40);
        assert_eq!(
            first
                .iter()
                .zip(&second)
                .filter(|(a, b)| Rc::ptr_eq(&a.message, &b.message))
                .count(),
            39
        );
        assert!(second.last().unwrap().message.text.ends_with("more tokens"));
    }

    #[test]
    fn index_keeps_visible_date_boundaries_and_latest_record_links() {
        let session = Session {
            id: "session".into(),
            messages: vec![
                message(0, "", Some("record1"), 1),
                message(1, "first", Some("record2"), 1),
                message(2, "", Some("incomplete"), 2),
                message(3, "", Some("record1"), 3),
                message(4, "later", Some("record2"), 3),
            ],
            ..Session::default()
        };
        let source = Structure::update(&mut Rc::new(Structure::default()), Some(&session));
        let index = indexed_rows(&source, |id| id != "incomplete", |day| day);
        assert_eq!(
            index
                .iter()
                .map(|row| (row.position, row.latest_capture, row.date_start))
                .collect::<Vec<_>>(),
            vec![(1, false, true), (3, true, true), (4, true, false)]
        );
        let mut cache = HashMap::new();
        let page = project_rows(&mut cache, &session.messages, &index, 2);
        assert_eq!(page[0].message.id, "3");
        assert!(page[0].latest_capture && page[0].date_start);
        assert!(!page[1].date_start);
    }
}
