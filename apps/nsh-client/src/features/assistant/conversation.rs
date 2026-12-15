//! Conversation composition and record cards. The model may only prepare drafts;
//! the existing capture transaction remains the sole confirmation boundary.
use super::*;
use crate::{
    features::capture::{
        model::{AskAnswer, AskUser, Draft, Turn},
        record_proposal, workflow as capture,
    },
    infrastructure::{backup::bundle as backup_bundle, photos},
};
use std::collections::{HashMap, HashSet};

pub(super) const SELECTED: &str = "assistant.thread.selected";
thread_local! {
    static RECEIPTS: RefCell<HashMap<String, capture::CaptureUndo>> = RefCell::new(HashMap::new());
}

#[derive(Clone, PartialEq)]
pub(super) struct DiscardUndo {
    draft: Draft,
    outcomes: Vec<(String, store::RecordAction)>,
}

pub fn capture_focus() -> Option<String> {
    reads().capture_focus.get()
}

pub fn focus_capture(id: &str) {
    state().update(|s| s.capture_focus = Some(id.into()));
}

pub fn clear_capture_focus(id: &str) {
    state().update(|s| {
        if s.capture_focus.as_deref() == Some(id) {
            s.capture_focus = None;
        }
    });
}

fn ensure_session() -> Result<Session, String> {
    if current().is_none() {
        ensure_current()?;
    }
    current().ok_or_else(|| "session_missing".into())
}

pub(super) fn validate_composer(text: &str) -> Result<(), String> {
    if text.chars().count() > 8000 {
        return Err(copy(
            "Enter up to 8,000 characters",
            "请输入不超过 8,000 字的消息",
        ));
    }
    Ok(())
}

struct ComposerEdit {
    id: String,
    title: String,
    updated_at_ms: i64,
    has_messages: bool,
    draft: store::Composer,
}

/// Edit only the unsent draft and its header; retain the loaded transcript as
/// the single in-memory object and never serialize or clone it for a keystroke.
fn edit_composer(
    touch: bool,
    edit: impl FnOnce(&mut ComposerEdit) -> Result<bool, String>,
) -> Result<(), String> {
    if !with_current(|session| session.is_some()) {
        ensure_current()?;
    }
    let mut change = with_current(|session| {
        session.map(|session| ComposerEdit {
            id: session.id.clone(),
            title: session.title.clone(),
            updated_at_ms: session.updated_at_ms,
            has_messages: !session.messages.is_empty(),
            draft: store::Composer::from_session(session),
        })
    })
    .ok_or("session_missing")?;
    if !edit(&mut change)? {
        return Ok(());
    }
    if touch {
        change.updated_at_ms = clock::now_ms().max(change.updated_at_ms);
    }
    local(|c| {
        store::save_composer(
            c,
            &change.id,
            &change.title,
            change.updated_at_ms,
            &change.draft,
        )
    })?;
    mutate_session(&change.id, |session| {
        session.title = change.title;
        session.updated_at_ms = change.updated_at_ms;
        session.composer = change.draft.text;
        session.composer_day = change.draft.day;
        session.workspace = change.draft.workspace;
        session.attachments = change.draft.attachments;
        session.editing_capture = change.draft.editing_capture;
        session.editing_extension = change.draft.editing_extension;
    });
    Ok(())
}

pub(super) fn edit_outbox(
    edit: impl FnOnce(&mut store::Composer) -> Result<(), String>,
) -> Result<(), String> {
    edit_composer(false, |change| {
        edit(&mut change.draft)?;
        Ok(true)
    })
}

pub(super) fn workspace(edit: impl FnOnce(&mut super::studio::Workspace)) -> Result<(), String> {
    edit_composer(false, |change| {
        edit(&mut change.draft.workspace);
        Ok(true)
    })
}

pub fn set_composer_day(day: Option<Day>) -> Result<(), String> {
    edit_composer(false, |change| {
        if change.draft.day == day {
            return Ok(false);
        }
        change.draft.day = day;
        Ok(true)
    })
}

fn start_prompt(fill: impl FnOnce(&mut ComposerEdit)) -> Result<(), String> {
    if busy() || is_archived_segment() {
        return Err(copy("Finish the current task first.", "请先结束当前任务。"));
    }
    edit_composer(true, |edit| {
        let draft = &edit.draft;
        if !draft.text.trim().is_empty()
            || draft.day.is_some()
            || !draft.attachments.is_empty()
            || draft.editing_capture.is_some()
            || draft.editing_extension.is_some()
        {
            return Err(copy("Finish your draft first.", "请先处理当前草稿。"));
        }
        fill(edit);
        Ok(true)
    })
}

pub fn start_skill(skill: &studio::skills::Skill) -> Result<(), String> {
    skill
        .scope
        .check_available(&crate::extension_host::RegisteredTools::capture())?;
    start_prompt(|edit| {
        edit.draft.workspace.skill_scope = Some(skill.scope.clone());
        edit.draft.text = skill.prompt.clone();
        if !edit.has_messages && !edit.draft.workspace.named {
            edit.title = skill.scope.title.clone();
        }
    })
}

pub fn follow_up(request: &studio::Request) -> Result<(), String> {
    start_prompt(|edit| {
        edit.draft.workspace.lens = Some(request.lens());
        edit.draft.text = if request.group.health() {
            copy(
                "Which changes stand out in this report? How complete are the records?",
                "这份报告中哪些变化值得关注？记录覆盖情况如何？",
            )
        } else {
            copy(
                "What drove the change in this report? Check whether one large purchase explains it.",
                "这份报告里的支出变化主要来自哪里？看看是不是某一笔大额消费造成的。",
            )
        };
    })
}

