use super::*;
use crate::features::health::weights;
use crate::features::{capture::model::Record, dining, review::notes};
mod records;
use navi_finance::{journal::Source, money, repository};
pub use records::Patch;
use records::{Change, Snapshot};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub rows: Vec<Change>,
    pub receipt: EditState,
}

/// The receipt is the state. Directory and task queries read this exact tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum EditState {
    Pending,
    #[serde(rename = "dismissed")]
    Discarded,
    #[serde(rename = "completed")]
    Applied {
        selected: Vec<String>,
    },
    Undone {
        selected: Vec<String>,
        at_ms: i64,
    },
}

impl EditState {
    pub fn selected(&self) -> Option<&[String]> {
        match self {
            Self::Pending => None,
            Self::Discarded => Some(&[]),
            Self::Applied { selected } | Self::Undone { selected, .. } => Some(selected),
        }
    }
}
fn expense(t: &Transaction) -> Option<&Account> {
    if t.postings.len() != 2
        || matches!(t.source, Source::Investment { .. } | Source::BalanceCheck)
        || t.own_postings().count() != 1
    {
        return None;
    }
    t.postings
        .iter()
        .find(|p| p.account.kind() == AccountKind::Expenses)
        .map(|p| &p.account)
}
impl Edit {
    pub fn valid(&self) -> bool {
        (1..=10).contains(&self.rows.len())
            && self.rows.iter().enumerate().all(|(i, row)| {
                row.pair().is_ok() && self.rows[..i].iter().all(|a| a.key() != row.key())
            })
            && !matches!(self.receipt, EditState::Undone { at_ms, .. } if at_ms < 0)
            && match &self.receipt {
                EditState::Pending | EditState::Discarded => true,
                EditState::Applied { selected } | EditState::Undone { selected, .. } => {
                    !selected.is_empty()
                        && selected.len() <= self.rows.len()
                        && selected.iter().enumerate().all(|(i, id)| {
                            !selected[..i].contains(id) && self.rows.iter().any(|r| r.key() == *id)
                        })
                }
            }
    }

    pub fn remap_photos(&mut self, remap: impl Fn(&mut String)) {
        for row in &mut self.rows {
            if let Change {
                before: Snapshot::Meal(m),
                ..
            } = row
                && let Some(name) = &mut m.photo
            {
                remap(name);
            }
        }
    }

    fn replacements(
        &self,
        chosen: &[String],
        undo: bool,
    ) -> Result<Vec<(Snapshot, Snapshot)>, String> {
        if !matches!(
            (&self.receipt, undo),
            (EditState::Pending, false) | (EditState::Applied { .. }, true)
        ) || !self.valid()
        {
            return Err("invalid_edit".into());
        }
        let mut result = Vec::new();
        for row in &self.rows {
            if chosen.contains(&row.key()) {
                let (before, after) = row.pair()?;
                result.push(if undo {
                    (after, before)
                } else {
                    (before, after)
                });
            }
        }
        if result.len() != chosen.len() {
            return Err("invalid_selection".into());
        }
        if undo {
            // Reverse dependent moves, e.g. moving two weights back one day.
            result.reverse();
        }
        Ok(result)
    }
}

pub fn propose_changes(session: &str, args: &Value) -> Result<Value, String> {
    let changes = args["changes"]
        .as_array()
        .filter(|rows| (1..=10).contains(&rows.len()))
        .ok_or("invalid_selection")?;
    let entries = finance::transactions_snapshot();
    let accounts = finance::accounts_snapshot();
    let mut rows = Vec::new();
    for input in changes {
        let patch: Patch =
            serde_json::from_value(input.clone()).map_err(|_| "invalid_tool_arguments")?;
        let row = patch.resolve(&entries)?;
        if let (_, Snapshot::Transaction(next)) = row.pair()? {
            check_allocation(&next, &accounts, dining::is_linked(&next.id))?;
        }
        rows.push(row);
    }
    propose(session, rows)
}

fn check_allocation(entry: &Transaction, accounts: &[Account], linked: bool) -> Result<(), String> {
    if linked && entry.purchase().is_none() {
        return Err("linked_payment_split".into());
    }
    if entry
        .postings
        .iter()
        .any(|p| p.account.kind() == AccountKind::Expenses && !accounts.contains(&p.account))
    {
        return Err("unknown_category".into());
    }
    Ok(())
}

