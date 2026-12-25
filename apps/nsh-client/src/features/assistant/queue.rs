//! Drafts survive restart; permission to deliver them belongs only to a live run.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Delivery {
    Steer,
    After,
    Interrupt,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Queued {
    pub id: String,
    pub text: String,
    pub mode: Delivery,
}

pub fn items() -> Vec<Queued> {
    with_current(|s| s.map(|s| s.context.outbox.clone()).unwrap_or_default())
}

pub fn active(id: &str) -> bool {
    state().with(|s| {
        s.active.is_some()
            && s.running() == s.selected.as_ref()
            && s.permits.iter().any(|p| p == id)
    })
}

pub fn live() -> Option<(u64, String)> {
    state().with(|s| {
        let active = s.active.as_ref()?;
        let running = &active.start.segment_id;
        (Some(running) == s.selected.as_ref()).then(|| (active.generation, running.clone()))
    })
}

fn check_target(session: &Session) -> bool {
    settings::ready_account()
        .is_some_and(|a| session.model_target.as_ref() == Some(&access::target(&a)))
        && consented()
}

pub fn enqueue(text: String, mode: Delivery) -> Result<(), String> {
    if live().is_none() || !with_current(|s| s.is_some_and(check_target)) || text.trim().is_empty()
    {
        return Err(copy(
            "The request changed. Check your draft.",
            "当前任务已变化，请检查草稿。",
        ));
    }
    conversation::validate_composer(&text)?;
    let key = id();
    conversation::edit_outbox(|draft| {
        if draft.text != text
            || !draft.context.references.is_empty()
            || !draft.attachments.is_empty()
            || draft.day.is_some()
        {
            return Err(copy("Check your draft first.", "请先检查草稿。"));
        }
        if draft.context.outbox.len() >= 5 {
            return Err(copy("Up to five messages can wait.", "最多等待 5 条消息。"));
        }
        draft.context.outbox.push(Queued {
            id: key.clone(),
            text: std::mem::take(&mut draft.text),
            mode,
        });
        Ok(())
    })?;
    state().update(|s| s.permits.push(key.clone()));
    if mode == Delivery::Interrupt {
        state().update(|s| s.permits.retain(|p| p.as_str() == key));
        runtime::cancel();
    }
    Ok(())
}

pub fn withdraw(key: &str) -> Result<(), String> {
    conversation::edit_outbox(|draft| {
        let Some(i) = draft.context.outbox.iter().position(|q| q.id == key) else {
            return Err(copy("Already delivered", "已送达"));
        };
        if draft.day.is_some()
            || !draft.context.references.is_empty()
            || !draft.attachments.is_empty()
            || draft.editing_capture.is_some()
            || draft.editing_extension.is_some()
        {
            return Err(copy(
                "Finish the current draft first.",
                "请先处理当前附带日期、引用、图片或修改内容的草稿。",
            ));
        }
        if draft.text.trim().is_empty() {
            draft.text = draft.context.outbox.remove(i).text;
        } else {
            // The old draft stays paused; the send permission is revoked below.
            std::mem::swap(&mut draft.context.outbox[i].text, &mut draft.text);
        }
        conversation::validate_composer(&draft.text)
    })?;
    state().update(|s| s.permits.retain(|p| p != key));
    Ok(())
}

pub fn change(key: &str, mode: Delivery) -> Result<(), String> {
    if !active(key) {
        return Err(copy(
            "Review this draft before sending.",
            "请取回草稿，核对后再发送。",
        ));
    }
    conversation::edit_outbox(|draft| {
        let item = draft
            .context
            .outbox
            .iter_mut()
            .find(|q| q.id == key)
            .ok_or_else(|| copy("Already delivered", "已送达"))?;
        item.mode = mode;
        Ok(())
    })?;
    if mode == Delivery::Interrupt {
        state().update(|s| s.permits.retain(|p| p.as_str() == key));
        runtime::cancel();
    }
    Ok(())
}

pub(super) fn retry_text(session: &Session, owner: &Message) -> String {
    let mut text = owner.text.clone();
    for message in session
        .messages
        .iter()
        .filter(|m| m.correction_for.as_ref() == Some(&owner.id))
    {
        text.push_str("\n\n");
        text.push_str(&message.text);
    }
    text
}