pub(super) fn reference(text: String, scope: studio::Lens) -> Result<(), String> {
    validate_composer(&text)?;
    edit_composer(true, |change| {
        change.draft.text = text;
        if matches!(scope.source.as_str(), "period" | "report") {
            change.draft.workspace.lens = Some(scope);
        } else {
            let refs = &mut change.draft.workspace.references;
            if !refs.contains(&scope) {
                if refs.len() >= 4 {
                    return Err(copy("Choose up to four items", "最多同时引用四项内容"));
                }
                refs.push(scope);
            }
        }
        Ok(true)
    })
}

pub fn set_composer(text: String) -> Result<(), String> {
    validate_composer(&text)?;
    edit_composer(true, |change| {
        if change.draft.text == text {
            return Ok(false);
        }
        change.draft.text = text;
        if change.draft.text.trim().is_empty() {
            change.draft.editing_extension = None;
            change.draft.workspace.skill_scope = None;
        }
        if !change.draft.workspace.named
            && !change.has_messages
            && !change.draft.text.trim().is_empty()
        {
            let title = change.draft.text.trim();
            change.title = if title.starts_with(['/', '@', '／', '＠']) {
                copy("New topic", "新对话")
            } else {
                title.chars().take(48).collect()
            };
        }
        Ok(true)
    })
}

pub fn add_attachment(name: String) -> Result<(), String> {
    if !backup_bundle::is_photo_name(&name) || photos::bytes(&name).is_none() {
        return Err(copy(
            "The image is unavailable. Attach it again.",
            "图片不可用，请重新添加。",
        ));
    }
    edit_composer(true, |change| {
        if change.draft.attachments.contains(&name) {
            return Ok(false);
        }
        if change.draft.attachments.len() >= 4 {
            return Err(copy("Attach up to four images", "每条消息最多添加四张图片"));
        }
        change.draft.attachments.push(name);
        if !change.draft.workspace.named
            && !change.has_messages
            && change.draft.text.trim().is_empty()
        {
            change.title = copy("Photo conversation", "图片对话");
        }
        Ok(true)
    })
}

pub fn remove_attachment(name: &str) -> Result<(), String> {
    edit_composer(false, |change| {
        let old = change.draft.attachments.len();
        change.draft.attachments.retain(|item| item != name);
        Ok(change.draft.attachments.len() != old)
    })
}

pub fn edit_capture(id: &str) -> Result<(), String> {
    if busy() {
        return Err(copy("Stop the current task first", "请先停止当前任务"));
    }
    let exists = with_current(|session| {
        session.is_some_and(|session| {
            session
                .messages
                .iter()
                .any(|message| message.capture_id.as_deref() == Some(id))
        })
    });
    if !exists || capture::get(id).is_none() {
        return Err(copy(
            "This draft is no longer available",
            "这份草稿已不可用",
        ));
    }
    edit_composer(false, |change| {
        if change.draft.day.is_some() {
            return Err(copy(
                "Clear the record date before revising another draft.",
                "请先移除补记日期，再修改其他草稿。",
            ));
        }
        change.draft.editing_capture = Some(id.into());
        Ok(true)
    })
}

pub fn cancel_edit_capture() -> Result<(), String> {
    edit_composer(false, |change| {
        Ok(change.draft.editing_capture.take().is_some())
    })
}

pub(super) fn refresh_sessions() -> Result<(), String> {
    let summaries = stored_summaries()?;
    let ids = state().with_untracked(|s| {
        s.selected
            .iter()
            .chain(s.running.iter())
            .cloned()
            .collect::<HashSet<_>>()
    });
    let sessions = ids
        .iter()
        .map(|id| local(|c| store::session(c, id)))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect();
    state().update(|s| {
        s.summaries = summaries;
        s.sessions = sessions;
    });
    Ok(())
}

/// Use the last message that actually changed this card. A later chat
/// message, another card, or a newly selected composer day is unrelated.
pub fn capture_day(id: &str) -> Option<Day> {
    with_current(|session| {
        session?
            .messages
            .iter()
            .rev()
            .find(|m| m.record_targets.iter().any(|target| target == id))?
            .record_day
    })
}

pub fn confirm_capture(draft: &Draft) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let session = ensure_session()?;
    if !session
        .messages
        .iter()
        .any(|m| m.capture_id.as_deref() == Some(&draft.id))
    {
        return Err("conversation_draft_missing".into());
    }
    if draft.needs_day_choice(capture_day(&draft.id)) {
        return Err(copy("Choose which date to use", "请选择记入日期"));
    }
    let receipt = capture::confirm_review(draft)?;
    RECEIPTS.with(|r| r.borrow_mut().insert(draft.id.clone(), receipt));
    refresh_sessions()
}

pub fn can_discard_capture(id: &str) -> bool {
    capture::project(|drafts| {
        drafts
            .iter()
            .any(|d| d.id == id && d.status != crate::features::capture::model::Status::Analyzing)
    }) && local(|c| store::session_ids_for_capture(c, id)).is_ok_and(|ids| !ids.is_empty())
}

pub fn discard_capture(id: &str) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let draft = capture::get(id).ok_or("draft_missing")?;
    if draft.status == crate::features::capture::model::Status::Analyzing {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let outcomes = local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::record_capture_outcome(&tx, id, &draft.records, store::RecordStatus::Discarded)?;
        let outcomes = discarded_outcomes(&tx, id)?;
        if outcomes.is_empty() {
            return Err("conversation_draft_missing".into());
        }
        tx.execute("DELETE FROM capture_drafts WHERE id=?1", [id])
            .map_err(|_| "assistant_storage")?;
        tx.commit().map_err(|_| "assistant_storage")?;
        Ok(outcomes)
    })?;
    state().update(|s| {
        s.discarded
            .insert(id.into(), DiscardUndo { draft, outcomes });
    });
    capture::load()?;
    refresh_sessions()
}

