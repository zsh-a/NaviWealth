//! Saved-record patches describe intent, never replacement database rows.
//! Derive the after-image from the exact before-image for review, commit and undo.
use super::*;
use crate::features::{
    health::meal_labels::{meal_title, slot_name},
    records::record_labels::category_label,
};
use navi_finance::journal::Posting;
use navi_health::meal::{Meal, MealSlot};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub category: Account,
    pub amount: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Patch {
    Transaction {
        id: String,
        payee: Option<String>,
        note: Option<String>,
        parts: Option<Vec<Part>>,
    },
    Meal {
        id: String,
        title: Option<String>,
        slot: Option<MealSlot>,
    },
    Note {
        day: Day,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Snapshot {
    Transaction(Transaction),
    Meal(Meal),
    Note { day: Day, text: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Change {
    Update {
        #[serde(deserialize_with = "snapshot")]
        before: Snapshot,
        patch: Patch,
    },
    // The single-category tool stores one shared target and the original entries.
    Category(Transaction),
}

// The untagged row buffers JSON decimals as arbitrary-precision number
// objects. Recover their numeric representation before decoding nutrients.
fn snapshot<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Snapshot, D::Error> {
    serde_json::from_value(Value::deserialize(d)?).map_err(serde::de::Error::custom)
}

fn line(text: &str, max: usize, optional: bool) -> bool {
    (optional || !text.trim().is_empty())
        && text.chars().count() <= max
        && !text.chars().any(char::is_control)
}

impl Patch {
    pub(super) fn resolve(self, entries: &[Transaction]) -> Result<Change, String> {
        let before = match &self {
            Self::Transaction { id, .. } => Snapshot::Transaction(
                entries
                    .iter()
                    .find(|t| t.id == *id)
                    .cloned()
                    .ok_or("record_missing")?,
            ),
            Self::Meal { id, .. } => Snapshot::Meal(meals::get(id).ok_or("record_missing")?),
            Self::Note { day, .. } => Snapshot::Note {
                day: *day,
                text: notes::between(*day, *day).pop().ok_or("record_missing")?.1,
            },
        };
        Ok(Change::Update {
            before,
            patch: self,
        })
    }

    fn update(&self, before: &Snapshot) -> Result<Snapshot, String> {
        let next = match (self, before) {
            (
                Self::Transaction {
                    id,
                    payee,
                    note,
                    parts,
                },
                Snapshot::Transaction(t),
            ) if id == &t.id
                && t.validate().is_ok()
                && t.own_postings().next().is_some()
                && !matches!(t.source, Source::Investment { .. } | Source::BalanceCheck)
                && !t.postings.iter().any(|p| p.account.is_holding())
                && payee.as_ref().is_none_or(|v| line(v, 200, false))
                && note.as_ref().is_none_or(|v| line(v, 500, true)) =>
            {
                let mut changed = t.clone();
                if let Some(parts) = parts {
                    if !(1..=10).contains(&parts.len()) {
                        return Err("invalid_allocation".into());
                    }
                    let postings = parts
                        .iter()
                        .map(|part| {
                            Ok(Posting {
                                account: part.category.clone(),
                                amount: money::parse(&part.amount, false)
                                    .ok_or("invalid_allocation")?,
                            })
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    let allocated = t
                        .allocate_expense(postings)
                        .map_err(|_| "invalid_allocation")?;
                    if allocated.postings.len() != t.postings.len()
                        || allocated.postings.iter().any(|p| !t.postings.contains(p))
                    {
                        changed = allocated;
                    }
                }
                if let Some(v) = payee {
                    changed.payee = v.trim().to_owned();
                }
                if let Some(v) = note {
                    changed.note = v.trim().to_owned();
                }
                Snapshot::Transaction(changed)
            }
            (Self::Meal { id, title, slot }, Snapshot::Meal(m))
                if id == &m.id
                    && m.is_valid()
                    && m.photo
                        .as_deref()
                        .is_none_or(crate::infrastructure::backup::bundle::is_photo_name)
                    && title.as_ref().is_none_or(|v| line(v, 200, false)) =>
            {
                let mut changed = m.clone();
                if let Some(v) = title {
                    changed.title = Some(v.trim().to_owned());
                }
                if let Some(v) = slot {
                    changed.slot = *v;
                }
                Snapshot::Meal(changed)
            }
            (
                Self::Note { day, text },
                Snapshot::Note {
                    day: old,
                    text: previous,
                },
            ) if day == old && notes::valid(previous) && notes::valid(text) => Snapshot::Note {
                day: *day,
                text: text.trim().to_owned(),
            },
            _ => return Err("invalid_record_change".into()),
        };
        if &next == before {
            return Err("unchanged_record".into());
        }
        Ok(next)
    }
}

impl Change {
    pub fn original_label(&self) -> String {
        match self {
            Self::Update {
                before: Snapshot::Transaction(t),
                patch,
            } => {
                let mut label = transaction_label(t);
                if let Patch::Transaction { parts, note, .. } = patch {
                    if note.is_some() && !t.note.is_empty() {
                        label.push_str(&format!("\n{}", t.note));
                    }
                    if parts.is_some() {
                        label.push_str(&format!("\n{}", distribution(t)));
                    }
                }
                label
            }
            Self::Update {
                before: Snapshot::Meal(m),
                ..
            } => format!(
                "{} · {} · {}",
                m.day,
                slot_name(crate::i18n::s(), m.slot),
                meal_title(m)
            ),
            Self::Update {
                before: Snapshot::Note { day, text },
                ..
            } => format!("{day} · {text}"),
            Self::Category(_) => String::new(),
        }
    }

    pub fn key(&self) -> String {
        match self {
            Self::Category(t) => t.id.clone(),
            Self::Update { before, .. } => match before {
                Snapshot::Transaction(t) => format!("transaction:{}", t.id),
                Snapshot::Meal(m) => format!("meal:{}", m.id),
                Snapshot::Note { day, .. } => format!("note:{day}"),
            },
        }
    }

    pub fn patch(&self) -> Option<&Patch> {
        match self {
            Self::Update { patch, .. } => Some(patch),
            Self::Category(_) => None,
        }
    }

    pub(super) fn pair(&self, category: Option<&Account>) -> Result<(Snapshot, Snapshot), String> {
        match (self, category) {
            (Self::Category(t), Some(category))
                if t.validate().is_ok()
                    && category.kind() == AccountKind::Expenses
                    && expense(t).is_some_and(|old| {
                        old.currency() == category.currency() && old != category
                    }) =>
            {
                let mut next = t.clone();
                next.category_corrected = true;
                for p in &mut next.postings {
                    if p.account.kind() == AccountKind::Expenses {
                        p.account = category.clone();
                    }
                }
                Ok((
                    Snapshot::Transaction(t.clone()),
                    Snapshot::Transaction(next),
                ))
            }
            (Self::Update { before, patch }, None) => Ok((before.clone(), patch.update(before)?)),
            _ => Err("invalid_expense_category_change".into()),
        }
    }
}

fn transaction_label(entry: &Transaction) -> String {
    let Some(payment) = entry.own_postings().next() else {
        return String::new();
    };
    let title = if entry.payee.trim().is_empty() {
        payment.account.name()
    } else {
        &entry.payee
    };
    let amount = crate::i18n::money_format::format(payment.amount, payment.account.currency());
    format!("{} · {title} · {amount}", entry.at.date())
}

fn distribution(t: &Transaction) -> String {
    t.postings
        .iter()
        .filter(|p| p.account.kind() == AccountKind::Expenses)
        .map(|p| {
            format!(
                "{} {}",
                category_label(&p.account),
                crate::i18n::money_format::format(p.amount, p.account.currency())
            )
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

impl Edit {
    pub fn label(&self, row: &Change) -> String {
        let Ok((mut before, mut after)) = row.pair(self.category.as_ref()) else {
            return String::new();
        };
        if self.undone_at_ms.is_some() {
            std::mem::swap(&mut before, &mut after);
        }
        match (before, after) {
            (Snapshot::Transaction(a), Snapshot::Transaction(b)) => {
                let mut lines = vec![transaction_label(&a)];
                if a.payee != b.payee {
                    lines.push(format!("{} → {}", blank(&a.payee), blank(&b.payee)));
                }
                if a.note != b.note {
                    lines.push(format!("{} → {}", blank(&a.note), blank(&b.note)));
                }
                if self.category.is_some() {
                    if let (Some(from), Some(to)) = (expense(&a), expense(&b)) {
                        lines.push(format!("{} → {}", category_label(from), category_label(to)));
                    }
                } else if a.postings != b.postings {
                    lines.push(format!("{} → {}", distribution(&a), distribution(&b)));
                }
                lines.join("\n")
            }
            (Snapshot::Meal(a), Snapshot::Meal(b)) => {
                let s = crate::i18n::s();
                format!(
                    "{} · {} · {}\n→ {} · {}",
                    a.day,
                    slot_name(s, a.slot),
                    meal_title(&a),
                    slot_name(s, b.slot),
                    meal_title(&b)
                )
            }
            (Snapshot::Note { day, text: a }, Snapshot::Note { text: b, .. }) => {
                format!("{day} · {a}\n→ {b}")
            }
            _ => String::new(),
        }
    }
}

fn blank(text: &str) -> &str {
    if text.is_empty() { "—" } else { text }
}
