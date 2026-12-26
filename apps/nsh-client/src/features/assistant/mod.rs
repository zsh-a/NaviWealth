//! App-owned assistant lifecycle. Model work and the derived memory index run
//! off the UI thread; the owner publishes results. A cancelled/restored run loses
//! its generation before any late callback can change the current database.
pub(crate) mod access;
pub(crate) mod context;
pub(crate) mod conversation;
pub(crate) mod model;
pub(crate) mod orchestration;
mod recall;
pub(crate) mod studio;
pub use conversation::{
    SavedTarget, add_attachment, answer_questions, can_discard_capture, can_restore_capture,
    can_undo_capture, cancel_edit_capture, capture_day, capture_focus, clear_capture_focus,
    confirm_capture, discard_capture, edit_capture, focus_capture, remove_attachment,
    restore_capture, saved_target, select_capture_session, set_composer, set_composer_day,
    set_question_answers, undo_capture,
};

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

use futures::{
    StreamExt,
    channel::{mpsc, oneshot},
};
use navi_assistant::{
    AgentEvent, AssistantMessageEvent, CancellationToken, Content, Event, Limits, RunResult,
};
use nsh_core::{prelude::*, storage::Storage};
use serde_json::{Value, json};

use crate::{
    features::{
        assistant::{persistence as store, search as assistant_web, tools as assistant_tools},
        settings::preferences as settings,
    },
    infrastructure::{clock, database as db, diagnostics::Operation, tasks},
};
pub use assistant_tools::label as tool_label;
use navi_health::meal::Day;
use store::{
    ActionOutcome, ActionStatus, Memory, Message, Role, RunStart, RunStatus, Session, Status,
};
pub(crate) use store::{
    ArtifactKind, ArtifactStatus, HistoryRow, MAIN_THREAD_ID, MemoryRule, PendingAction,
    PendingItem, PendingKind, SearchHit, TaskArtifact, TaskStatus, TaskSummary, ThreadSummary,
};

const CONSENT: &str = crate::infrastructure::kv_key!("assistant.access");
const SEARCH_CONFIG: &str = crate::infrastructure::kv_key!("secret.assistant-search");
static IDS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Default, PartialEq)]
struct State {
    // Only selected and active-running transcripts are retained.
    sessions: Vec<Session>,
    workspace: Rc<studio::Workspace>,
    summaries: Vec<ThreadSummary>,
    selected: Option<String>,
    selected_thread: Option<String>,
    starting_topic: bool,
    history_focus: Option<String>,
    active: Option<ActiveRun>,
    permits: Vec<String>,
    error: Option<String>,
    activity: String,
    consent: std::collections::BTreeMap<String, access::Access>,
    search: assistant_web::Config,
    answering: Option<String>,
    capture_focus: Option<String>,
    discarded: std::collections::HashMap<String, conversation::DiscardUndo>,
    // Only this process can grant Undo. Restoring a receipt never grants it.
    edit_undos: std::collections::HashSet<(String, String)>,
}
/// All authority and transient inputs for one live attempt expire together.
#[derive(Clone, PartialEq)]
struct ActiveRun {
    start: RunStart,
    generation: u64,
    images: Vec<String>,
    draft_snapshots: std::collections::HashMap<String, crate::features::capture::model::Draft>,
    fact_source: Option<String>,
}
impl State {
    fn running(&self) -> Option<&String> {
        self.active.as_ref().map(|a| &a.start.segment_id)
    }
    fn is_running(&self, segment: &str, generation: u64) -> bool {
        self.active
            .as_ref()
            .is_some_and(|a| a.generation == generation && a.start.segment_id == segment)
    }
    fn active_attempt(&self, message: &str) -> bool {
        self.active
            .as_ref()
            .is_some_and(|a| a.start.message_id == message)
    }
}
thread_local! { static CANCEL: RefCell<Option<CancellationToken>> = const { RefCell::new(None) }; }
fn state() -> Signal<State> {
    global::<State>()
}