fn propose(session: &str, rows: Vec<Change>) -> Result<Value, String> {
    let edit = Edit {
        rows,
        receipt: EditState::Pending,
    };
    if !edit.valid() {
        return Err("invalid_record_change".into());
    }
    let mut s = running(session)?;
    if let Some(existing) = s
        .messages
        .iter()
        .find(|m| matches!(m.exhibit.as_deref(), Some(Exhibit::Edit(e)) if e == &edit))
    {
        link_existing_artifact(&s, ArtifactKind::Response, &existing.id, &existing.text)?;
    } else {
        append(&mut s, Exhibit::Edit(edit))?;
        publish(s);
    }
    Ok(json!({"status":"awaiting explicit app confirmation, not saved"}))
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

fn change_error(code: &str) -> String {
    match code {
        "invalid_day" => copy("Use YYYY-MM-DD for the date.", "请按 YYYY-MM-DD 填写日期。"),
        "invalid_time" => copy("Use HH:MM for the time.", "请按 HH:MM 填写时间。"),
        "unknown_category" | "invalid_category" => copy(
            "Choose an existing expense category.",
            "请选择已有的支出分类。",
        ),
        "invalid_allocation" => copy(
            "Use different categories and positive amounts that add up to the payment.",
            "请使用不同的支出分类，金额须为正且合计等于原付款。",
        ),
        "linked_payment_split" => copy(
            "A linked meal payment cannot be split.",
            "已关联饮食的付款不能拆分。",
        ),
        "unchanged_record" => copy("Deselect unchanged records.", "请取消勾选没有变化的记录。"),
        _ => copy(
            "Check the edited fields and try again.",
            "请检查修改内容后重试。",
        ),
    }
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
        copy("Records updated", "记录已更新")
    };
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        // Require both sides of the receipt to still match before changing
        // any row. A restored conversation or a partial conflict cannot win.
        let saved = store::session(&tx, &s.id)?.ok_or("session_missing")?;
        if !saved.messages.iter().any(|m| {
            m.id == message && matches!(m.exhibit.as_deref(),Some(Exhibit::Edit(e)) if *e==expected)
        }) {
            return Err(copy(
                "The review changed. Open it again.",
                "核对内容已变化，请重新打开。",
            ));
        }
        save_updates(&tx, &updates, s.updated_at_ms)?;
        store::save_session(&tx, &s)?;
        store::touch_artifact_tasks(&tx, &s.id, message, s.updated_at_ms)?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    batch(|| {
        if !updates.is_empty() {
            let key = (s.id.clone(), message.to_owned());
            state().update(|st| {
                if undo {
                    st.edit_undos.remove(&key);
                } else {
                    st.edit_undos.insert(key);
                }
            });
            let mut entries = Vec::new();
            for (original, next) in updates {
                match next {
                    Snapshot::Transaction(t) => entries.push(t),
                    Snapshot::Meal(meal) => meals::publish_saved(meal),
                    Snapshot::Weight(w) => {
                        if let Snapshot::Weight(old) = original
                            && old.day != w.day
                        {
                            weights::reflect_day(old.day);
                        }
                        weights::reflect_day(w.day);
                    }
                    Snapshot::Note { day, text } => notes::publish_saved(day, text),
                }
            }
            if !entries.is_empty() {
                finance::publish_edits(entries);
            }
        }
        publish(s);
    });
    Ok(())
}

fn save_updates(
    tx: &rusqlite::Transaction<'_>,
    updates: &[(Snapshot, Snapshot)],
    now: i64,
) -> Result<(), String> {
    let conflict = || {
        copy(
            "A record changed. Nothing was updated.",
            "有记录已变更，本次没有修改任何记录。",
        )
    };
    let storage = |_| copy("Could not update records.", "记录修改失败。");
    let mut ledger = None;
    for (before, after) in updates {
        match (before, after) {
            (Snapshot::Transaction(original), Snapshot::Transaction(next)) => {
                if ledger.is_none() {
                    ledger = Some((
                        repository::transactions(tx).map_err(storage)?,
                        repository::accounts(tx).map_err(storage)?,
                    ));
                }
                let (entries, accounts) = ledger.as_ref().ok_or("assistant_storage")?;
                if !entries.contains(original) {
                    return Err(conflict());
                }
                let linked = dining::for_payment(tx, &next.id)
                    .map_err(|_| "assistant_storage")?
                    .is_some();
                check_allocation(next, accounts, linked).map_err(|code| change_error(&code))?;
                repository::save_in_transaction(tx, next).map_err(storage)?;
            }
            (Snapshot::Weight(original), Snapshot::Weight(next)) => {
                weights::correct_time(tx, original, next)?;
            }
            (Snapshot::Meal(original), Snapshot::Meal(next)) => {
                if navi_health::store::meal(tx, &original.id)
                    .map_err(|_| "assistant_storage")?
                    .as_ref()
                    != Some(original)
                {
                    return Err(conflict());
                }
                navi_health::store::save_meal(tx, next).map_err(|_| "assistant_storage")?;
            }
            (
                Snapshot::Note {
                    day,
                    text: original,
                },
                Snapshot::Note { text: next, .. },
            ) => {
                let written = tx
                    .execute(
                        "UPDATE review_notes SET text=?1,updated_at_ms=?2 WHERE day=?3 AND text=?4",
                        rusqlite::params![next, now, day.to_string(), original],
                    )
                    .map_err(|_| "assistant_storage")?;
                if written != 1 {
                    return Err(conflict());
                }
            }
            _ => return Err("invalid_edit".into()),
        }
    }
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
