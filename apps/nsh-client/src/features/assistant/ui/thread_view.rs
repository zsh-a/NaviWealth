//! UI projection of the selected transcript. A model delta can change the
//! current reply and its trace without rebuilding the date/capture index or
//! copying every historical message (including inactive conversations).

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use nsh_core::prelude::*;

use crate::{
    features::{
        assistant,
        assistant::model::{Message, Session},
        capture::{model::Status, workflow as capture},
    },
    infrastructure::clock,
};

/// Native recycled rows for the Agent's already-loaded indexes. The same row
/// contract is used for topics, pending actions, tasks and saved memories.
pub(super) fn continuous_rows<T, K, R>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    row: impl Fn(ReadSignal<T>, ReadSignal<usize>) -> R + 'static,
) -> nsh_core::element::List
where
    T: Clone + PartialEq + 'static,
    K: std::hash::Hash,
    R: IntoElement,
{
    let items = computed(items);
    let render = Rc::new(row);
    nsh_core::element::list(
        move || items.with(Vec::len),
        move |at| {
            let render = render.clone();
            let value = computed(move || items.with(|rows| rows.get(at.index()).cloned()));
            dynamic(move || {
                value.get().map(|item| {
                    let index = at.index();
                    untracked(|| {
                        render(signal(item).read_only(), signal(index).read_only()).into_element()
                    })
                })
            })
        },
    )
    .keys(move || items.with(|rows| rows.iter().map(&key).collect::<Vec<_>>()))
    .viewport(nsh_core::ListViewport::Parent)
    .estimated_item_size(px(72.0))
}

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

const TIME_DIVIDER_GAP_MS: i64 = 30 * 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
struct IndexedRow {
    position: usize,
    capture_id: Option<String>,
    latest_capture: bool,
    date_start: bool,
    time_start: bool,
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
                time_start: false,
            })
        })
        .collect();
    rows.reverse();
    let mut previous = None;
    let mut previous_at = None;
    for row in &mut rows {
        let at = source.messages[row.position].created_at_ms;
        let current = day(at);
        row.date_start = previous.as_ref() != Some(&current);
        row.time_start = !row.date_start
            && previous_at.is_some_and(|prev| at.saturating_sub(prev) >= TIME_DIVIDER_GAP_MS);
        previous = Some(current);
        previous_at = Some(at);
    }
    rows
}

#[derive(Clone)]
pub(super) struct DisplayRow {
    pub segment_id: String,
    pub message: Rc<Message>,
    pub latest_capture: bool,
    pub date_start: bool,
    pub time_start: bool,
    pub historical: bool,
}

impl PartialEq for DisplayRow {
    fn eq(&self, other: &Self) -> bool {
        self.segment_id == other.segment_id
            && Rc::ptr_eq(&self.message, &other.message)
            && self.historical == other.historical
            && self.latest_capture == other.latest_capture
            && self.date_start == other.date_start
            && self.time_start == other.time_start
    }
}

/// Only the drawn window retains copied UI messages. Their payloads are
/// reused across model deltas, while a changed row gets its own new pointer.
fn project_rows(
    cache: &mut HashMap<(String, String), Rc<Message>>,
    segment_id: &str,
    messages: &[Message],
    index: &[IndexedRow],
    shown: usize,
) -> Vec<DisplayRow> {
    let mut previous = std::mem::take(cache);
    let mut rows = Vec::with_capacity(shown.min(index.len()));
    for row in &index[index.len().saturating_sub(shown)..] {
        let message = &messages[row.position];
        let key = (segment_id.to_owned(), message.id.clone());
        let message = previous
            .remove(&key)
            .filter(|old| old.as_ref() == message)
            .unwrap_or_else(|| Rc::new(message.clone()));
        cache.insert(key, message.clone());
        rows.push(DisplayRow {
            segment_id: segment_id.to_owned(),
            message,
            latest_capture: row.latest_capture,
            date_start: row.date_start,
            time_start: row.time_start,
            historical: false,
        });
    }
    rows
}

#[derive(Clone, PartialEq)]
struct EarlierRow {
    segment_id: String,
    position: usize,
    message: Rc<Message>,
}

fn combine_rows(
    older: &[EarlierRow],
    current: Vec<DisplayRow>,
    hidden_drafts: &HashSet<String>,
) -> Vec<DisplayRow> {
    // The latest link wins across the loaded timeline, including context
    // boundaries. Keep real response text on superseded links.
    let mut seen: HashSet<_> = current
        .iter()
        .filter_map(|row| row.message.capture_id.clone())
        .collect();
    let mut earlier: Vec<_> = older
        .iter()
        .rev()
        .filter_map(|row| {
            let latest_capture = row
                .message
                .capture_id
                .as_deref()
                .is_some_and(|id| seen.insert(id.to_owned()));
            let visible = !row.message.text.is_empty()
                || !row.message.images.is_empty()
                || row
                    .message
                    .capture_id
                    .as_deref()
                    .is_none_or(|id| latest_capture && !hidden_drafts.contains(id));
            visible.then(|| DisplayRow {
                segment_id: row.segment_id.clone(),
                message: row.message.clone(),
                latest_capture,
                date_start: false,
                time_start: false,
                historical: true,
            })
        })
        .collect();
    earlier.reverse();
    earlier.extend(current);
    let mut previous = None;
    let mut previous_at = None;
    for row in &mut earlier {
        let at = row.message.created_at_ms;
        let day = clock::day_of(at);
        row.date_start = previous != Some(day);
        row.time_start = !row.date_start
            && previous_at.is_some_and(|prev| at.saturating_sub(prev) >= TIME_DIVIDER_GAP_MS);
        previous = Some(day);
        previous_at = Some(at);
    }
    earlier
}

