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
    with_current(|s| s.map(|s| s.workspace.outbox.clone()).unwrap_or_default())
}

pub fn active(id: &str) -> bool {
    state().with(|s| {
        s.running.is_some() && s.running == s.selected && s.permits.iter().any(|p| p == id)
    })
}

pub fn live() -> Option<(u64, String)> {
    state().with(|s| {
        let running = s.running.as_ref()?;
        (Some(running) == s.selected.as_ref()).then(|| (s.generation, running.clone()))
    })
}

fn check_target(session: &Session) -> bool {
    settings::ready_account()
        .is_some_and(|a| session.model_target.as_ref() == Some(&a.fingerprint()))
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
        if draft.text != text || !draft.attachments.is_empty() || draft.day.is_some() {
            return Err(copy("Check your draft first.", "请先检查草稿。"));
        }
        if draft.workspace.outbox.len() >= 5 {
            return Err(copy("Up to five messages can wait.", "最多等待 5 条消息。"));
        }
        draft.workspace.outbox.push(Queued {
            id: key.clone(),
            text: std::mem::take(&mut draft.text),
            mode,
        });
        Ok(())
    })?;
    state().update(|s| s.permits.push(key));
    if mode == Delivery::Interrupt {
        runtime::cancel();
    }
    Ok(())
}

pub fn withdraw(key: &str) -> Result<(), String> {
    conversation::edit_outbox(|draft| {
        let Some(i) = draft.workspace.outbox.iter().position(|q| q.id == key) else {
            return Err(copy("Already delivered", "已送达"));
        };
        let text = draft.workspace.outbox.remove(i).text;
        draft.text = if draft.text.is_empty() {
            text
        } else {
            format!("{text}\n{}", draft.text)
        };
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
            .workspace
            .outbox
            .iter_mut()
            .find(|q| q.id == key)
            .ok_or_else(|| copy("Already delivered", "已送达"))?;
        item.mode = mode;
        Ok(())
    })?;
    if mode == Delivery::Interrupt {
        runtime::cancel();
    }
    Ok(())
}

// Keep one logical owner turn for retries. The native transcript retains the
// actual injection point and the original tool results.
pub(super) fn pull() -> Result<Option<String>, String> {
    if live().is_none()
        || !items()
            .iter()
            .any(|q| q.mode == Delivery::Steer && active(&q.id))
    {
        return Ok(None);
    }
    let mut session = current().ok_or("session_missing")?;
    if !check_target(&session) || !session.pending.is_empty() {
        return Ok(None);
    }
    let request = state().with_untracked(|s| s.request_id.clone());
    let Some(owner) = session.messages.iter_mut().find(|m| m.id == request) else {
        return Ok(None);
    };
    let mut consumed = Vec::new();
    let mut additions = Vec::new();
    session.workspace.outbox.retain(|q| {
        if q.mode != Delivery::Steer || !active(&q.id) {
            return true;
        }
        let next = format!(
            "{}\n\n{}{}",
            owner.text,
            copy("Correction: ", "补充："),
            q.text
        );
        if next.chars().count() > 8000 {
            return true;
        }
        owner.text = next;
        consumed.push(q.id.clone());
        additions.push(q.text.clone());
        false
    });
    if additions.is_empty() {
        return Ok(None);
    }
    local(|c| store::save_session(c, &session))?;
    state().update(|s| {
        keep_session(s, session);
        s.permits.retain(|id| !consumed.contains(id));
    });
    Ok(Some(additions.join("\n")))
}

pub(super) fn advance(segment: &str, cancelled: bool) {
    let Some(session) = current().filter(|s| s.id == segment && check_target(s)) else {
        return;
    };
    let permitted = |item: &&Queued| state().with_untracked(|s| s.permits.contains(&item.id));
    let next = session
        .workspace
        .outbox
        .iter()
        .filter(permitted)
        .find(|q| q.mode == Delivery::Interrupt)
        .or_else(|| {
            if cancelled {
                None
            } else {
                session.workspace.outbox.iter().find(permitted)
            }
        });
    let Some(item) = next else {
        return;
    };
    // Never answer a question, revise a proposal, or change a skill's scope
    // just because the previous operation happened to finish.
    if !session.pending.is_empty()
        || session.editing_capture.is_some()
        || session.editing_extension.is_some()
        || session.composer_day.is_some()
        || !session.attachments.is_empty()
        || session.workspace.skill_scope.is_some()
        || session
            .messages
            .iter()
            .rev()
            .take_while(|m| m.role != Role::User)
            .any(|m| m.capture_id.is_some())
        || session
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .is_some_and(|m| m.skill_scope.is_some())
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
