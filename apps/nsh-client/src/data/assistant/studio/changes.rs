use super::*;
use crate::domain::capture::Record;
use navi_finance::{journal::Source, money, repository};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub rows: Vec<Transaction>,
    pub category: Account,
    pub committed: Option<Vec<String>>,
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
        self.category.kind() == AccountKind::Expenses
            && (1..=10).contains(&self.rows.len())
            && self.rows.iter().enumerate().all(|(i, t)| {
                t.validate().is_ok()
                    && expense(t).is_some_and(|c| {
                        c.currency() == self.category.currency() && c != &self.category
                    })
                    && self.rows[..i].iter().all(|a| a.id != t.id)
            })
            && self.committed.as_ref().is_none_or(|ids| {
                ids.len() <= self.rows.len()
                    && ids.iter().all(|id| self.rows.iter().any(|r| r.id == *id))
            })
    }
    pub fn label(&self, t: &Transaction) -> String {
        let Some(old) = expense(t) else {
            return String::new();
        };
        format!(
            "{} · {} · {}\n{} → {}",
            t.at.date(),
            t.payee,
            crate::domain::money_format::format(t.amount_in(old), old.currency()),
            crate::data::record_labels::category_label(old),
            crate::data::record_labels::category_label(&self.category)
        )
    }
    fn replacements(
        &self,
        entries: &[Transaction],
        chosen: &[String],
    ) -> Result<Vec<Transaction>, String> {
        if self.committed.is_some() || !self.valid() {
            return Err("invalid_edit".into());
        }
        let mut updates = Vec::new();
        for t in &self.rows {
            if !chosen.contains(&t.id) {
                continue;
            }
            if !entries.contains(t) {
                return Err(copy(
                    "Record changed. Review the latest version.",
                    "记录已变更，请重新核对。",
                ));
            }
            let mut changed = t.clone();
            for p in &mut changed.postings {
                if p.account.kind() == AccountKind::Expenses {
                    p.account = self.category.clone();
                }
            }
            updates.push(changed);
        }
        if updates.len() != chosen.len() {
            return Err("invalid_selection".into());
        }
        Ok(updates)
    }
}
pub fn propose_edit(session: &str, args: &Value) -> Result<Value, String> {
    let ids = args["ids"]
        .as_array()
        .filter(|ids| (1..=10).contains(&ids.len()))
        .ok_or("invalid_selection")?;
    let category = Account::parse(assistant_tools::string(args, "category", 200)?)
        .map_err(|_| "invalid_category")?;
    if !finance::accounts_snapshot().contains(&category) {
        return Err("unknown_category".into());
    }
    let entries = finance::transactions_snapshot();
    let rows = ids
        .iter()
        .map(|id| {
            entries
                .iter()
                .find(|t| Some(t.id.as_str()) == id.as_str())
                .cloned()
                .ok_or("record_missing")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let edit = Edit {
        rows,
        category,
        committed: None,
    };
    if !edit.valid() {
        return Err("invalid_expense_category_change".into());
    }
    let mut s = running(session)?;
    if !s
        .messages
        .iter()
        .any(|m| matches!(m.exhibit.as_deref(),Some(Exhibit::Edit(e)) if e==&edit))
    {
        append(&mut s, Exhibit::Edit(edit))?;
        publish(s);
    }
    Ok(json!({"status":"awaiting explicit app confirmation, not saved"}))
}

pub fn apply(message: &str, selected: Vec<String>) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    let mut s = current().ok_or("session_missing")?;
    let row = s
        .messages
        .iter_mut()
        .find(|m| m.id == message)
        .ok_or("message_missing")?;
    let Some(Exhibit::Edit(edit)) = row.exhibit.as_deref_mut() else {
        return Err("invalid_edit".into());
    };
    let updates = edit.replacements(&finance::transactions_snapshot(), &selected)?;
    let expected = edit.clone();
    edit.committed = Some(selected.clone());
    row.text = if updates.is_empty() {
        copy("Changes discarded", "已放弃修改")
    } else {
        copy("Categories updated", "分类已更新")
    };
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        if !selected.is_empty() {
            let entries = repository::transactions(&tx).map_err(|_| "assistant_storage")?;
            expected.replacements(&entries, &selected)?;
            for entry in &updates {
                repository::save_in_transaction(&tx, entry)
                    .map_err(|_| copy("Unable to update categories", "分类修改失败"))?;
            }
        }
        store::save_session(&tx, &s)?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    if !updates.is_empty() {
        finance::publish_categories(updates);
    }
    publish(s);
    Ok(())
}

pub fn duplicate(records: &[Record]) -> Vec<Transaction> {
    let entries = finance::transactions_snapshot();
    let mut matches = Vec::new();
    for record in records {
        let Record::Money { draft, day } = record else {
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
