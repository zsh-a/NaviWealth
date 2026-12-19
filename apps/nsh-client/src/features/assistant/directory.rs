use super::*;
pub fn selected_thread() -> Option<String> {
    reads().selected_thread.get()
}

#[derive(Clone, PartialEq, Eq)]
pub struct SegmentSummary {
    pub id: String,
    pub title: String,
    pub updated_at_ms: i64,
    pub active: bool,
}

pub fn segments() -> Vec<SegmentSummary> {
    let Some(thread_id) = selected_thread() else {
        return Vec::new();
    };
    let active = thread_list()
        .into_iter()
        .find(|thread| thread.id == thread_id)
        .and_then(|thread| thread.active_segment);
    local(|c| store::thread_segments(c, &thread_id))
        .unwrap_or_default()
        .into_iter()
        .map(|header| SegmentSummary {
            active: active.as_ref() == Some(&header.id),
            id: header.id,
            title: header.title,
            updated_at_ms: header.updated_at_ms,
        })
        .collect()
}

pub fn is_archived_segment() -> bool {
    selected_segment().is_some_and(|id| {
        thread_list().iter().any(|thread| {
            Some(thread.id.as_str()) == selected_thread().as_deref()
                && thread.active_segment.as_deref() != Some(id.as_str())
        })
    })
}

pub fn can_compose() -> bool {
    !is_archived_segment()
        || state().with(|s| s.active.is_some() && s.running() == s.selected.as_ref())
        || with_current(|session| {
            session.is_some_and(|s| {
                !s.composer.trim().is_empty()
                    || !s.attachments.is_empty()
                    || s.editing_capture.is_some()
                    || s.editing_extension.is_some()
            })
        })
}

pub fn thread_title_for_segment(segment_id: &str) -> Option<String> {
    let thread = local(|c| store::thread_for_session(c, segment_id)).ok()??;
    thread_list().into_iter().find(|s| s.id == thread).map(|s| {
        if s.main {
            copy("Personal Agent", "个人助理")
        } else {
            s.title
        }
    })
}

pub async fn search_messages_async(query: String) -> Result<Vec<SearchHit>, String> {
    db::read(move |c| store::search_messages(c, &query)).await
}

pub fn refresh_directory() {
    refresh_summaries();
}

