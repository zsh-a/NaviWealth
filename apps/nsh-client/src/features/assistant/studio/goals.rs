//! Goal cards use the same current segment, pending queue and atomic receipts
//! as edits. A model can never confirm its own proposal.
use super::*;
use crate::features::goals::{self, Change};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub changes: Vec<Change>,
    pub receipt: CardReceipt,
}
impl Card {
    pub fn valid(&self) -> bool {
        (1..=6).contains(&self.changes.len())
            && self.changes.iter().enumerate().all(|(i, c)| {
                c.valid()
                    && !self.changes[..i]
                        .iter()
                        .any(|old| old.after.id == c.after.id)
            })
    }
    pub fn label(&self) -> String {
        match self.receipt {
            CardReceipt::Pending => copy("Review goals", "核对目标"),
            CardReceipt::Completed => copy("Goals saved", "已保存目标"),
            CardReceipt::Dismissed => copy("Goals discarded", "已放弃目标修改"),
            CardReceipt::Undone => copy("Goal changes undone", "已撤销目标修改"),
        }
    }
}

pub(crate) fn propose(session: &str, args: &Value) -> Result<Value, String> {
    let changes = goals::tools::proposal(args)?;
    let mut s = running(session)?;
    let same = |old: &Card| {
        old.receipt == CardReceipt::Pending
            && old.changes.len() == changes.len()
            && old
                .changes
                .iter()
                .zip(&changes)
                .all(|(a, b)| a.before == b.before && a.after.plan == b.after.plan)
    };
    if let Some(old) = s
        .messages
        .iter()
        .find(|m| matches!(m.exhibit.as_deref(),Some(Exhibit::Goals(c)) if same(c)))
    {
        link_existing_artifact(&s, ArtifactKind::Response, &old.id, &old.text)?;
    } else {
        append(
            &mut s,
            Exhibit::Goals(Card {
                changes,
                receipt: CardReceipt::Pending,
            }),
        )?;
        publish(s);
    }
    Ok(json!({"status":"awaiting_confirmation","saved":false}))
}

pub(crate) fn decide(
    message: &str,
    expected: &Card,
    mut changes: Vec<Change>,
    receipt: CardReceipt,
) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    let mut s = current().ok_or("session_missing")?;
    let row = s
        .messages
        .iter_mut()
        .find(|m| m.id == message)
        .ok_or("message_missing")?;
    let Some(Exhibit::Goals(card)) = row.exhibit.as_deref_mut() else {
        return Err("invalid_goal".into());
    };
    if card != expected {
        return Err("goal_changed".into());
    }
    let undo = receipt == CardReceipt::Undone;
    match (card.receipt, receipt) {
        (CardReceipt::Pending, CardReceipt::Dismissed) => {}
        (CardReceipt::Pending, CardReceipt::Pending | CardReceipt::Completed) => {
            if changes.iter().any(|item| {
                !expected
                    .changes
                    .iter()
                    .any(|c| c.before == item.before && c.after.id == item.after.id)
            }) {
                return Err("goal_changed".into());
            }
            for item in &mut changes {
                item.after.effective = Some(clock::today());
            }
            card.changes = changes;
        }
        (CardReceipt::Completed, CardReceipt::Undone) if changes::can_undo_edit(message) => {}
        _ => return Err("goal_changed".into()),
    }
    card.receipt = receipt;
    if !card.valid() {
        return Err("invalid_goal".into());
    }
    row.text = card.label();
    let committed = card.changes.clone();
    s.updated_at_ms = clock::now_ms().max(s.updated_at_ms);
    let updates = local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        let stored = store::session(&tx, &s.id)?.ok_or("session_missing")?;
        if !stored.messages.iter().any(|m| {
            m.id == message && matches!(m.exhibit.as_deref(),Some(Exhibit::Goals(g)) if g==expected)
        }) {
            return Err("goal_changed".into());
        }
        let updates = if matches!(receipt, CardReceipt::Completed | CardReceipt::Undone) {
            Some(goals::apply(&tx, &committed, undo)?)
        } else {
            None
        };
        store::save_session(&tx, &s)?;
        store::touch_artifact_tasks(&tx, &s.id, message, s.updated_at_ms)?;
        tx.commit().map_err(|_| "assistant_storage")?;
        Ok(updates)
    })?;
    batch(|| {
        if let Some(apply) = updates {
            apply();
            let key = (s.id.clone(), message.to_owned());
            state().update(|st| {
                if undo {
                    st.edit_undos.remove(&key);
                } else {
                    st.edit_undos.insert(key);
                }
            });
        }
        publish(s);
    });
    Ok(())
}