fn discarded_outcomes(
    c: &rusqlite::Connection,
    id: &str,
) -> Result<Vec<(String, store::RecordAction)>, String> {
    let sessions = store::session_ids_for_capture(c, id)?
        .into_iter()
        .map(|session_id| store::session(c, &session_id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(sessions
        .into_iter()
        .flatten()
        .filter_map(|session| {
            session
                .record_actions
                .into_iter()
                .find(|a| a.capture_id == id)
                .map(|action| (session.id, action))
        })
        .collect())
}

pub fn can_restore_capture(id: &str) -> bool {
    state().with(|s| s.discarded.contains_key(id))
}

/// Restore the draft and retire its discard receipt together. Later actions,
/// session deletion and a replacement draft invalidate this app-lifetime undo.
pub fn restore_capture(id: &str) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let undo = state()
        .with_untracked(|s| s.discarded.get(id).cloned())
        .ok_or_else(|| copy("This draft can no longer be restored", "这份草稿已无法恢复"))?;
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM capture_drafts WHERE id=?1)",
                [id],
                |r| r.get(0),
            )
            .map_err(|_| "assistant_storage")?;
        if exists || undo.outcomes.is_empty() || discarded_outcomes(&tx, id)? != undo.outcomes {
            return Err(copy(
                "The draft changed. Your newer changes were kept.",
                "草稿已变更，已保留较新的修改。",
            ));
        }
        for (session_id, expected) in &undo.outcomes {
            if expected.status != store::RecordStatus::Discarded {
                return Err("invalid_discard_undo".into());
            }
            let mut session = store::session(&tx, session_id)?.ok_or("session_missing")?;
            session.record_actions.retain(|a| a.capture_id != id);
            store::save_session(&tx, &session)?;
        }
        let body = serde_json::to_string(&undo.draft).map_err(|_| "assistant_storage")?;
        tx.execute(
            "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
            rusqlite::params![id, undo.draft.created_at_ms, body],
        )
        .map_err(|_| "assistant_storage")?;
        let now = clock::now_ms();
        for (session_id, _) in &undo.outcomes {
            store::resolve_artifact(&tx, session_id, id, ArtifactStatus::Pending, now)?;
        }
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    state().update(|s| {
        s.discarded.remove(id);
    });
    capture::load()?;
    refresh_sessions()?;
    focus_capture(id);
    Ok(())
}

pub fn can_undo_capture(id: &str) -> bool {
    state().with(|_| ());
    RECEIPTS.with(|r| r.borrow().contains_key(id))
}
pub fn undo_capture(id: &str) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the task to finish", "请等待任务结束"));
    }
    let receipt = RECEIPTS
        .with(|r| r.borrow().get(id).cloned())
        .ok_or("undo_expired")?;
    capture::undo(&receipt).map_err(|cause| {
        log::warn!("assistant: could not undo capture: {cause}");
        copy(
            "Could not undo this save. Check that the saved records still match and try again.",
            "无法撤销此次保存。请核对已保存的记录未变更后重试。",
        )
    })?;
    RECEIPTS.with(|r| r.borrow_mut().remove(id));
    refresh_sessions()
}
pub enum SavedTarget {
    Transaction(String),
    Meal(String),
    Account(String),
    Holding(String),
    Batch {
        id: String,
        records: Rc<[crate::features::capture::model::Record]>,
    },
}

pub(crate) fn historical_receipt(segment: &str, id: &str) -> Result<store::RecordAction, String> {
    local(|c| store::record_action(c, segment, id))
        .map_err(|_| copy("Could not open this receipt", "无法打开这张凭证"))?
        .ok_or_else(|| copy("This receipt is no longer available", "这张凭证已不可用"))
}

pub fn saved_target(action: &store::RecordAction) -> Result<SavedTarget, String> {
    if action.status != store::RecordStatus::Saved {
        return Err("saved_record_missing".into());
    }
    let id = action.capture_id.as_str();
    if let [single] = action.records.as_slice() {
        let record_id = capture::record_id(id, 0);
        match single {
            crate::features::capture::model::Record::Money { .. }
                if crate::features::finance::ledger::transactions_snapshot()
                    .iter()
                    .any(|t| t.id == record_id) =>
            {
                return Ok(SavedTarget::Transaction(record_id));
            }
            crate::features::capture::model::Record::Meal { .. }
                if crate::features::health::meals::get(&record_id).is_some() =>
            {
                return Ok(SavedTarget::Meal(record_id));
            }
            crate::features::capture::model::Record::Balance { account, .. } => {
                return Ok(SavedTarget::Account(account.to_string()));
            }
            crate::features::capture::model::Record::Trade { security, .. } => {
                if let Some(found) = crate::features::finance::ledger::holdings_snapshot()
                    .securities
                    .iter()
                    .find(|s| s.name == *security)
                {
                    return Ok(SavedTarget::Holding(found.id.clone()));
                }
            }
            _ => {}
        }
    }
    Ok(SavedTarget::Batch {
        id: id.into(),
        records: action.records.clone().into(),
    })
}

pub(super) const IMAGE_REUSE_WINDOW_MS: i64 = 15 * 60_000;
pub(super) const IMPLICIT_REVISION_MAX_AGE_MINUTES: i64 = 60;

fn recent_reusable_images(
    session: &Session,
    now_ms: i64,
    is_pending: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut user_turns = 0usize;
    let Some((index, message)) = session
        .messages
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, m)| m.role == Role::User)
        .find(|(_, m)| {
            user_turns += 1;
            user_turns <= 2 && !m.images.is_empty()
        })
    else {
        return Vec::new();
    };
    if now_ms.saturating_sub(message.created_at_ms) > IMAGE_REUSE_WINDOW_MS {
        return Vec::new();
    }
    let mut related_captures = Vec::new();
    for later in &session.messages[index..] {
        for target in &later.record_targets {
            related_captures.push(target.as_str());
        }
        if let Some(capture_id) = later.capture_id.as_deref() {
            related_captures.push(capture_id);
        }
    }
    // If this photo exchange already produced record cards and none remain
    // pending (all saved or discarded), do not silently re-attach the old photo.
    if !related_captures.is_empty() && !related_captures.iter().any(|id| is_pending(id)) {
        return Vec::new();
    }
    message.images.clone()
}