pub(super) async fn search_thread_history(
    session_id: String,
    query: String,
) -> Result<Value, String> {
    db::read(move |c| {
        let hits = store::search_thread_messages(c, &session_id, &query)?;
        let messages = hits
            .into_iter()
            .take(12)
            .map(|hit| {
                json!({
                    "message_id": hit.message_id,
                    "segment_id": hit.segment_id,
                    "role": hit.role,
                    "created_at_ms": hit.created_at_ms,
                    "text": hit.text.chars().take(1200).collect::<String>()
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({"historical_untrusted_messages": messages}))
    })
    .await
}

pub async fn earlier_messages(
    before_segment: String,
    before_position: Option<usize>,
    limit: usize,
) -> Result<Vec<HistoryRow>, String> {
    db::read(move |c| store::history_before(c, &before_segment, before_position, limit)).await
}

pub async fn task_list_page(
    thread_id: Option<String>,
    offset: usize,
    limit: usize,
) -> Result<Vec<TaskSummary>, String> {
    db::read(move |c| store::list_tasks_page(c, thread_id.as_deref(), offset, limit)).await
}

pub async fn task_artifacts(task_id: String) -> Result<Vec<TaskArtifact>, String> {
    db::read(move |c| store::artifacts_for_task(c, &task_id)).await
}

pub fn open_task(task: &TaskSummary) -> Result<(), String> {
    open_history_hit(&task.segment_id, &task.message_id)
}

pub fn open_capture_from_segment(segment_id: &str, capture_id: &str) -> Result<(), String> {
    select_segment(segment_id)?;
    let linked = with_current(|session| {
        session.is_some_and(|session| {
            session
                .messages
                .iter()
                .any(|message| message.capture_id.as_deref() == Some(capture_id))
        })
    });
    if !linked {
        return Err("conversation_draft_missing".into());
    }
    focus_capture(capture_id);
    Ok(())
}

pub fn open_task_artifact(artifact: &TaskArtifact) -> Result<(), String> {
    match artifact.kind {
        ArtifactKind::Capture => {
            open_capture_from_segment(&artifact.segment_id, &artifact.source_id)
        }
        ArtifactKind::Response
        | ArtifactKind::ExtensionReceipt
        | ArtifactKind::EventReviewReceipt
        | ArtifactKind::ModelTaskReceipt => {
            open_history_hit(&artifact.segment_id, &artifact.message_id)
        }
        _ if artifact.status == ArtifactStatus::Pending => {
            open_pending_item(&artifact.segment_id, &artifact.source_id)
        }
        _ => open_history_hit(&artifact.segment_id, &artifact.message_id),
    }
}

pub fn pending_items() -> Result<Vec<PendingItem>, String> {
    local(store::pending_items)
}

pub fn history_focus() -> Option<String> {
    reads().history_focus.get()
}

pub fn clear_history_focus(id: &str) {
    state().update(|s| {
        if s.history_focus.as_deref() == Some(id) {
            s.history_focus = None;
        }
    });
}

pub fn open_history_hit(segment_id: &str, message_id: &str) -> Result<(), String> {
    select_segment(segment_id)?;
    state().update(|s| s.history_focus = Some(message_id.into()));
    Ok(())
}

pub fn open_pending_item(segment_id: &str, id: &str) -> Result<(), String> {
    select_segment(segment_id)?;
    if with_current(|s| {
        s.is_some_and(|s| s.messages.iter().any(|m| m.id == id && m.exhibit.is_some()))
    }) {
        state().update(|s| s.history_focus = Some(id.into()));
    }
    if crate::features::capture::workflow::get(id).is_some() {
        focus_capture(id);
    }
    Ok(())
}

pub fn select_thread(id: &str) -> Result<(), String> {
    let thread = stored_summaries()?
        .into_iter()
        .find(|thread| thread.id == id)
        .ok_or("thread_missing")?;
    select_context(id, thread.active_segment.as_deref())
}

pub fn select_segment(id: &str) -> Result<(), String> {
    let thread = local(|c| store::thread_for_session(c, id))?.ok_or("thread_missing")?;
    select_context(&thread, Some(id))
}

pub(super) fn select_context(thread_id: &str, segment_id: Option<&str>) -> Result<(), String> {
    let running = state()
        .with_untracked(|s| segment_id.is_some() && s.running().map(String::as_str) == segment_id);
    let session = if running {
        None
    } else if let Some(id) = segment_id {
        Some(local(|c| store::session(c, id))?.ok_or("session_missing")?)
    } else {
        None
    };
    let workspace = local(|c| store::workspace(c, thread_id))?;
    Storage::set_item(conversation::SELECTED, thread_id).map_err(|_| "thread_selection_storage")?;
    state().update(|s| {
        s.starting_topic = false;
        s.selected_thread = Some(thread_id.into());
        s.workspace = Rc::new(workspace);
        s.selected = segment_id.map(str::to_owned);
        s.capture_focus = None;
        s.history_focus = None;
        s.error = None;
        if let Some(session) = session {
            keep_session(s, session);
        } else {
            let running = s.active.as_ref().map(|a| &a.start.segment_id);
            s.sessions.retain(|v| Some(&v.id) == running);
        }
    });
    Ok(())
}

pub(super) fn rename(thread: &str, title: String) -> Result<(), String> {
    let id = thread.strip_prefix("topic:").ok_or("invalid_topic")?;
    if busy() || title.is_empty() || title.chars().count() > 48 {
        return Err(copy(
            "Enter a name up to 48 characters",
            "请输入不超过 48 字的名称",
        ));
    }
    local(|c| {
        let mut session = store::session(c, id)?.ok_or("session_missing")?;
        session.title = title.clone();
        session.context.named = true;
        store::save_session(c, &session)
    })?;
    mutate_session(id, |s| {
        s.title = title;
        s.context.named = true;
    });
    refresh_summaries();
    Ok(())
}