fn awaiting_review(session: &Session) -> bool {
    !session.pending.is_empty()
        || conversation::offered_drafts(session).next().is_some()
        || session.messages.iter().any(|m| {
            matches!(
                m.exhibit.as_deref(),
                Some(studio::Exhibit::Edit(edit)) if edit.receipt == studio::EditState::Pending
            ) || matches!(
                m.exhibit.as_deref(),
                Some(studio::Exhibit::Reminder(card)) if card.receipt == studio::CardReceipt::Pending
            ) || matches!(
                m.exhibit.as_deref(), Some(studio::Exhibit::Goals(card)) if card.receipt==studio::CardReceipt::Pending
            )
        })
}

pub fn pause_reason() -> String {
    with_current(|s| match s {
        Some(s) if awaiting_review(s) => copy(
            "Review pending items before sending.",
            "请先处理待确认内容，再取回发送。",
        ),
        Some(s) if s.status == Status::Interrupted => copy(
            "Interrupted. Review and resend manually.",
            "任务已中断，取回后可重新发送。",
        ),
        Some(s) if s.status == Status::Failed => copy(
            "Previous request failed. Review before sending.",
            "上次请求未完成，请取回核对后发送。",
        ),
        _ => copy(
            "Draft saved. Tap to review before sending.",
            "已保留草稿，点击取回后再发送。",
        ),
    })
}

pub fn discard(key: &str) -> Result<(), String> {
    conversation::edit_outbox(|draft| {
        draft.context.outbox.retain(|q| q.id != key);
        Ok(())
    })?;
    state().update(|s| s.permits.retain(|p| p != key));
    Ok(())
}

pub(super) fn pull() -> Result<Option<String>, String> {
    if live().is_none()
        || !items()
            .iter()
            .any(|q| q.mode == Delivery::Steer && active(&q.id))
    {
        return Ok(None);
    }
    let mut session = current().ok_or("session_missing")?;
    if !check_target(&session) || awaiting_review(&session) {
        return Ok(None);
    }
    let request = state()
        .with_untracked(|s| s.active.as_ref().map(|a| a.start.turn_id.clone()))
        .ok_or("run_missing")?;
    let Some(owner) = session.messages.iter().find(|m| m.id == request) else {
        return Ok(None);
    };
    let mut used = retry_text(&session, owner).chars().count();
    let mut consumed = Vec::new();
    let mut additions = Vec::new();
    let mut full = false;
    session.context.outbox.retain(|q| {
        if q.mode != Delivery::Steer || !active(&q.id) || full {
            return true;
        }
        let text = format!("{}{}", copy("Correction: ", "补充："), q.text);
        used += 2 + text.chars().count();
        if used > 8000 || session.messages.len() >= 1799 {
            full = true;
            return true;
        }
        consumed.push(q.id.clone());
        additions.push(text);
        false
    });
    if additions.is_empty() {
        return Ok(None);
    }
    // One pull creates one native user message, even for several corrections.
    // Timestamp the marker and its enclosing checkpoint together.
    let text = additions.join("\n");
    session.updated_at_ms = session.updated_at_ms.max(clock::now_ms());
    session.messages.push(Message {
        id: id(),
        role: Role::Tool,
        text: text.clone(),
        correction_for: Some(request),
        created_at_ms: session.updated_at_ms,
        ..Default::default()
    });
    local(|c| store::save_session(c, &session))?;
    batch(|| {
        publish(session);
        state().update(|s| s.permits.retain(|id| !consumed.contains(id)));
    });
    Ok(Some(text))
}

pub(super) fn advance(segment: &str, cancelled: bool) {
    let Some(session) = current().filter(|s| s.id == segment && check_target(s)) else {
        return;
    };
    let permitted = |item: &&Queued| state().with_untracked(|s| s.permits.contains(&item.id));
    let next = session
        .context
        .outbox
        .iter()
        .filter(permitted)
        .find(|q| q.mode == Delivery::Interrupt)
        .or_else(|| {
            if cancelled {
                None
            } else {
                session.context.outbox.iter().find(permitted)
            }
        });
    let Some(item) = next else {
        return;
    };
    // A queued follow-up must not consume a separate draft or pending action.
    if awaiting_review(&session)
        || session.editing_capture.is_some()
        || session.editing_extension.is_some()
        || session.composer_day.is_some()
        || !session.attachments.is_empty()
        || !session.context.references.is_empty()
        || session.context.skill.is_some()
        || !network().online()
        || session.messages.len() >= 1000
        || session.history.len() >= 1000
    {
        return;
    }
    if let Err(error) = runtime::send_queued(item) {
        state().update(|s| s.error = Some(error));
    }
}
