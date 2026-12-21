//! Attribution belongs to the proposed field. A provider cannot mark a value
//! as locally approved, and every replacement reply starts a fresh review.
use crate::features::capture::model::{AskAnswer, Draft, Record, Turn};
use navi_finance::account::Account;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceSource {
    Text,
    Image,
    Inferred,
    Favorite,
    History,
    Owner,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldEvidence {
    pub field: String,
    pub source: EvidenceSource,
    pub reason: String,
}

fn fields(record: &Record) -> &'static [&'static str] {
    match record {
        Record::Money { .. } => &[
            "day",
            "amount",
            "currency",
            "account",
            "other_account",
            "category",
            "time",
            "payee",
            "note",
        ],
        Record::Meal { .. } => &[
            "day",
            "time",
            "slot",
            "title",
            "foods",
            "grams",
            "nutrition",
        ],
        Record::Weight { .. } => &["day", "time", "weight_kg"],
        Record::Trade { .. } => &[
            "day", "security", "kind", "quantity", "price", "amount", "fee", "cash", "currency",
        ],
        Record::Balance { .. } => &["day", "account", "actual"],
        Record::Price { .. } => &["day", "security", "price", "currency"],
        Record::Note { .. } => &["day", "text"],
        Record::Account { .. } => &["day", "name", "purpose", "currency", "opening"],
        Record::Budget { .. } => &["day", "monthly"],
    }
}

pub(super) fn account<'a>(record: &'a Record, field: &str) -> Option<&'a Account> {
    match (record, field) {
        (Record::Money { draft, .. }, "account") => draft.account.as_ref(),
        (Record::Money { draft, .. }, "other_account") => draft.other_account.as_ref(),
        (Record::Trade { cash, .. }, "cash") => cash.as_ref(),
        (Record::Balance { account, .. }, "account") => Some(account),
        _ => None,
    }
}

impl Draft {
    /// Called by the field editor or the explicit suggestion-approval button.
    pub fn mark_owner_field(&mut self, index: usize, field: &str) {
        let Some(record) = self.records.get(index) else {
            return;
        };
        if !fields(record).contains(&field) {
            return;
        }
        self.evidence.resize_with(self.records.len(), Vec::new);
        let row = &mut self.evidence[index];
        row.retain(|e| e.field != field);
        row.push(FieldEvidence {
            field: field.into(),
            source: EvidenceSource::Owner,
            reason: String::new(),
        });
    }

    /// Reverse a transfer while keeping each funding account's evidence and approval with it.
    pub(crate) fn swap_transfer_accounts(&mut self, index: usize) {
        if let Some(Record::Money { draft, .. }) = self.records.get_mut(index)
            && draft.kind == navi_finance::recognition::Kind::Transfer
        {
            std::mem::swap(&mut draft.account, &mut draft.other_account);
            if let Some(fields) = self.evidence.get_mut(index) {
                for evidence in fields {
                    match evidence.field.as_str() {
                        "account" => evidence.field = "other_account".into(),
                        "other_account" => evidence.field = "account".into(),
                        _ => {}
                    }
                }
            }
        }
    }

    /// Model evidence cannot resolve a different date on the owner's behalf.
    pub fn conflicting_day(
        &self,
        index: usize,
        requested: Option<navi_health::meal::Day>,
    ) -> Option<navi_health::meal::Day> {
        let requested = requested?;
        let record = self.records.get(index)?;
        if record.day() == requested
            || matches!(
                record,
                Record::Budget { .. } | Record::Account { opening: None, .. }
            )
        {
            return None;
        }
        let confirmed = self.evidence.get(index).is_some_and(|row| {
            row.iter()
                .any(|e| e.field == "day" && e.source == EvidenceSource::Owner)
        });
        (!confirmed).then_some(requested)
    }

    pub fn needs_day_choice(&self, requested: Option<navi_health::meal::Day>) -> bool {
        (0..self.records.len()).any(|index| self.conflicting_day(index, requested).is_some())
    }

    pub fn account_needs_approval(&self, index: usize, field: &str, known: &[Account]) -> bool {
        let Some(selected) = self.records.get(index).and_then(|r| account(r, field)) else {
            return false;
        };
        match self
            .evidence
            .get(index)
            .and_then(|row| row.iter().find(|e| e.field == field))
            .map(|e| e.source)
        {
            Some(EvidenceSource::Owner) => false,
            Some(EvidenceSource::Text) | None => {
                // A shared display name alone cannot identify the debit or credit account.
                let ambiguous = matches!(self.records[index], Record::Money { .. })
                    && known.iter().any(|a| {
                        a.is_cash()
                            && a.name().eq_ignore_ascii_case(selected.name())
                            && a.currency() == selected.currency()
                            && a.kind() != selected.kind()
                    });
                !self.owner_named(if ambiguous {
                    selected.as_str()
                } else {
                    selected.name()
                })
            }
            _ => true,
        }
    }

    fn owner_named(&self, label: &str) -> bool {
        // Verify a *model-selected account* against owner evidence. This
        // check never classifies intent or selects an account itself.
        let name = label.to_lowercase();
        let mentions = |s: &str| {
            let text = s.to_lowercase();
            text.match_indices(&name).any(|(i, _)| {
                let touches_word = |a: Option<char>, b: Option<char>| {
                    a.is_some_and(|c| c.is_ascii_alphanumeric())
                        && b.is_some_and(|c| c.is_ascii_alphanumeric())
                };
                !touches_word(text[..i].chars().next_back(), name.chars().next())
                    && !touches_word(
                        name.chars().next_back(),
                        text[i + name.len()..].chars().next(),
                    )
            })
        };
        if mentions(&self.input) {
            return true;
        }
        self.transcript.iter().any(|turn| match turn {
            Turn::Owner { text, .. } => mentions(text),
            Turn::ToolAnswer {
                call_id,
                answers,
                text,
                ..
            } => {
                mentions(text)
                    || answers.iter().any(|answer| {
                        mentions(&answer.text)
                            || self.selected_label(call_id, answer).is_some_and(mentions)
                    })
            }
            _ => false,
        })
    }

    fn selected_label(&self, call_id: &str, answer: &AskAnswer) -> Option<&str> {
        let option_id = answer.option_id.as_ref()?;
        let request = self.transcript.iter().find_map(|turn| match turn {
            Turn::AskUser { request } if request.call_id == call_id => Some(request),
            _ => None,
        })?;
        let question = request
            .questions
            .iter()
            .find(|q| q.id == answer.question_id)?;
        question
            .options
            .iter()
            .find(|o| &o.id == option_id)
            .map(|o| o.label.as_str())
    }
}

pub fn accounts_approved(draft: &Draft, known: &[Account]) -> bool {
    draft
        .records
        .iter()
        .enumerate()
        .all(|(i, _)| row_accounts_approved(draft, i, known))
}

pub(super) fn row_accounts_approved(draft: &Draft, i: usize, known: &[Account]) -> bool {
    ["account", "other_account", "cash"]
        .iter()
        .all(|f| !draft.account_needs_approval(i, f, known))
}