#[derive(Clone, Copy)]
pub(super) struct ThreadView {
    index: Memo<Vec<IndexedRow>>,
    current: Signal<usize>,
    earlier: Signal<Vec<EarlierRow>>,
    exhausted: Signal<bool>,
    pub loading: Signal<bool>,
    generation: Stored<u64>,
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
        let earlier = signal(Vec::<EarlierRow>::new());
        let exhausted = signal(false);
        let loading = signal(false);
        let generation = stored(0u64);
        let rows = computed(move || {
            let shown = shown.get();
            let current = index.with(|index| {
                assistant::with_current(|session| {
                    cache.with(|cache| {
                        project_rows(
                            cache,
                            session.map_or("", |session| session.id.as_str()),
                            session.map_or(&[], |session| session.messages.as_slice()),
                            index,
                            shown,
                        )
                    })
                })
            });
            earlier.with(|older| hidden_drafts.with(|hidden| combine_rows(older, current, hidden)))
        });
        Self {
            index,
            current: shown,
            earlier,
            exhausted,
            loading,
            generation,
            rows,
        }
    }

    pub(super) fn count(self) -> usize {
        self.index.with(Vec::len)
    }

    pub(super) fn reset_earlier(self) {
        self.generation
            .with(|generation| *generation = generation.wrapping_add(1));
        self.earlier.set(Vec::new());
        self.loading.set(false);
        self.exhausted.set(false);
    }

    pub(super) fn can_load_earlier(self) -> bool {
        self.count() > self.current.get()
            || assistant::selected_segment().is_some() && !self.exhausted.get()
    }

    pub(super) fn load_earlier(
        self,
        thread: super::ThreadScroll,
        error: Signal<Option<String>>,
        preserve_anchor: bool,
    ) {
        if self.loading.get_untracked() {
            return;
        }
        if self.count() > self.current.get_untracked() {
            if preserve_anchor {
                thread.begin_prepend();
            }
            self.current.update(|count| *count += 40);
            return;
        }
        if self.exhausted.get_untracked() {
            return;
        }
        let Some(selected) = assistant::selected_segment() else {
            return;
        };
        let cursor = self
            .earlier
            .with(|rows| {
                rows.first()
                    .map(|row| (row.segment_id.clone(), Some(row.position)))
            })
            .unwrap_or_else(|| (selected.clone(), None));
        let ticket = self.generation.with(|generation| {
            *generation = generation.wrapping_add(1);
            *generation
        });
        self.loading.set(true);
        thread.owner.run(|| {
            spawn(async move {
                let result = assistant::earlier_messages(cursor.0, cursor.1, 40).await;
                if self.generation.try_with(|generation| *generation) != Some(ticket)
                    || assistant::selected_segment().as_deref() != Some(selected.as_str())
                {
                    return;
                }
                match result {
                    Ok(rows) => {
                        if preserve_anchor && !rows.is_empty() && !thread.following.get_untracked()
                        {
                            thread.begin_prepend();
                        }
                        let exhausted = rows.len() < 40;
                        batch(|| {
                            self.loading.set(false);
                            self.exhausted.set(exhausted);
                            if !rows.is_empty() {
                                self.earlier.update(|existing| {
                                    let new = rows.into_iter().map(|row| EarlierRow {
                                        segment_id: row.segment_id,
                                        position: row.position,
                                        message: Rc::new(row.message),
                                    });
                                    drop(existing.splice(0..0, new));
                                });
                            }
                        });
                        if !preserve_anchor {
                            thread.follow_after_layout();
                        }
                    }
                    Err(problem) => {
                        self.loading.set(false);
                        error.try_set(Some(problem));
                    }
                }
            })
        });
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
        let first = project_rows(&mut cache, &session.id, &session.messages, &index, 40);
        session
            .messages
            .last_mut()
            .unwrap()
            .text
            .push_str(" more tokens");
        let after = Structure::update(&mut source, Some(&session));
        assert!(Rc::ptr_eq(&before, &after));
        let second = project_rows(&mut cache, &session.id, &session.messages, &index, 40);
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
        let page = project_rows(&mut cache, &session.id, &session.messages, &index, 2);
        assert_eq!(page[0].message.id, "3");
        assert!(page[0].latest_capture && page[0].date_start);
        assert!(!page[1].date_start);
    }

    #[test]
    fn same_day_time_gap_marks_time_divider() {
        let t0 = 1_765_253_700_000i64;
        let session = Session {
            id: "session".into(),
            messages: vec![
                message(0, "lunch", None, t0),
                message(1, "lunch reply", None, t0 + 2 * 60_000),
                message(2, "dinner", None, t0 + 6 * 3_600_000),
            ],
            ..Session::default()
        };
        let source = Structure::update(&mut Rc::new(Structure::default()), Some(&session));
        let index = indexed_rows(&source, |_| true, |_| 1);
        assert_eq!(
            index
                .iter()
                .map(|row| (row.date_start, row.time_start))
                .collect::<Vec<_>>(),
            vec![(true, false), (false, false), (false, true)]
        );
    }
}