#[derive(Clone, Default)]
struct Memories(Arc<[Memory]>, Arc<Mutex<Option<rusqlite::Connection>>>);
impl PartialEq for Memories {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
fn memory_state() -> Signal<Memories> {
    global::<Memories>()
}
pub(crate) fn new_id() -> String {
    id()
}
fn id() -> String {
    format!(
        "assistant-{}-{}",
        clock::now_ms(),
        IDS.fetch_add(1, Ordering::Relaxed)
    )
}
fn local<T>(f: impl FnOnce(&rusqlite::Connection) -> Result<T, String>) -> Result<T, String> {
    db::with(f).ok_or_else(|| copy("Local storage is unavailable", "本地存储不可用"))?
}
pub(crate) fn copy(en: &str, zh: &str) -> String {
    if crate::i18n::s().lang == navi_health::recognition::Lang::Zh {
        zh.into()
    } else {
        en.into()
    }
}

struct LoadedConversations {
    summaries: Vec<ThreadSummary>,
    session: Option<Session>,
    workspace: studio::Workspace,
    selected_thread: Option<String>,
    memories: Vec<Memory>,
}

fn read_conversations(
    connection: &rusqlite::Connection,
    preferred: Option<String>,
) -> Result<LoadedConversations, String> {
    let summaries = read_summaries(connection)?;
    let selected = preferred
        .filter(|id| summaries.iter().any(|s| &s.id == id))
        .or_else(|| summaries.iter().find(|s| s.main).map(|s| s.id.clone()));
    let session = selected
        .as_ref()
        .and_then(|id| summaries.iter().find(|s| &s.id == id))
        .and_then(|thread| thread.active_segment.as_deref())
        .map(|id| store::session(connection, id))
        .transpose()?
        .flatten();
    let workspace = selected
        .as_deref()
        .map(|id| store::workspace(connection, id))
        .transpose()?
        .unwrap_or_default();
    Ok(LoadedConversations {
        workspace,
        summaries,
        session,
        selected_thread: selected,
        memories: store::memories(connection)?,
    })
}

fn publish_conversations(loaded: LoadedConversations) {
    studio::reset_views();
    memory_state().set(Memories(loaded.memories.into(), Default::default()));
    state().set(State {
        selected: loaded.session.as_ref().map(|session| session.id.clone()),
        selected_thread: loaded.selected_thread,
        workspace: Rc::new(loaded.workspace),
        sessions: loaded.session.into_iter().collect(),
        summaries: loaded.summaries,
        consent: Storage::get_item(CONSENT)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default(),
        search: Storage::get_item(SEARCH_CONFIG)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default(),
        ..State::default()
    });
}

/// Restore commits and republishes on the owner thread as one operation.
pub fn load() -> Result<(), String> {
    local(|c| store::recover_running(c, crate::infrastructure::clock::now_ms()))?;
    let preferred = Storage::get_item(conversation::SELECTED);
    publish_conversations(local(|c| read_conversations(c, preferred))?);
    Ok(())
}

/// The primary connection already interrupted unfinished runs before opening readers.
pub(crate) async fn read_snapshot() -> Result<impl FnOnce(), String> {
    let preferred = Storage::get_item(conversation::SELECTED);
    let loaded = db::read(move |c| read_conversations(c, preferred)).await?;
    Ok(move || publish_conversations(loaded))
}

pub fn thread_list() -> Vec<ThreadSummary> {
    reads().history.with(|list| list.as_ref().clone())
}

fn read_summaries(connection: &rusqlite::Connection) -> Result<Vec<ThreadSummary>, String> {
    store::threads(connection)
}

fn stored_summaries() -> Result<Vec<ThreadSummary>, String> {
    local(read_summaries)
}

fn refresh_summaries() {
    match stored_summaries() {
        Ok(summaries) => state().update(|s| s.summaries = summaries),
        Err(error) => log::warn!("assistant thread metadata: {error}"),
    }
}

fn keep_session(state: &mut State, session: Session) {
    let running = state.active.as_ref().map(|a| &a.start.segment_id);
    state.sessions.retain(|old| {
        old.id != session.id
            && (state.selected.as_ref() == Some(&old.id) || running == Some(&old.id))
    });
    if state.selected.as_ref() == Some(&session.id) || running == Some(&session.id) {
        state.sessions.push(session);
    }
}

/// Preserve the sorted metadata list unless a conversation's metadata changes.
#[derive(Default)]
struct HistoryProjection {
    source: Vec<ThreadSummary>,
    sorted: Rc<Vec<ThreadSummary>>,
}

impl HistoryProjection {
    fn update(&mut self, summaries: &[ThreadSummary]) -> Rc<Vec<ThreadSummary>> {
        if self.source != summaries {
            self.source = summaries.to_vec();
            let mut sorted = self.source.clone();
            sorted.sort_by_key(|v| (!v.main, std::cmp::Reverse(v.updated_at_ms)));
            self.sorted = Rc::new(sorted);
        }
        Rc::clone(&self.sorted)
    }
}
/// Project only the current UI field from the owner-thread session, without
/// copying the transcript, provider history, or pending proposal payloads.
/// A reader must not mutate assistant state while the session is borrowed.
pub(crate) fn with_current<R>(read: impl FnOnce(Option<&Session>) -> R) -> R {
    state().with(|s| {
        read(
            s.sessions
                .iter()
                .find(|v| Some(&v.id) == s.selected.as_ref()),
        )
    })
}

/// Small application-lifetime selectors shared by all mounted consumers. A
/// model delta changes the runtime state but does not invalidate a toolbar,
/// settings count, composer or other caller unless its selected field changes.
#[derive(Clone, Copy)]
struct ReadSelectors {
    selected: Memo<Option<String>>,
    selected_thread: Memo<Option<String>>,
    workspace: Memo<Rc<studio::Workspace>>,
    busy: Memo<bool>,
    error: Memo<Option<String>>,
    status: Memo<String>,
    composer: Memo<String>,
    composer_day: Memo<Option<Day>>,
    attachments: Memo<Vec<String>>,
    editing_capture: Memo<Option<String>>,
    capture_focus: Memo<Option<String>>,
    history_focus: Memo<Option<String>>,
    memory_count: Memo<usize>,
    history: Memo<Rc<Vec<ThreadSummary>>>,
}

#[derive(Default, Clone, Copy)]
struct ReadCache(Option<ReadSelectors>);

fn reads() -> ReadSelectors {
    let cache = global::<ReadCache>();
    if let Some(reads) = cache.get_untracked().0 {
        return reads;
    }
    let reads = Owner::detached().run(|| {
        let history = stored(HistoryProjection::default());
        ReadSelectors {
            selected: computed(|| state().with(|s| s.selected.clone())),
            workspace: computed(|| state().with(|s| s.workspace.clone())),
            selected_thread: computed(|| state().with(|s| s.selected_thread.clone())),
            busy: computed(|| state().with(|s| s.active.is_some())),
            error: computed(|| state().with(|s| s.error.clone())),
            status: computed(project_status),
            composer: computed(|| {
                with_current(|s| s.map(|s| s.composer.clone()).unwrap_or_default())
            }),
            composer_day: computed(|| with_current(|s| s.and_then(|s| s.composer_day))),
            attachments: computed(|| {
                with_current(|s| s.map(|s| s.attachments.clone()).unwrap_or_default())
            }),
            editing_capture: computed(|| {
                with_current(|s| s.and_then(|s| s.editing_capture.clone()))
            }),
            capture_focus: computed(|| state().with(|s| s.capture_focus.clone())),
            history_focus: computed(|| state().with(|s| s.history_focus.clone())),
            memory_count: computed(|| memory_state().with(|s| s.0.len())),
            history: computed(move || {
                state().with(|s| history.with(|history| history.update(&s.summaries)))
            }),
        }
    });
    cache.set(ReadCache(Some(reads)));
    reads
}

pub(crate) fn selected_segment() -> Option<String> {
    reads().selected.get()
}

pub(crate) fn composer_day() -> Option<Day> {
    reads().composer_day.get()
}

pub(crate) fn composer_text() -> String {
    reads().composer.get()
}

pub(crate) fn attachments() -> Vec<String> {
    reads().attachments.get()
}

pub(crate) fn editing_capture() -> Option<String> {
    reads().editing_capture.get()
}
fn current() -> Option<Session> {
    state().with(|s| {
        s.sessions
            .iter()
            .find(|v| Some(&v.id) == s.selected.as_ref())
            .cloned()
    })
}
pub fn busy() -> bool {
    reads().busy.get()
}
pub fn error() -> Option<String> {
    reads().error.get()
}
pub fn status_text() -> String {
    reads().status.get()
}
fn project_status() -> String {
    state().with(|s| {
        if s.active.is_some() && s.running() == s.selected.as_ref() {
            return s.activity.clone();
        }
        match s
            .sessions
            .iter()
            .find(|v| Some(&v.id) == s.selected.as_ref())
            .map(|v| v.status)
        {
            Some(Status::Interrupted) => copy(
                "Interrupted. Send a message to continue.",
                "上次任务已中断，发送消息可继续。",
            ),
            Some(Status::Failed) => copy(
                "The last request failed. You can send again.",
                "上次请求未完成，可以重新发送。",
            ),
            _ => String::new(),
        }
    })
}
mod directory;
pub(crate) mod queue;
pub(crate) use directory::*;

fn fresh_segment(composer: String) -> Session {
    let now = clock::now_ms();
    let title = if composer.trim().is_empty() {
        copy("New topic", "新建主题")
    } else {
        composer.trim().chars().take(48).collect()
    };
    Session {
        id: id(),
        title,
        composer,
        created_at_ms: now,
        updated_at_ms: now,
        ..Session::default()
    }
}

/// A blank topic is not a conversation. Materialize it on the first draft
/// change so an unsent photo or typed message still survives navigation.
pub(crate) fn begin_topic() {
    state().update(|s| {
        s.starting_topic = true;
        s.selected = None;
        s.selected_thread = None;
        s.workspace = Rc::default();
        let running = s.active.as_ref().map(|a| &a.start.segment_id);
        s.sessions.retain(|v| Some(&v.id) == running);
        s.history_focus = None;
        s.capture_focus = None;
        s.error = None;
        s.answering = None;
    });
}

fn ensure_current() -> Result<(), String> {
    if state().with_untracked(|s| s.starting_topic) {
        return new_topic();
    }
    if current().is_some() {
        return Ok(());
    }
    let thread = selected_thread().unwrap_or_else(|| MAIN_THREAD_ID.into());
    let session = fresh_segment(String::new());
    local(|c| store::append_segment(c, &thread, &session))?;
    refresh_summaries();
    select_segment(&session.id)
}

/// Creating a topic is always an explicit owner action.
pub fn new_topic() -> Result<(), String> {
    let session = fresh_segment(String::new());
    let thread = local(|c| store::create_topic(c, &session))?;
    refresh_summaries();
    select_thread(&thread)
}

/// Generic entry starters resume Main’s existing draft. Explicit scoped
/// messages preserve an occupied composer in its own context.
pub fn prefill_starter(text: String) -> Result<(), String> {
    conversation::validate_composer(&text)?;
    select_thread(MAIN_THREAD_ID)?;
    let empty = with_current(|session| {
        session.is_none_or(|session| {
            session.composer.trim().is_empty()
                && session.composer_day.is_none()
                && session.attachments.is_empty()
                && session.editing_capture.is_none()
                && session.editing_extension.is_none()
        })
    });
    if empty && !busy() {
        set_composer(text)?;
    }
    Ok(())
}

/// A scoped question opens Main and preserves a different unsent draft in
/// its own context instead of replacing it.
pub fn prefill_question(text: String) -> Result<(), String> {
    conversation::validate_composer(&text)?;
    begin_scoped_message(text, None)
}

/// A date from Records applies to this new draft alone. Opening a second
/// day must not retarget text, images, staged questions or a revision.
pub fn begin_record_day(day: Day) -> Result<(), String> {
    begin_scoped_message(String::new(), Some(day))
}

pub(crate) fn begin_record_prompt(day: Day, text: String) -> Result<(), String> {
    begin_scoped_message(text, Some(day))
}

fn begin_scoped_message(text: String, day: Option<Day>) -> Result<(), String> {
    select_thread(MAIN_THREAD_ID)?;
    let available = with_current(|session| {
        session.is_none_or(|s| {
            if s.editing_capture.is_some()
                || s.editing_extension.is_some()
                || s.pending
                    .iter()
                    .any(|p| matches!(p.kind, PendingKind::Questions { .. }))
            {
                return false;
            }
            match day {
                Some(day) => {
                    (s.composer_day == Some(day) && (text.is_empty() || s.composer == text))
                        || (s.attachments.is_empty() && s.composer.trim().is_empty())
                }
                None => {
                    s.composer_day.is_none()
                        && s.attachments.is_empty()
                        && (s.composer.trim().is_empty() || s.composer == text)
                }
            }
        })
    });
    if available && !busy() {
        if day.is_some() {
            if studio::draft().lens.is_some() {
                conversation::edit_context(|w| w.lens = None)?;
            }
            set_composer_day(day)?;
            return if text.is_empty() {
                Ok(())
            } else {
                set_composer(text)
            };
        }
        set_composer(text)
    } else {
        let mut session = fresh_segment(text);
        session.composer_day = day;
        local(|c| store::append_segment(c, MAIN_THREAD_ID, &session))?;
        refresh_summaries();
        select_segment(&session.id)
    }
}

pub fn delete_topic(id: &str) -> Result<(), String> {
    if busy() {
        return Err(copy(
            "Stop the task before deleting a thread",
            "请先停止任务再删除专题",
        ));
    }
    local(|c| store::delete_thread(c, id))?;
    crate::features::capture::workflow::load()?;
    refresh_summaries();
    if selected_thread().as_deref() == Some(id) {
        select_thread(MAIN_THREAD_ID)?;
    }
    Ok(())
}
pub(crate) mod memory;
use memory::refresh_memories;
pub use memory::{
    active_preferences, clear_expired, delete_memory, memories, memory_count, memory_usage,
    related_memory, resolve_overlap, review_overlap, save_memory, set_memory_policy,
};
pub fn ready() -> bool {
    settings::ready_account().is_some()
}
pub fn target() -> String {
    settings::ready_account()
        .map(|a| {
            format!(
                "{} · {}{}",
                a.model,
                a.host(),
                if a.is_cleartext() { " (HTTP)" } else { "" }
            )
        })
        .unwrap_or_default()
}
pub fn consented() -> bool {
    settings::ready_account().is_some_and(|account| access::get(&account).chat())
}
pub(crate) fn search_config() -> assistant_web::Config {
    state().with(|s| s.search.clone())
}
pub(crate) fn set_search_config(config: assistant_web::Config) -> Result<(), String> {
    if config.configured() {
        config.request("validation")?;
    } else if config.provider.needs_endpoint() {
        return Err("invalid_search_url".into());
    }
    let raw = serde_json::to_string(&config).map_err(|_| "search_key_storage")?;
    Storage::set_item(SEARCH_CONFIG, &raw).map_err(|_| "search_key_storage")?;
    state().update(|s| s.search = config);
    Ok(())
}
pub(crate) fn use_host_public_search_transport() {
    assistant_web::use_host_source_transport();
}

/// The extension source task sends one explicitly approved query to the
/// configured native search provider. Dropping the future aborts the worker.
pub(crate) async fn run_public_search(
    input: navi_extensions::SourceInput,
    config: assistant_web::Config,
) -> Result<navi_extensions::SourceResult, String> {
    if assistant_web::source_host_transport() {
        return assistant_web::search_source_host(input, config).await;
    }
    let worker = runtime()?.spawn(assistant_web::search_source(input, config));
    struct AbortWorker(tokio::task::AbortHandle);
    impl Drop for AbortWorker {
        fn drop(&mut self) {
            self.0.abort();
        }
    }
    let _abort = AbortWorker(worker.abort_handle());
    worker.await.map_err(|_| "web_unavailable".to_owned())?
}
mod approvals;
pub(crate) use approvals::*;

fn outcome(session: &mut Session, outcome: ActionOutcome) {
    session.action_outcomes.push(outcome);
    if session.action_outcomes.len() > 32 {
        session.action_outcomes.remove(0);
    }
}

fn publish(session: Session) {
    state().update(|s| keep_session(s, session));
    refresh_summaries();
}
fn mutate_session(id: &str, f: impl FnOnce(&mut Session)) {
    state().update(|s| {
        if let Some(session) = s.sessions.iter_mut().find(|v| v.id == id) {
            f(session);
            if let Some(summary) = s
                .summaries
                .iter_mut()
                .find(|thread| thread.active_segment.as_deref() == Some(id))
            {
                summary.status = session.status;
                summary.updated_at_ms = session.updated_at_ms;
                // Topic titles come from the first context, never from a later rollover.
                if summary.id == format!("topic:{}", session.id) {
                    summary.title = session.title.clone();
                }
            }
        }
    });
}
fn save(id: &str) -> Result<(), String> {
    let mut session = state()
        .with_untracked(|s| s.sessions.iter().find(|v| v.id == id).cloned())
        .ok_or("session_missing")?;
    session.updated_at_ms = clock::now_ms().max(session.updated_at_ms);
    local(|c| store::save_session(c, &session))?;
    publish(session);
    Ok(())
}
fn finish_active_run(
    session_id: &str,
    activity_message: &str,
    status: RunStatus,
) -> Result<(), String> {
    let (session, run_id) = state().with_untracked(|s| {
        (
            s.sessions
                .iter()
                .find(|session| session.id == session_id)
                .cloned(),
            s.active.as_ref().map(|a| a.start.run_id.clone()),
        )
    });
    let mut session = session.ok_or("session_missing")?;
    let run_id = run_id.ok_or("run_missing")?;
    session.updated_at_ms = clock::now_ms().max(session.updated_at_ms);
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::save_session(&tx, &session)?;
        if status == RunStatus::Succeeded
            && let Some(index) = session
                .messages
                .iter()
                .position(|m| m.id == activity_message)
            && let Some(response) = session.messages[index + 1..].iter().rev().find(|m| {
                m.role == Role::Assistant && m.capture_id.is_none() && !m.text.trim().is_empty()
            })
        {
            store::register_artifact(
                &tx,
                &run_id,
                ArtifactKind::Response,
                &response.id,
                &response.text,
                session.updated_at_ms,
            )?;
        }
        store::finish_run(&tx, &run_id, status, session.updated_at_ms)?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    publish(session);
    Ok(())
}

fn register_active_artifact(
    connection: &rusqlite::Connection,
    session_id: &str,
    kind: ArtifactKind,
    source_id: &str,
    label: &str,
    now: i64,
) -> Result<(), String> {
    let run_id = state().with_untracked(|s| {
        s.active
            .as_ref()
            .filter(|a| a.start.segment_id == session_id)
            .map(|a| a.start.run_id.clone())
    });
    if let Some(run_id) = run_id {
        store::register_artifact(connection, &run_id, kind, source_id, label, now)?;
    }
    Ok(())
}

// Repeated proposals share one review card, but every task must link to it.
fn link_existing_artifact(
    session: &Session,
    kind: ArtifactKind,
    source_id: &str,
    label: &str,
) -> Result<(), String> {
    let now = clock::now_ms().max(session.updated_at_ms);
    local(|c| register_active_artifact(c, &session.id, kind, source_id, label, now))
}

fn runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(|_| "assistant_unavailable".into())
        })
        .as_ref()
        .map_err(Clone::clone)
}
mod runtime;
pub use runtime::{cancel, retry, send, stop_for_restore};