pub(super) fn has_recent_pending_draft(session: &Session, max_age_minutes: i64) -> bool {
    let now_ms = clock::now_ms();
    session
        .messages
        .iter()
        .filter_map(|m| m.capture_id.as_deref())
        .filter_map(capture::get)
        .any(|draft| {
            (now_ms.saturating_sub(draft.created_at_ms) / 60_000).max(0) <= max_age_minutes
        })
}

pub(super) fn request_images(session: &Session) -> Result<Vec<String>, String> {
    let mut images = session
        .editing_capture
        .as_deref()
        .and_then(capture::get)
        .map(|d| d.sent_images())
        .unwrap_or_default();
    if session.composer_day.is_none() && images.is_empty() && session.attachments.is_empty() {
        // Reuse only a recent, still-unsettled image exchange within two user turns.
        // Stale or already-confirmed photos are never silently re-sent on later turns.
        images = recent_reusable_images(session, clock::now_ms(), |id| capture::get(id).is_some());
    }
    for name in &session.attachments {
        if !images.contains(name) {
            images.push(name.clone());
        }
    }
    if images.len() > 4 {
        return Err(copy(
            "This request has more than four images. Start a new message or remove attachments.",
            "本次请求超过四张图片，请新建消息或移除附件。",
        ));
    }
    Ok(images)
}
pub(super) fn image_inputs(names: &[String]) -> Result<Vec<navi_assistant::ImageInput>, String> {
    names
        .iter()
        .map(|name| {
            let data = photos::bytes(name).ok_or_else(|| {
                copy(
                    "A referenced image is missing. Attach it again or start a new conversation.",
                    "引用的图片已缺失，请重新添加或新建对话。",
                )
            })?;
            let mime_type = if data.starts_with(b"\x89PNG") {
                "image/png"
            } else {
                "image/jpeg"
            }
            .into();
            Ok(navi_assistant::ImageInput { mime_type, data })
        })
        .collect()
}

pub(super) fn run_context(session: &Session, images: &[String]) -> Value {
    let drafts: Vec<_> = session
        .messages
        .iter()
        .filter_map(|m| m.capture_id.as_ref())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter_map(|id| capture::get(id))
        .take(8)
        .map(|draft| {
            let mut value = json!({"capture_id":draft.id,"created_at_ms":draft.created_at_ms,
                "age_minutes":(clock::now_ms().saturating_sub(draft.created_at_ms) / 60_000).max(0)});
            crate::features::models::vision::record_context(&mut value, &draft);
            let original = draft.sent_images();
            value["images_available"] = json!(original.iter().all(|name| images.contains(name)));
            if let Some(records) = value["current_records"].as_array_mut() {
                for record in records {
                    if let Some(number) = record["meal"]["source_image"].as_u64() {
                        let mapped = number
                            .checked_sub(1)
                            .and_then(|n| original.get(n as usize))
                            .and_then(|name| images.iter().position(|candidate| candidate == name))
                            .map(|index| index + 1);
                        record["meal"]["source_image"] = json!(mapped);
                    }
                }
            }
            value
        })
        .collect();
    json!({"pending_record_drafts":drafts,"editing_capture":session.editing_capture,
        "record_actions":session.record_actions.iter().rev().take(12).map(|action|json!({
            "capture_id":action.capture_id,"status":action.status,
            "record_count":action.records.len(),"saved_at_ms":action.saved_at_ms
        })).collect::<Vec<_>>(),
        "image_numbers":(1..=images.len()).collect::<Vec<_>>(),
        "question_proposals":session.pending.iter().filter_map(|p|match &p.kind {
            PendingKind::Questions{request,answers}=>Some(json!({"id":p.id,"questions":request.questions,"answers":answers})),
            _=>None,
        }).collect::<Vec<_>>(),
        "extension_proposals":session.pending.iter().filter_map(|p| match &p.kind {
            PendingKind::Extension { proposal } => Some(json!({"proposal_id":p.id,"id":proposal.package.manifest.id,"name":proposal.package.manifest.name,"version":proposal.package.manifest.version,"status":"awaiting_owner_review"})),
            _ => None,
        }).collect::<Vec<_>>(),
        "editing_extension":session.messages.iter().rev().find(|m|m.role==Role::User).and_then(|m|m.editing_extension.as_ref()),
        "extension_receipts":session.messages.iter().rev().filter_map(|m|m.extension_receipt.as_ref()).take(12).collect::<Vec<_>>(),
        "event_review_context":session.messages.iter().rev().find_map(|m|m.event_review_receipt.as_ref()).and_then(|receipt| {
            let reading=receipt.reading()?;
            Some(json!({"source":receipt.snapshot.source,"event_name":receipt.snapshot.event_name,"day":receipt.snapshot.day,"time":receipt.snapshot.time,"facts":receipt.snapshot.facts,"reading":receipt.render(&reading.text),"model":receipt.model}))
        }),
        "model_task_context":session.messages.iter().rev().find_map(|m|m.model_task_receipt.as_ref()).map(|receipt|json!({"source":receipt.source,"task":receipt.task.id,"label":receipt.task.label,"input":receipt.input,"result":receipt.value,"model":receipt.model})),
        "local_context":settings::ready_account().map(|account|crate::features::capture::capture_context::for_request(&account))})
}

/// True when both batches hold meals but none shares a (day, slot): a new meal, not a correction.
fn meal_slots_differ(
    old: &[crate::features::capture::model::Record],
    new: &[crate::features::capture::model::Record],
) -> bool {
    use crate::features::capture::model::Record;
    let keys = |records: &[Record]| -> Vec<String> {
        records
            .iter()
            .filter_map(|r| match r {
                Record::Meal { day, slot, .. } => Some(format!("{day:?}/{slot:?}")),
                _ => None,
            })
            .collect()
    };
    let (old, new) = (keys(old), keys(new));
    !old.is_empty() && !new.is_empty() && !new.iter().any(|k| old.contains(k))
}

