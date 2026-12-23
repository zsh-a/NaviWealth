use super::*;
use crate::{app::actions::plan, features::capture::model::Record};
use navi_finance::money;
use plan::change_error;
pub use plan::{Edit, EditState, MAX_EDITS, Patch};

pub fn propose_expense_batch(session: &str, args: &Value) -> Result<Value, String> {
    let (edit, unchanged) = plan::expense_batch(args)?;
    let Some(edit) = edit else {
        return Ok(json!({"proposed":0,"unchanged":unchanged}));
    };
    let mut result = propose(session, edit)?;
    result["unchanged"] = json!(unchanged);
    Ok(result)
}
pub fn propose_changes(session: &str, args: &Value) -> Result<Value, String> {
    propose(session, plan::record_changes(args)?)
}

pub(super) fn propose(session: &str, edit: Edit) -> Result<Value, String> {
    let count = edit.rows.len();
    let mut s = running(session)?;
    if let Some(existing) = s
        .messages
        .iter()
        .find(|m| matches!(m.exhibit.as_deref(), Some(Exhibit::Edit(e)) if e.same_request(&edit)))
    {
        link_existing_artifact(&s, ArtifactKind::Response, &existing.id, &existing.text)?;
    } else {
        append(&mut s, Exhibit::Edit(edit))?;
        publish(s);
    }
    Ok(json!({"proposed":count,"status":"awaiting explicit app confirmation, not saved"}))
}

pub fn can_undo_edit(message: &str) -> bool {
    state().with_untracked(|s| {
        s.selected
            .as_ref()
            .is_some_and(|id| s.edit_undos.contains(&(id.clone(), message.into())))
    })
}

pub fn apply(message: &str, selected: Vec<String>, patches: Vec<Patch>) -> Result<(), String> {
    change(message, Decision::Confirm(selected, patches))
}

pub fn undo_edit(message: &str) -> Result<(), String> {
    change(message, Decision::Undo)
}

enum Decision {
    Confirm(Vec<String>, Vec<Patch>),
    Undo,
}

fn change(message: &str, decision: Decision) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    // A closed provider context still owns its original, locally reviewable cards.
    let mut s = current().ok_or("session_missing")?;
    let row = s
        .messages
        .iter_mut()
        .find(|m| m.id == message)
        .ok_or("message_missing")?;
    let Some(Exhibit::Edit(edit)) = row.exhibit.as_deref_mut() else {
        return Err("invalid_edit".into());
    };
    let undo = matches!(decision, Decision::Undo);
    let expected = edit.clone();
    let selected = match decision {
        Decision::Confirm(ids, patches) => {
            if !ids.is_empty() {
                if patches.len() != edit.rows.len() {
                    return Err("invalid_edit".into());
                }
                for (row, patch) in edit.rows.iter_mut().zip(patches) {
                    if ids.contains(&row.key()) {
                        row.patch = patch;
                        row.pair().map_err(|code| change_error(&code))?;
                    }
                }
            }
            ids
        }
        Decision::Undo if can_undo_edit(message) => match &edit.receipt {
            EditState::Applied { selected } => selected.clone(),
            _ => return Err("invalid_edit".into()),
        },
        Decision::Undo => return Err(copy("Undo is no longer available.", "这次修改已无法撤销。")),
    };
    edit.refresh_references()?;
    let irreversible = edit.prevents_undo(&selected);
    let updates = edit.replacements(&selected, undo)?;
    s.updated_at_ms = clock::now_ms().max(s.updated_at_ms);
    row.text = if undo {
        edit.receipt = EditState::Undone {
            selected,
            at_ms: s.updated_at_ms,
        };
        copy("Changes undone", "修改已撤销")
    } else if updates.is_empty() {
        edit.receipt = EditState::Discarded;
        copy("Changes discarded", "已放弃修改")
    } else {
        edit.receipt = EditState::Applied { selected };
        if edit.rows.iter().all(|r| r.patch.is_record()) {
            copy("Records updated", "记录已更新")
        } else {
            copy("Changes saved", "修改已保存")
        }
    };
    let changed = !updates.is_empty();
    let publish_changes = local(|c| {
        updates.commit(
            c,
            s.updated_at_ms,
            |tx| {
                // Require both sides of the receipt to still match before changing
                // any row. A restored conversation or a partial conflict cannot win.
                let saved = store::session(tx, &s.id)?.ok_or("session_missing")?;
                if !saved.messages.iter().any(|m| {
                    m.id == message
                        && matches!(m.exhibit.as_deref(),Some(Exhibit::Edit(e)) if *e==expected)
                }) {
                    return Err(copy(
                        "The review changed. Open it again.",
                        "核对内容已变化，请重新打开。",
                    ));
                }
                Ok(())
            },
            |tx| {
                store::save_session(tx, &s)?;
                store::touch_artifact_tasks(tx, &s.id, message, s.updated_at_ms)
            },
        )
    })?;
    batch(|| {
        if changed {
            let key = (s.id.clone(), message.to_owned());
            state().update(|st| {
                if undo || irreversible {
                    st.edit_undos.remove(&key);
                } else {
                    st.edit_undos.insert(key);
                }
            });
            publish_changes();
        }
        publish(s);
    });
    Ok(())
}

pub fn duplicate(records: &[Record]) -> Vec<Transaction> {
    let entries = finance::transactions_snapshot();
    let mut matches = Vec::new();
    for record in records {
        let Record::Money { draft, day, .. } = record else {
            continue;
        };
        let (Some(account), Some(amount)) = (
            &draft.account,
            draft.amount.as_deref().and_then(|a| money::parse(a, false)),
        ) else {
            continue;
        };
        let signed = if draft.kind == navi_finance::recognition::Kind::Income {
            amount
        } else {
            -amount
        };
        if let Some(t) = entries
            .iter()
            .rev()
            .find(|t| day.days_since(Day(t.at.date())).abs() <= 1 && t.amount_in(account) == signed)
            && !matches.contains(t)
        {
            matches.push(t.clone());
        }
    }
    matches
}
