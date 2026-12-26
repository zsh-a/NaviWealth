//! Conversation composition and record cards. The model may only prepare drafts;
//! the existing capture transaction remains the sole confirmation boundary.
use super::*;
use crate::{
    features::capture::{
        model::{AskAnswer, AskUser, Draft, PortionBasis, Record, Turn},
        record_proposal, workflow as capture,
    },
    infrastructure::{backup::bundle as backup_bundle, photos},
};
use std::collections::{HashMap, HashSet};

pub(super) const SELECTED: &str = crate::infrastructure::kv_key!("assistant.thread.selected");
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
    let was_unsent = change.draft.has_unsent();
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
    batch(|| {
        // Recount across segments only when a draft appears or disappears.
        if was_unsent != change.draft.has_unsent() {
            refresh_summaries();
        }
        mutate_session(&change.id, |session| {
            session.title = change.title;
            session.updated_at_ms = change.updated_at_ms;
            session.composer = change.draft.text;
            session.composer_day = change.draft.day;
            session.context = change.draft.context;
            session.attachments = change.draft.attachments;
            session.editing_capture = change.draft.editing_capture;
            session.editing_extension = change.draft.editing_extension;
        });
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

pub(super) fn edit_context(
    edit: impl FnOnce(&mut super::studio::DraftContext),
) -> Result<(), String> {
    edit_composer(false, |change| {
        edit(&mut change.draft.context);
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

/// Start a follow-up in the same conversation without replacing an unsent draft.
pub fn start_question(text: String) -> Result<(), String> {
    validate_composer(&text)?;
    start_prompt(|edit| {
        edit.draft.text = text;
    })
}

pub fn start_skill(skill: &studio::skills::Skill) -> Result<(), String> {
    start_prompt(|edit| {
        edit.draft.context.skill = Some(studio::skills::Run {
            title: skill.title.clone(),
            source: studio::workspace()
                .skills
                .iter()
                .find(|saved| saved.current == *skill)
                .map(studio::skills::Saved::revision),
        });
        edit.draft.text = skill.prompt.clone();
        if !edit.has_messages && !edit.draft.context.named {
            edit.title = skill.title.clone();
        }
    })
}

pub fn follow_up(request: &studio::Request) -> Result<(), String> {
    start_prompt(|edit| {
        edit.draft.context.lens = Some(request.lens());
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
            change.draft.context.lens = Some(scope);
        } else {
            let refs = &mut change.draft.context.references;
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

/// Continue starts a new turn of the same task. The editable draft has no
/// authority to send, and no prior tool request is reissued.
pub fn continue_task(attempt_id: &str) -> Result<(), String> {
    let (segment, turn) = with_current(|s| {
        let session = s?;
        let (owner, attempt, _) = session.retry_attempt()?;
        (attempt.id == attempt_id).then(|| (session.id.clone(), owner.id.clone()))
    })
    .ok_or("request_not_retryable")?;
    let task = local(|c| store::task_for_turn(c, &segment, &turn))?;
    edit_composer(true, |change| {
        if !change.draft.text.is_empty() || change.id != segment {
            return Err("request_not_retryable".into());
        }
        change.draft.text = copy(
            "Continue from the last completed step. Check existing results first and do not repeat completed actions.",
            "请先核对已有结果，从上次中断处继续，不要重复已完成的操作。",
        );
        change.draft.context.resume_task = task;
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
            change.draft.context.resume_task = None;
            change.draft.editing_extension = None;
            change.draft.context.skill = None;
        }
        if !change.draft.context.named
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
        if !change.draft.context.named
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
            .chain(s.running())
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
    Batch { id: String, records: Rc<[Record]> },
}

pub(crate) fn historical_receipt(segment: &str, id: &str) -> Result<store::RecordAction, String> {
    local(|c| store::record_action(c, segment, id))
        .map_err(|_| copy("Could not open this receipt", "无法打开这张凭证"))?
        .ok_or_else(|| copy("This receipt is no longer available", "这张凭证已不可用"))
}

/// Resolve only the receipt behind this meal. Edits to saved food or weight
/// invalidate the calculation; deleting the thread leaves no second copy.
pub(crate) fn saved_portion(meal: &navi_health::meal::Meal) -> Option<Box<PortionBasis>> {
    let (batch, index) = meal.id.rsplit_once('-')?;
    let index = index.parse::<usize>().ok()?;
    if index >= 10 || capture::record_id(batch, index) != meal.id {
        return None;
    }
    let action = local(|c| {
        for id in store::session_ids_for_capture(c, batch)? {
            if let Some(action) = store::record_action(c, &id, batch)? {
                return Ok(Some(action));
            }
        }
        Ok(None)
    })
    .ok()??;
    match action.records.into_iter().nth(index)? {
        Record::Meal {
            estimate, portion, ..
        } if action.status == store::RecordStatus::Saved && estimate.foods == meal.foods => portion,
        _ => None,
    }
}

pub fn saved_target(action: &store::RecordAction) -> Result<SavedTarget, String> {
    if action.status != store::RecordStatus::Saved {
        return Err("saved_record_missing".into());
    }
    let id = action.capture_id.as_str();
    if let [single] = action.records.as_slice() {
        let record_id = capture::record_id(id, 0);
        match single {
            Record::Money { .. }
                if crate::features::finance::ledger::transactions_snapshot()
                    .iter()
                    .any(|t| t.id == record_id) =>
            {
                return Ok(SavedTarget::Transaction(record_id));
            }
            Record::Meal { .. } if crate::features::health::meals::get(&record_id).is_some() => {
                return Ok(SavedTarget::Meal(record_id));
            }
            Record::Balance { account, .. } => {
                return Ok(SavedTarget::Account(account.to_string()));
            }
            Record::Trade { security, .. } => {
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
            if photos::archived(name) {
                return Err(copy(
                    "Download the original in Manage storage before sending.",
                    "图片已归档，请先在「管理存储空间」下载原图再发送。",
                )
                .to_owned());
            }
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

pub(super) fn offered_drafts(session: &Session) -> impl Iterator<Item = Draft> + '_ {
    let mut seen = HashSet::new();
    session
        .editing_capture
        .iter()
        .chain(
            session
                .messages
                .iter()
                .rev()
                .filter_map(|m| m.capture_id.as_ref()),
        )
        .filter(move |id| seen.insert(*id))
        .filter_map(|id| capture::get(id))
        .take(8)
}

/// References are one-based within the images sent in this request, not
/// within the original draft. Never expose a private photo filename.
fn record_context(record: &Record, original: &[String], images: &[String]) -> Value {
    use navi_finance::{assets, holdings::format_units, money::format};
    let mut value = match record {
        Record::Money { day, draft, .. } => json!({"kind":"money","day":day,"money":draft}),
        Record::Meal {
            day,
            time,
            slot,
            estimate,
            payment,
            ..
        } => {
            let foods: Vec<_> = estimate
                .foods
                .iter()
                .map(|food| json!({"name":food.name,"grams":food.grams}))
                .collect();
            json!({"kind":"meal","day":day,"time":time,"slot":slot,"existing_payment":payment.as_ref().map(|p|json!({"id":p.entry.id,"diners":p.diners,"delivery":p.delivery})),"meal":{"title":estimate.title,"foods":foods}})
        }
        Record::Weight { day, kg, time, .. } => {
            json!({"kind":"weight","day":day,"time":time,"weight_kg":kg})
        }
        Record::Trade {
            day,
            security,
            currency,
            kind,
            quantity,
            price,
            amount,
            fee,
            cash,
        } => {
            let dividend = *kind == navi_finance::holdings::Kind::Dividend;
            json!({"kind":"trade","day":day,"trade":{"security":security,"currency":currency,"kind":kind,
                "quantity":(!dividend).then(|| format_units(*quantity)), "unit_price":(!dividend).then(|| format_units(*price)),
                "amount":dividend.then(|| format(*amount)),"fee":format(*fee),"cash":cash}})
        }
        Record::Balance {
            day,
            account,
            actual,
        } => json!({"kind":"balance","day":day,
            "balance":{"account":account,"actual":format(assets::displayed(account,*actual))}}),
        Record::Price {
            day,
            security,
            currency,
            price,
        } => json!({"kind":"price","day":day,
            "price":{"security":security,"currency":currency,"unit_price":format_units(*price)}}),
        Record::Note { day, text } => json!({"kind":"note","day":day,"note":text}),
        Record::Account {
            day,
            account,
            purpose,
            opening,
        } => json!({"kind":"account","day":day,
            "account":{"name":account.name(),"purpose":purpose,"currency":account.currency(),
                "opening":opening.map(|v| format(assets::displayed(account,v)))}}),
        Record::Budget { day, monthly } => {
            json!({"kind":"budget","day":day,"budget":{"monthly":monthly.map(format)}})
        }
    };
    let numbers = record.image_numbers();
    if !numbers.is_empty() {
        let positions = numbers
            .iter()
            .filter_map(|n| {
                let name = original.get(usize::from(n.checked_sub(1)?))?;
                images
                    .iter()
                    .position(|image| image == name)
                    .map(|index| index + 1)
            })
            .collect::<Vec<_>>();
        value["images"] = json!(positions);
    }
    value
}

fn draft_context(draft: Draft, images: &[String]) -> Value {
    let original = draft.sent_images();
    let records = draft
        .records
        .iter()
        .map(|record| record_context(record, &original, images))
        .collect::<Vec<_>>();
    json!({
        "capture_id":draft.id,
        "created_day":clock::day_of(draft.created_at_ms),
        "created_at_ms":draft.created_at_ms,
        "age_minutes":(clock::now_ms().saturating_sub(draft.created_at_ms) / 60_000).max(0),
        "images_available":original.iter().all(|name| images.contains(name)),
        "current_records":records,
    })
}

pub(super) fn run_context(session: &Session, images: &[String]) -> Value {
    let drafts: Vec<_> = offered_drafts(session)
        .map(|draft| draft_context(draft, images))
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
        "local_context":crate::features::capture::capture_context::for_request()})
}

/// Only conversation tools can attach a journal entry. Never parse a
/// transaction provided by a model or extend the extension import schema.
/// Resolve the optional pricing basis before capture parses the foods, so
/// review, corrections and nutrient totals all see the same edible weights.
fn weigh_portion(
    row: &mut Value,
    basis: Value,
    payment: Option<&crate::features::dining::PaymentProposal>,
) -> Result<PortionBasis, String> {
    use navi_finance::{currency::Currency, money};
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Basis {
        amount: Option<String>,
        currency: Option<Currency>,
        price: String,
        basis_grams: u16,
        memory_revision: Option<String>,
    }
    let basis: Basis = serde_json::from_value(basis).map_err(|_| "invalid_portion")?;
    if row["kind"] != "meal" || !(1..=1000).contains(&basis.basis_grams) {
        return Err("invalid_portion".into());
    }
    let positive = |s: &str| {
        navi_finance::money::parse(s, false)
            .filter(|&n| n > 0)
            .map(i128::from)
            .ok_or("invalid_portion")
    };
    let price = positive(&basis.price)?;
    let supplied = basis.amount.as_deref().map(positive).transpose()?;
    let amount = if let Some(link) = payment {
        let (unit, paid) = link.entry.purchase().ok_or("payment_unavailable")?;
        let share = money::shared_cost(paid, link.diners, 1, 0).ok_or("invalid_payment")?;
        if basis.currency != Some(unit) {
            return Err("payment_portion_mismatch".into());
        }
        match supplied {
            Some(food) if food <= i128::from(share) => food,
            None if link.diners == 1 && !link.delivery => i128::from(paid),
            _ => return Err("payment_portion_mismatch".into()),
        }
    } else {
        supplied.ok_or("invalid_portion")?
    };
    let numerator = amount * i128::from(basis.basis_grams) * 10;
    let tenths = u32::try_from((numerator + price / 2) / price).map_err(|_| "invalid_portion")?;
    let foods = row
        .pointer_mut("/meal/foods")
        .and_then(Value::as_array_mut)
        .ok_or("invalid_portion")?;
    let weights = foods
        .iter()
        .map(|f| f["grams"].as_f64())
        .collect::<Option<Vec<_>>>()
        .ok_or("invalid_portion")?;
    let portions =
        navi_health::nutrition::allocate_grams(&weights, tenths).ok_or("invalid_portion")?;
    for (food, grams) in foods.iter_mut().zip(portions) {
        food["grams"] = json!(grams);
    }
    Ok(PortionBasis {
        amount: i64::try_from(amount).map_err(|_| "invalid_portion")?,
        price: i64::try_from(price).map_err(|_| "invalid_portion")?,
        currency: basis.currency,
        basis_grams: basis.basis_grams,
        memory_revision: basis.memory_revision,
        original_grams: weights,
        from_payment: supplied.is_none(),
    })
}

fn apply_records(
    value: &Value,
    draft: &mut Draft,
    images: &[String],
    owner: &Message,
    resolver: &recall::Resolver,
) -> Result<(), String> {
    use crate::features::dining::PaymentProposal;
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Link {
        id: String,
        diners: u16,
        delivery: bool,
    }
    let mut proposal = value.clone();
    let mut links = Vec::new();
    let mut portions = Vec::new();
    let mut used = HashSet::new();
    for (i, row) in proposal["records"]
        .as_array_mut()
        .ok_or("invalid_tool_arguments")?
        .iter_mut()
        .enumerate()
    {
        let fields = row.as_object_mut().ok_or("invalid_tool_arguments")?;
        let basis = fields.remove("weighed_portion");
        let payment = if let Some(link) = fields.remove("existing_payment").filter(|v| !v.is_null())
        {
            if row["kind"] != "meal" {
                return Err("invalid_tool_arguments".into());
            }
            let link: Link = serde_json::from_value(link).map_err(|_| "invalid_tool_arguments")?;
            if !used.insert(link.id.clone()) {
                return Err("duplicate_payment_link".into());
            }
            Some(PaymentProposal::prepare(
                &link.id,
                link.diners,
                link.delivery,
            )?)
        } else {
            None
        };
        if let Some(basis) = basis {
            let portion = weigh_portion(row, basis, payment.as_deref())?;
            if portion
                .memory_revision
                .as_ref()
                .is_some_and(|id| !resolver.shared(id))
            {
                return Err("unknown_pricing_memory".into());
            }
            portions.push((i, portion));
        }
        if let Some(link) = payment {
            links.push((i, link));
        }
    }
    record_proposal::apply_with_images(&proposal, draft, images, &owner.text)?;
    for (i, basis) in portions {
        let Some(Record::Meal { portion, .. }) = draft.records.get_mut(i) else {
            return Err("invalid_tool_arguments".into());
        };
        *portion = Some(Box::new(basis));
    }
    for (i, link) in links {
        if draft.records.iter().any(|record| match record {
            Record::Money { day, draft, .. } => link.matches_expense(*day, draft),
            _ => false,
        }) {
            return Err("payment_already_in_batch".into());
        }
        let Some(Record::Meal { payment, .. }) = draft.records.get_mut(i) else {
            return Err("invalid_tool_arguments".into());
        };
        *payment = Some(link);
    }
    Ok(())
}

pub(crate) fn propose_records(
    session_id: &str,
    value: &Value,
    target: Option<&str>,
    resolver: &recall::Resolver,
    available: &[navi_assistant::ToolSpec],
) -> Result<Value, String> {
    let mut session = state()
        .with_untracked(|s| s.sessions.iter().find(|v| v.id == session_id).cloned())
        .ok_or("session_missing")?;
    let (images, snapshots, request_id) = state()
        .with_untracked(|s| {
            s.active
                .as_ref()
                .filter(|a| a.start.segment_id == session_id)
                .map(|a| {
                    (
                        a.images.clone(),
                        a.draft_snapshots.clone(),
                        a.start.turn_id.clone(),
                    )
                })
        })
        .ok_or("run_missing")?;
    let owner = session
        .messages
        .iter()
        .rev()
        .find(|m| m.role == Role::User)
        .ok_or("owner_message_missing")?;
    if let Some(selected) = session.editing_capture.as_deref()
        && target.is_some_and(|id| id != selected)
    {
        return Err("draft_not_in_request".into());
    }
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
    apply_records(value, &mut draft, &images, owner, resolver)?;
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
    // Invalid or already handled requests keep their original diagnostic.
    // Only a new, valid draft requires context before it can end the turn.
    // Tool discovery for a different task is not a meal lookup. A photo alone
    // has no reliable merchant or timestamp to match before the model sees it.
    if available.iter().any(|t| t.name == "read_records")
        && explicit_target.is_none()
        && !owner.images.is_empty()
    {
        for record in &draft.records {
            if let Record::Meal { day, .. } = record
                && !resolver.checked_meal(*day)
                && (resolver.needs_task
                    || (available.iter().any(|t| t.name == "read_goals")
                        && crate::features::goals::all()?
                            .iter()
                            .any(|g| super::model::RecordKind::Meal.relevant_goal(g, *day)))
                    || crate::features::dining::purchases(
                        &crate::features::finance::ledger::transactions_snapshot(),
                        *day,
                    )
                    .next()
                    .is_some())
            {
                return Err("call_find_actions_with_related_meal_and_day".into());
            }
        }
    }
    if resolver.needs_task {
        return Err("call_find_actions_with_task_before_record".into());
    }
    if let Some(old) = replaced {
        capture::remember_previous(&draft.id, &old);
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
        // Preserve corrections and questions as messages without replaying tool calls.
        for (index, turn) in draft.transcript.iter().enumerate() {
            // The live card below already represents the final proposal. Keep
            // earlier proposals and real questions in their original order.
            if index + 1 == draft.transcript.len()
                && !draft.records.is_empty()
                && matches!(turn, Turn::Assistant { questions, .. } if questions.is_empty())
            {
                continue;
            }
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
        if let Record::Meal { estimate, .. } = record {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_image_references_are_scoped_to_this_request() {
        let record = Record::Weight {
            day: "2026-12-20".parse().unwrap(),
            kg: 72.5,
            time: None,
            images: vec![2],
        };
        let original = ["meal.jpg".into(), "scale.jpg".into()];
        let changed = record_context(
            &record,
            &original,
            &["scale.jpg".into(), "receipt.jpg".into()],
        );
        assert_eq!(changed["images"], json!([1]));
        assert!(!changed.to_string().contains(".jpg"));
        assert_eq!(
            record_context(&record, &original, &original[..1])["images"],
            json!([])
        );
    }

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
        let without = super::super::assistant_tools::specs_for(Default::default());
        assert!(!without.iter().any(|t| t.name == "revise_record"));
        assert!(without.iter().any(|t| t.name == "propose_record"));

        let with = super::super::assistant_tools::specs_for(super::super::assistant_tools::Offer {
            revise: true,
            ..Default::default()
        });
        assert!(with.iter().any(|t| t.name == "revise_record"));
        assert!(with.iter().any(|t| t.name == "propose_record"));
    }
}

#[cfg(test)]
mod portion_tests {
    use super::*;
    use crate::features::dining::{PaymentProposal, tests::payment};

    #[test]
    fn weighed_food_respects_linked_currency_fees_and_shares() {
        let mut link = PaymentProposal {
            entry: payment("2026-12-24".parse().unwrap()),
            delivery: true,
            diners: 2,
        };
        let mut row = json!({"kind":"meal","meal":{"foods":[{"grams":100}]}});
        let mut basis = json!({"currency":"CNY","price":"4","basis_grams":100});
        assert!(weigh_portion(&mut row, basis.clone(), Some(&link)).is_err());
        basis["amount"] = json!("5.02");
        assert!(weigh_portion(&mut row, basis.clone(), Some(&link)).is_err());
        basis["amount"] = json!("4.80");
        weigh_portion(&mut row, basis.clone(), Some(&link)).unwrap();
        assert_eq!(row["meal"]["foods"][0]["grams"], 120.0);
        basis["currency"] = json!("USD");
        assert!(weigh_portion(&mut row, basis, Some(&link)).is_err());
        link.diners = 1;
        let basis = json!({"currency":"CNY","price":"4","basis_grams":100});
        assert!(weigh_portion(&mut row, basis.clone(), Some(&link)).is_err());
        assert!(weigh_portion(&mut row, basis, None).is_err());
        weigh_portion(
            &mut row,
            json!({"amount":"18","price":"4","basis_grams":100}),
            None,
        )
        .unwrap();
        assert_eq!(row["meal"]["foods"][0]["grams"], 450.0);
    }
}