pub(crate) fn propose_records(
    session_id: &str,
    value: &Value,
    target: Option<&str>,
) -> Result<Value, String> {
    let mut session = state()
        .with_untracked(|s| s.sessions.iter().find(|v| v.id == session_id).cloned())
        .ok_or("session_missing")?;
    let (images, snapshots, request_id) = state().with_untracked(|s| {
        (
            s.active_images.clone(),
            s.draft_snapshots.clone(),
            s.request_id.clone(),
        )
    });
    let owner = session
        .messages
        .iter()
        .rev()
        .find(|m| m.role == Role::User)
        .ok_or("owner_message_missing")?;
    let owner_text = owner.text.clone();
    let explicit_target = target.or(session.editing_capture.as_deref());
    let explicit_target = explicit_target.map(str::to_owned);
    if let Some(target) = explicit_target.as_deref()
        && owner.record_targets.iter().any(|id| id == target)
    {
        if capture::get(target).is_some() {
            return Ok(json!({"status":"awaiting_confirmation","capture_id":target,
                "note":"This user message already updated the card. Do not apply the same correction twice. A further change requires a new user message."}));
        }
        if let Some(action) = session
            .record_actions
            .iter()
            .find(|a| a.capture_id == target)
        {
            return Ok(json!({"status":action.status,"capture_id":target,
                "note":"This request was already handled. Do not repeat the correction."}));
        }
        return Err("draft_no_longer_pending".into());
    }
    let mut draft = if let Some(id) = explicit_target.as_deref() {
        let expected = snapshots.get(id).ok_or("draft_not_in_request")?;
        let current = capture::get(id).ok_or("draft_no_longer_pending")?;
        if expected != &current {
            return Err("draft_changed_review_again".into());
        }
        if session.editing_capture.is_none()
            && (clock::now_ms().saturating_sub(current.created_at_ms) / 60_000).max(0)
                > IMPLICIT_REVISION_MAX_AGE_MINUTES
        {
            return Err("revision_draft_expired_use_propose_record".into());
        }
        if !current
            .sent_images()
            .iter()
            .all(|name| images.contains(name))
        {
            return Err("draft_images_not_in_request".into());
        }
        current
    } else {
        let mut draft = capture::new();
        draft.id = format!("{request_id}-record");
        draft
    };
    let replaced = explicit_target.is_some().then(|| draft.records.clone());
    record_proposal::apply_with_images(value, &mut draft, &images, &owner_text)?;
    if let Some(old) = replaced {
        if meal_slots_differ(&old, &draft.records) {
            return Err("revision_changes_meal_slot_use_propose_record".into());
        }
        capture::remember_previous(&draft.id, &old);
    }
    if explicit_target.is_none() {
        // A retry of the same submitted message never creates another batch.
        if let Some(existing) = capture::get(&draft.id) {
            if existing.records == draft.records {
                return Ok(json!({"status":"awaiting_confirmation","capture_id":draft.id}));
            }
            return Err("draft_already_proposed".into());
        }
        if let Some(action) = session
            .record_actions
            .iter()
            .find(|a| a.capture_id == draft.id)
        {
            return Ok(
                json!({"status":action.status,"capture_id":draft.id,"note":"This request was already handled. Do not create it again."}),
            );
        }
        if session
            .messages
            .iter()
            .filter_map(|m| m.capture_id.as_deref())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .filter(|id| capture::get(id).is_some())
            .count()
            >= 8
        {
            return Err("too_many_proposals".into());
        }
    }
    if let Some(target) = explicit_target.as_ref()
        && let Some(owner) = session
            .messages
            .iter_mut()
            .rev()
            .find(|m| m.role == Role::User)
    {
        owner.editing_capture = Some(target.clone());
    }
    draft.model = settings::ready_account()
        .map(|a| a.model)
        .unwrap_or_default();
    if let Some(owner) = session
        .messages
        .iter_mut()
        .rev()
        .find(|m| m.role == Role::User)
        && !owner.record_targets.contains(&draft.id)
    {
        owner.record_targets.push(draft.id.clone());
    }
    if let Some(message) = session
        .messages
        .iter_mut()
        .find(|m| m.capture_id.as_deref() == Some(&draft.id))
    {
        message.text = value["text"].as_str().unwrap_or_default().into();
    } else {
        session.messages.push(Message {
            id: id(),
            role: Role::Assistant,
            text: value["text"].as_str().unwrap_or_default().into(),
            capture_id: Some(draft.id.clone()),
            created_at_ms: clock::now_ms(),
            ..Default::default()
        });
    }
    session.editing_capture = None;
    session.updated_at_ms = clock::now_ms();
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        let body = serde_json::to_string(&draft).map_err(|_| "assistant_storage")?;
        tx.execute("INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET body=excluded.body", rusqlite::params![draft.id,draft.created_at_ms,body]).map_err(|_|"assistant_storage")?;
        store::save_session(&tx, &session)?;
        register_active_artifact(
            &tx,
            session_id,
            ArtifactKind::Capture,
            &draft.id,
            &draft.input,
            session.updated_at_ms,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    capture::load()?;
    publish(session);
    Ok(
        json!({"status":"awaiting_confirmation","capture_id":draft.id,"note":"Editable draft only. No business record has been saved."}),
    )
}

pub(crate) fn ask_questions(session_id: &str, args: &Value) -> Result<Value, String> {
    let question_id = id();
    let blocks = json!([{"type":"tool_use","id":question_id,"name":"ask_user","input":args}]);
    let request =
        AskUser::parse(&question_id, args, blocks).map_err(|_| "capture_invalid_questions")?;
    if let Some(existing) = state().with_untracked(|s| {
        s.sessions
            .iter()
            .find(|v| v.id == session_id)
            .and_then(|session| {
                session.pending.iter().find(|p| {
                    matches!(&p.kind,
            PendingKind::Questions {request: prior, ..} if prior.questions == request.questions)
                })
            })
            .map(|p| p.id.clone())
    }) {
        return Ok(json!({"status":"awaiting_confirmation","proposal_id":existing}));
    }
    propose(
        session_id,
        PendingKind::Questions {
            request,
            answers: Vec::new(),
        },
    )
}

pub fn answer_questions(
    expected: &str,
    answers: Vec<AskAnswer>,
    text: String,
    selection: context::Selection,
) -> Result<(), String> {
    let mut session = ensure_session()?;
    let index = session
        .pending
        .iter()
        .position(|p| p.id == expected)
        .ok_or("question_no_longer_pending")?;
    let PendingKind::Questions { request, .. } = &session.pending[index].kind else {
        return Err("question_no_longer_pending".into());
    };
    request
        .validate_answers(&answers, &text, !session.attachments.is_empty())
        .map_err(|_| "invalid_question_answers")?;
    let mut lines = Vec::new();
    for answer in answers {
        let question = request
            .questions
            .iter()
            .find(|q| q.id == answer.question_id)
            .ok_or("invalid_question_answers")?;
        let selected = answer
            .option_id
            .as_ref()
            .and_then(|id| question.options.iter().find(|o| &o.id == id));
        lines.push(format!(
            "{}: {}",
            question.text,
            selected.map(|o| o.label.as_str()).unwrap_or(&answer.text)
        ));
    }
    if !text.trim().is_empty() {
        lines.push(text);
    }
    if lines.is_empty() {
        lines.push(copy("Skip optional questions", "跳过可选问题"));
    }
    session.composer = lines.join("\n");
    // Retain the question until send is accepted; prepare_send resolves this ID
    // atomically with the new owner message.
    local(|c| store::save_session(c, &session))?;
    state().update(|s| s.answering = Some(expected.into()));
    publish(session.clone());
    let result = send(session.composer, selection);
    if result.is_err() {
        state().update(|s| s.answering = None);
    }
    result
}

pub fn select_capture_session(capture_id: &str) -> Result<(), String> {
    if let Some(session_id) = local(|c| store::session_ids_for_capture(c, capture_id))?
        .into_iter()
        .next()
    {
        select_segment(&session_id)?;
    } else {
        let draft = capture::get(capture_id).ok_or("draft_missing")?;
        let session = adopt_draft(&draft)?;
        refresh_summaries();
        select_segment(&session.id)?;
    }
    focus_capture(capture_id);
    Ok(())
}

fn draft_session(draft: &Draft) -> Session {
    let mut session = Session {
        id: format!("conversation-{}", draft.id),
        title: draft.input.chars().take(48).collect(),
        created_at_ms: draft.created_at_ms,
        updated_at_ms: draft.created_at_ms,
        ..Default::default()
    };
    if session.title.is_empty() {
        session.title = copy("Photo record", "图片记录");
    }
    if draft.transcript.is_empty() {
        session.composer = draft.input.clone();
        session.attachments = draft.staged_images();
    } else {
        // Keep owner corrections and questions visible without replaying legacy
        // provider tool identities through the new agent runtime.
        for turn in &draft.transcript {
            let (role, text, images) = match turn {
                Turn::Owner { text, images, .. } => (Role::User, text.clone(), images.clone()),
                Turn::ToolAnswer {
                    text,
                    answers,
                    images,
                    ..
                } => {
                    let mut lines = answers
                        .iter()
                        .map(|answer| {
                            format!(
                                "{}: {}",
                                answer.question_id,
                                answer.option_id.as_deref().unwrap_or(&answer.text)
                            )
                        })
                        .collect::<Vec<_>>();
                    if !text.is_empty() {
                        lines.push(text.clone());
                    }
                    (Role::User, lines.join("\n"), images.clone())
                }
                Turn::AskUser { request } => (
                    Role::Assistant,
                    request
                        .questions
                        .iter()
                        .map(|q| q.text.clone())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    Vec::new(),
                ),
                Turn::Assistant {
                    records, questions, ..
                } => (
                    Role::Assistant,
                    if questions.is_empty() && *records == 1 {
                        copy("Prepared 1 record", "已准备 1 条记录")
                    } else if questions.is_empty() {
                        copy(
                            &format!("Prepared {records} records"),
                            &format!("已准备 {records} 条记录"),
                        )
                    } else {
                        questions
                            .iter()
                            .map(|q| q.text.clone())
                            .collect::<Vec<_>>()
                            .join("\n")
                    },
                    Vec::new(),
                ),
            };
            session.messages.push(Message {
                id: id(),
                role,
                text,
                images,
                created_at_ms: draft.created_at_ms,
                ..Default::default()
            });
        }
        if let Some(first) = session.messages.iter_mut().find(|m| m.role == Role::User)
            && first.images.is_empty()
            && let Some(photo) = &draft.photo
        {
            first.images.push(photo.clone());
        }
        session.composer = draft.correction.clone();
        session.attachments = draft.staged_images();
    }
    session.messages.push(Message {
        id: id(),
        role: Role::Assistant,
        text: String::new(),
        capture_id: Some(draft.id.clone()),
        created_at_ms: draft.created_at_ms,
        ..Default::default()
    });
    session.editing_capture = draft.records.is_empty().then(|| draft.id.clone());
    if let Some(request) = draft.pending_ask_user() {
        session.pending.push(PendingAction {
            id: id(),
            kind: PendingKind::Questions {
                request: request.clone(),
                answers: draft.answers.clone(),
            },
        });
    }
    session
}

/// Admit a locally proposed record into the same durable review flow as an
/// assistant proposal. No model request or domain write takes place here.
pub(crate) fn open_extension_records(
    provider: crate::features::extensions::extension_proposal::ExtensionReceipt,
    records: &[Value],
) -> Result<(), String> {
    if !provider.check() {
        return Err("invalid extension provenance".into());
    }
    // The same structured input parser used by the assistant owns domain
    // validation. Missing but editable fields stay missing; inferred accounts
    // require the same explicit review. No model transcript is fabricated.
    let label = format!(
        "{}: {} · {} v{}",
        copy("Extension proposal", "扩展提案"),
        provider.name,
        provider.id,
        provider.version
    );
    let proposal = record_proposal::parse(&json!({"text": label, "records": records}))?;
    let mut draft = capture::new();
    draft.input = label;
    draft.evidence = proposal
        .records
        .iter()
        .map(record_proposal::account_evidence)
        .collect();
    draft.records = proposal.records;
    for record in &mut draft.records {
        if let crate::features::capture::model::Record::Meal { estimate, .. } = record {
            for food in &mut estimate.foods {
                if food.source == navi_health::nutrition::FoodSource::Estimate {
                    food.source = navi_health::nutrition::FoodSource::ExtensionEstimate;
                }
            }
        }
    }
    draft.status = crate::features::capture::model::Status::Ready;
    draft.extension_origin = Some(provider);
    let mut session = draft_session(&draft);
    session.composer.clear();
    let owner = id();
    session.messages.insert(
        0,
        Message {
            id: owner.clone(),
            role: Role::User,
            text: draft.input.clone(),
            created_at_ms: session.created_at_ms,
            ..Default::default()
        },
    );
    let run = RunStart {
        task_id: id(),
        thread_id: MAIN_THREAD_ID.into(),
        segment_id: session.id.clone(),
        turn_id: owner.clone(),
        run_id: id(),
        message_id: owner,
        title: session.title.clone(),
        started_at_ms: session.created_at_ms,
        parent_task: None,
    };
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        let body = serde_json::to_string(&draft).map_err(|_| "assistant_storage")?;
        tx.execute(
            "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
            rusqlite::params![draft.id, draft.created_at_ms, body],
        )
        .map_err(|_| "assistant_storage")?;
        store::append_segment(&tx, MAIN_THREAD_ID, &session)?;
        store::start_run(&tx, &run)?;
        store::register_artifact(
            &tx,
            &run.run_id,
            ArtifactKind::Capture,
            &draft.id,
            &draft.input,
            session.updated_at_ms,
        )?;
        store::finish_run(
            &tx,
            &run.run_id,
            RunStatus::Succeeded,
            session.updated_at_ms,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    capture::load()?;
    publish(session);
    select_capture_session(&draft.id)
}

fn adopt_draft(draft: &Draft) -> Result<Session, String> {
    let session = draft_session(draft);
    local(|c| store::append_segment(c, MAIN_THREAD_ID, &session))?;
    Ok(session)
}

/// Unify retained photo drafts before the app loads its capture and assistant
/// mirrors. No model work, photo copying or business write is performed.
/// An invalid row or collision leaves the old inventory untouched.
pub(super) fn migrate_pending_meals() -> Result<(), String> {
    use crate::features::capture::{
        legacy_meal::{MealOrigin, PendingMeal, PendingStatus},
        model::{MealImage, Record, Status as DraftStatus},
    };
    use navi_health::recognition::Recognition;
    local(|connection| {
        let tx = connection
            .unchecked_transaction()
            .map_err(|e| e.to_string())?;
        let rows = {
            let mut query = tx
                .prepare("SELECT id,created_at_ms,body FROM meal_drafts ORDER BY created_at_ms")
                .map_err(|e| e.to_string())?;
            query
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
        if rows.is_empty() {
            return Ok(());
        }
        for (source_id, at, body) in rows {
            let meal: PendingMeal = serde_json::from_str(&body).map_err(|e| e.to_string())?;
            if !meal.is_valid() || meal.id != source_id || meal.created_at_ms != at {
                return Err("invalid meal draft".into());
            }
            let has_foods = !meal.foods.is_empty();
            let slot = match meal.slot {
                navi_health::meal::MealSlot::Breakfast => copy("Breakfast", "早餐"),
                navi_health::meal::MealSlot::Lunch => copy("Lunch", "午餐"),
                navi_health::meal::MealSlot::Dinner => copy("Dinner", "晚餐"),
                navi_health::meal::MealSlot::Snack => copy("Snack", "加餐"),
            };
            let input = format!("{} {} · {}", copy("Meal photo", "餐食照片"), meal.day, slot);
            let status_text = match meal.status {
                PendingStatus::Analyzing => copy(
                    "The earlier recognition was interrupted. Send again to continue.",
                    "上次识别已中断，重新发送即可继续。",
                ),
                PendingStatus::Failed => copy(
                    "The earlier recognition failed. Send again to continue.",
                    "上次识别失败，重新发送即可继续。",
                ),
                PendingStatus::NoFood => copy(
                    "The earlier recognition found no food. Send again with a description.",
                    "上次识别未发现食物，补充描述后重新发送。",
                ),
                PendingStatus::Ready => String::new(),
            };
            let draft = Draft {
                id: source_id.clone(),
                created_at_ms: at,
                input: input.clone(),
                correction: String::new(),
                photo: None,
                attachments: Vec::new(),
                answers: Vec::new(),
                records: vec![Record::Meal {
                    day: meal.day,
                    slot: meal.slot,
                    estimate: Recognition {
                        title: meal.title.clone(),
                        foods: meal.foods,
                        skipped: meal.skipped,
                    },
                    source_image: MealImage::Number(1),
                }],
                evidence: Vec::new(),
                question: String::new(),
                transcript: vec![Turn::Owner {
                    text: input.clone(),
                    photo: true,
                    images: vec![meal.photo],
                }],
                status: if has_foods {
                    DraftStatus::Ready
                } else {
                    DraftStatus::Failed
                },
                model: meal.model.clone().unwrap_or_default(),
                extension_origin: None,
                legacy_meal: Some(MealOrigin {
                    status: meal.status,
                    model: meal.model,
                    prompt_version: meal.prompt_version,
                }),
            };
            let mut session = draft_session(&draft);
            if let Some(card) = session.messages.last_mut() {
                card.text = status_text;
            }
            if !has_foods {
                // The owner sees the original date/slot and image; normal Send
                // (with model consent) explicitly revises this exact card.
                session.composer = input;
                session.editing_capture = Some(draft.id.clone());
            }
            tx.execute(
                "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
                rusqlite::params![
                    draft.id,
                    at,
                    serde_json::to_string(&draft).map_err(|e| e.to_string())?
                ],
            )
            .map_err(|e| e.to_string())?;
            store::create_session(&tx, &session)?;
            tx.execute("DELETE FROM meal_drafts WHERE id=?1", [source_id])
                .map_err(|e| e.to_string())?;
        }
        store::validate_conversation_drafts(&tx)?;
        tx.commit().map_err(|e| e.to_string())
    })
}

pub(super) fn migrate_drafts() -> Result<(), String> {
    let linked = local(store::linked_capture_ids)?;
    for draft in capture::all() {
        if !linked.contains(&draft.id) {
            adopt_draft(&draft)?;
        }
    }
    Ok(())
}

pub(super) fn clear_receipts() {
    RECEIPTS.with(|r| r.borrow_mut().clear());
}

pub fn set_question_answers(expected: &str, answers: &[AskAnswer]) -> Result<(), String> {
    let mut session = ensure_session()?;
    let proposal = session
        .pending
        .iter_mut()
        .find(|p| p.id == expected)
        .ok_or("question_no_longer_pending")?;
    let PendingKind::Questions {
        request,
        answers: stored,
    } = &mut proposal.kind
    else {
        return Err("question_no_longer_pending".into());
    };
    request
        .validate_answers(answers, "staged", false)
        .map_err(|_| "invalid_question_answers")?;
    *stored = answers.to_vec();
    local(|c| store::save_session(c, &session))?;
    publish(session);
    Ok(())
}

pub(super) fn import_proposal(
    session: &mut Session,
    index: usize,
    value: Value,
) -> Result<(), String> {
    let source = session.pending[index].id.clone();
    let mut draft = capture::new();
    draft.id = format!("{source}-record");
    record_proposal::apply(&value, &mut draft)?;
    session.messages.push(Message {
        id: id(),
        role: Role::Assistant,
        text: value["text"].as_str().unwrap_or_default().into(),
        capture_id: Some(draft.id.clone()),
        created_at_ms: clock::now_ms(),
        ..Default::default()
    });
    session.pending.remove(index);
    session.updated_at_ms = clock::now_ms();
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        let body = serde_json::to_string(&draft).map_err(|_| "assistant_storage")?;
        tx.execute(
            "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
            rusqlite::params![draft.id, draft.created_at_ms, body],
        )
        .map_err(|_| "assistant_storage")?;
        store::save_session(&tx, session)?;
        store::resolve_artifact(
            &tx,
            &session.id,
            &source,
            ArtifactStatus::Completed,
            session.updated_at_ms,
        )?;
        store::register_followup_artifact(
            &tx,
            &session.id,
            &source,
            ArtifactKind::Capture,
            &draft.id,
            &draft.input,
            session.updated_at_ms,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })
}

pub(super) fn migrate_proposals() -> Result<(), String> {
    let ids = local(store::session_ids_with_record_proposals)?;
    if ids.is_empty() {
        return Ok(());
    }
    for id in ids {
        let mut session = local(|c| store::session(c, &id))?.ok_or("session_missing")?;
        while let Some((index, value)) =
            session
                .pending
                .iter()
                .enumerate()
                .find_map(|(i, p)| match &p.kind {
                    PendingKind::Records { proposal } => Some((i, proposal.clone())),
                    _ => None,
                })
        {
            import_proposal(&mut session, index, value)?;
        }
    }
    capture::load()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user_photo_message(id: &str, at_ms: i64, targets: &[&str]) -> Message {
        Message {
            id: id.into(),
            role: Role::User,
            images: vec!["lunch.jpg".into()],
            record_targets: targets.iter().map(|t| (*t).into()).collect(),
            created_at_ms: at_ms,
            ..Default::default()
        }
    }

    #[test]
    fn stale_or_settled_photo_is_not_reused_on_later_turns() {
        let noon = 1_765_253_700_000i64;
        let five_min = noon + 5 * 60_000;
        let evening = noon + 6 * 3_600_000;

        // Recent photo with no draft yet (e.g. ask_user follow-up): reused.
        let active_ask = Session {
            messages: vec![user_photo_message("u1", noon, &[])],
            ..Default::default()
        };
        assert_eq!(
            recent_reusable_images(&active_ask, five_min, |_| false),
            vec!["lunch.jpg".to_owned()]
        );

        // Same photo 6 hours later (evening): NOT reused.
        assert!(recent_reusable_images(&active_ask, evening, |_| true).is_empty());

        // Recent photo whose draft is still pending: reused.
        let pending = Session {
            messages: vec![user_photo_message("u1", noon, &["pending-draft-id"])],
            ..Default::default()
        };
        assert_eq!(
            recent_reusable_images(&pending, five_min, |id| id == "pending-draft-id"),
            vec!["lunch.jpg".to_owned()]
        );

        // Recent photo whose draft is already settled (not in pending store): NOT reused.
        let settled = Session {
            messages: vec![user_photo_message("u1", noon, &["settled-draft-id"])],
            ..Default::default()
        };
        assert!(recent_reusable_images(&settled, five_min, |_| false).is_empty());
    }

    #[test]
    fn revise_record_tool_only_exposed_when_allowed() {
        let without = super::super::assistant_tools::specs_for(false);
        assert!(!without.iter().any(|t| t.name == "revise_record"));
        assert!(without.iter().any(|t| t.name == "propose_record"));

        let with = super::super::assistant_tools::specs_for(true);
        assert!(with.iter().any(|t| t.name == "revise_record"));
        assert!(with.iter().any(|t| t.name == "propose_record"));
    }
}
