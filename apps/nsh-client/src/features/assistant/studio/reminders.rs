//! A reminder card: the before and after of one saved reminder. The owner's
//! press commits the rule and this receipt together.
use super::*;
use crate::features::reminders::{self, Data, Reminder, Rule};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReminderCard {
    /// The saved reminder being changed; none for a new one.
    pub before: Option<Reminder>,
    /// None removes it.
    pub after: Option<Reminder>,
    pub receipt: ReminderReceipt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderReceipt {
    Pending,
    Dismissed,
    Completed,
    Undone,
}

impl ReminderCard {
    pub fn valid(&self) -> bool {
        let rows = [&self.before, &self.after];
        rows.iter().any(|r| r.is_some())
            && rows.into_iter().flatten().all(Reminder::valid)
            && self
                .before
                .as_ref()
                .zip(self.after.as_ref())
                .is_none_or(|(a, b)| a.id == b.id && !a.same(b))
    }
    pub fn label(&self) -> String {
        use reminders::State;
        let done = self.receipt == ReminderReceipt::Completed;
        match (&self.before, &self.after) {
            (_, None) if done => copy("Reminder removed", "提醒已删除"),
            (_, None) => copy("Remove this reminder?", "删除这条提醒？"),
            (_, Some(next)) if next.state == State::Paused => {
                if done {
                    copy("Reminder paused", "提醒已暂停")
                } else {
                    copy("Pause this reminder?", "暂停这条提醒？")
                }
            }
            _ if done => copy("Reminder is on", "提醒已开启"),
            (Some(_), _) => copy("Change this reminder?", "修改这条提醒？"),
            (None, _) => copy("Set this reminder?", "开启这条提醒？"),
        }
    }
}

pub fn propose_reminder(
    session: &str,
    before: Option<Reminder>,
    after: Option<Reminder>,
) -> Result<(), String> {
    let card = ReminderCard {
        before,
        after,
        receipt: ReminderReceipt::Pending,
    };
    if !card.valid() {
        return Err("reminder_unchanged".into());
    }
    let mut s = running(session)?;
    // A repeated tool call carries a new id for the same new rule.
    let same = |old: &ReminderCard| {
        old.receipt == ReminderReceipt::Pending
            && old.before == card.before
            && old.after.as_ref().map(|r| (&r.rule, r.state, r.resume_on))
                == card.after.as_ref().map(|r| (&r.rule, r.state, r.resume_on))
    };
    if let Some(old) = s
        .messages
        .iter()
        .find(|m| matches!(m.exhibit.as_deref(), Some(Exhibit::Reminder(c)) if same(c)))
    {
        return link_existing_artifact(&s, ArtifactKind::Response, &old.id, &old.text);
    }
    append(&mut s, Exhibit::Reminder(Box::new(card)))?;
    publish(s);
    Ok(())
}

/// A ready-made suggestion becomes the same card, with no model involved.
pub fn offer_reminder(rule: Rule) -> Result<(), String> {
    if busy() || is_archived_segment() {
        return Err(copy(
            "Return to the current conversation first.",
            "请先回到当前对话。",
        ));
    }
    ensure_current()?;
    propose_reminder(
        &selected_segment().ok_or("session_missing")?,
        None,
        Some(Reminder::new(id(), rule)),
    )
}

fn card_mut<'a>(s: &'a mut Session, message: &str) -> Result<&'a mut Message, String> {
    s.messages
        .iter_mut()
        .find(|m| m.id == message && matches!(m.exhibit.as_deref(), Some(Exhibit::Reminder(_))))
        .ok_or_else(|| "message_missing".into())
}

/// Swap the pending rule for one of the card's own tweaks.
pub fn adjust_reminder(message: &str, rule: Rule) -> Result<(), String> {
    change(message, |card, _| {
        rule.check()?;
        let next = card.after.as_mut().ok_or("reminder_missing")?;
        if card.receipt != ReminderReceipt::Pending {
            return Err("invalid_edit".into());
        }
        next.rule = rule;
        Ok(false)
    })
}

/// Turn on, dismiss, or undo. Each checks that the saved reminder is still
/// the one this card was built from.
pub fn decide_reminder(message: &str, next: ReminderReceipt) -> Result<(), String> {
    let data = Data::capture();
    change(message, |card, tx| {
        let (expected, target) = match (card.receipt, next) {
            (ReminderReceipt::Pending, ReminderReceipt::Dismissed) => {
                card.receipt = next;
                return Ok(false);
            }
            (ReminderReceipt::Pending, ReminderReceipt::Completed) => (&card.before, &card.after),
            (ReminderReceipt::Completed, ReminderReceipt::Undone) => (&card.after, &card.before),
            _ => return Err("invalid_edit".into()),
        };
        let saved = expected
            .as_ref()
            .or(target.as_ref())
            .map(|r| reminders::find(tx, &r.id))
            .transpose()
            .map_err(|_| "assistant_storage")?
            .flatten();
        let unchanged = match (expected, &saved) {
            (Some(a), Some(b)) => {
                a.same(b) || (next == ReminderReceipt::Undone && a.rule == b.rule)
            }
            (None, None) => true,
            _ => false,
        };
        if !unchanged {
            return Err(copy(
                "This reminder has changed since. Nothing was updated.",
                "这条提醒之后又改过，本次没有修改。",
            ));
        }
        match target {
            Some(row) => {
                if let reminders::When::Once { at } = row.rule.when
                    && at <= data.now
                {
                    return Err(copy("That time has passed.", "这个时间已经过了。"));
                }
                reminders::put(tx, row, &data)
            }
            None => reminders::remove(tx, &saved.expect("checked above").id).map(|_| ()),
        }
        .map_err(|_| copy("The reminder was not saved.", "提醒没有保存成功。"))?;
        card.receipt = next;
        Ok(true)
    })
}

fn change(
    message: &str,
    apply: impl FnOnce(&mut ReminderCard, &rusqlite::Connection) -> Result<bool, String>,
) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    let mut s = current().ok_or("session_missing")?;
    let expected = card_mut(&mut s, message)?.exhibit.clone();
    s.updated_at_ms = clock::now_ms().max(s.updated_at_ms);
    let now = s.updated_at_ms;
    let segment = s.id.clone();
    let wrote = local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        let stored = store::session(&tx, &segment)?.ok_or("session_missing")?;
        if !stored
            .messages
            .iter()
            .any(|m| m.id == message && m.exhibit == expected)
        {
            return Err(copy(
                "The review changed. Open it again.",
                "核对内容已变化，请重新打开。",
            ));
        }
        let row = card_mut(&mut s, message)?;
        let Some(Exhibit::Reminder(card)) = row.exhibit.as_deref_mut() else {
            return Err("message_missing".into());
        };
        let wrote = apply(card, &tx)?;
        row.text = card.label();
        store::save_session(&tx, &s)?;
        store::touch_artifact_tasks(&tx, &segment, message, now)?;
        tx.commit().map_err(|_| "assistant_storage")?;
        Ok(wrote)
    })?;
    batch(|| {
        if wrote {
            reminders::changed();
        }
        publish(s);
    });
    Ok(())
}