pub(crate) fn propose(session_id: &str, kind: PendingKind) -> Result<Value, String> {
    let mut session = state()
        .with_untracked(|s| s.sessions.iter().find(|v| v.id == session_id).cloned())
        .ok_or("session_missing")?;
    if let PendingKind::Memory { text, rule } = &kind
        && memory::already_saved(text, rule.as_ref(), session_id)?
    {
        return Ok(json!({"status":"already_saved"}));
    }
    let extension = matches!(&kind, PendingKind::Extension { .. });
    let (artifact_kind, label) = match &kind {
        PendingKind::Questions { request, .. } => (
            ArtifactKind::Question,
            request
                .questions
                .first()
                .map(|q| q.text.clone())
                .unwrap_or_else(|| copy("Question", "待回答问题")),
        ),
        PendingKind::Memory { text, .. } => (ArtifactKind::MemoryProposal, text.clone()),
        PendingKind::Extension { proposal } => (
            ArtifactKind::ExtensionProposal,
            proposal.package.manifest.name.clone(),
        ),
    };
    if let Some(existing) = session.pending.iter().find(|p| p.kind == kind) {
        link_existing_artifact(&session, artifact_kind, &existing.id, &label)?;
        return Ok(json!({"status":"awaiting_confirmation","proposal_id":existing.id}));
    }
    if session.pending.len() >= 8 {
        return Err("too_many_proposals".into());
    }
    let proposal = PendingAction { id: id(), kind };
    let proposal_id = proposal.id.clone();
    session.pending.push(proposal);
    session.updated_at_ms = clock::now_ms();
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::save_session(&tx, &session)?;
        register_active_artifact(
            &tx,
            session_id,
            artifact_kind,
            &proposal_id,
            &label,
            session.updated_at_ms,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    publish(session);
    Ok(
        json!({"status":"awaiting_confirmation","proposal_id":proposal_id,
        "note":if extension { "Only a metadata-checked proposal was saved. No extension was installed, enabled or granted access. The owner must review the package and confirm separately." } else { "Only a proposal was saved. The owner must use the confirmation button; no memory or business record was written." }}),
    )
}

const PROMPT_GAP_NOTICE_MS: i64 = 30 * 60_000;

fn format_user_turn_prompt(
    text: &str,
    created_at_ms: i64,
    previous_at_ms: Option<i64>,
    record_day: Option<Day>,
) -> String {
    let dt = clock::zoned(created_at_ms).datetime();
    let stamp = format!("{} {:02}:{:02}", dt.date(), dt.hour(), dt.minute());
    let dated;
    let text = if let Some(day) = record_day {
        dated = format!(
            "[New entry · default record date: {day}. Use this date unless the owner specifies another date.]\n{text}"
        );
        &dated
    } else {
        text
    };
    format_user_turn_prompt_with_stamp(text, &stamp, created_at_ms, previous_at_ms)
}

fn format_user_turn_prompt_with_stamp(
    text: &str,
    stamp: &str,
    created_at_ms: i64,
    previous_at_ms: Option<i64>,
) -> String {
    let gap = previous_at_ms
        .map(|prev| created_at_ms.saturating_sub(prev))
        .filter(|delta| *delta >= PROMPT_GAP_NOTICE_MS)
        .map(|delta| {
            let mins = delta / 60_000;
            let hours = mins / 60;
            let rem = mins % 60;
            if hours > 0 && rem > 0 {
                format!(" · {hours}h {rem}m since previous message")
            } else if hours > 0 {
                format!(" · {hours}h since previous message")
            } else {
                format!(" · {mins}m since previous message")
            }
        })
        .unwrap_or_default();
    let header = format!("[{stamp}{gap}]");
    if text.trim().is_empty() {
        header
    } else {
        format!("{header}\n{text}")
    }
}

#[cfg(test)]
mod prompt_time_tests {
    use super::format_user_turn_prompt_with_stamp;

    #[test]
    fn prompt_includes_timestamp_and_elapsed_gap_when_large() {
        let noon = 1_765_253_700_000i64;
        let five_min_later = noon + 5 * 60_000;
        let evening = noon + 6 * 3_600_000 + 40 * 60_000;

        let short_gap = format_user_turn_prompt_with_stamp(
            "Half portion",
            "2026-12-09 12:20",
            five_min_later,
            Some(noon),
        );
        assert_eq!(short_gap, "[2026-12-09 12:20]\nHalf portion");

        let long_gap = format_user_turn_prompt_with_stamp(
            "Beef noodles",
            "2026-12-09 18:55",
            evening,
            Some(noon),
        );
        assert_eq!(
            long_gap,
            "[2026-12-09 18:55 · 6h 40m since previous message]\nBeef noodles"
        );

        let image_only =
            format_user_turn_prompt_with_stamp("", "2026-12-09 18:55", evening, Some(noon));
        assert_eq!(
            image_only,
            "[2026-12-09 18:55 · 6h 40m since previous message]"
        );
    }
}

pub(crate) mod extension_drafts;
pub(crate) mod persistence;
pub(crate) mod reports;
pub(crate) mod search;
pub(crate) mod tools;
pub(crate) mod ui;
