//! Deletions eligible for an exact inverse. The native detail flow owns
//! attached evidence, scale readings and dining links.
use super::*;
use crate::infrastructure::database;
use navi_health::{
    meal::Meal,
    store::{self, body},
    weight::records::Weight,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Meal { id: String },
    Weight { day: Day },
    Note { day: Day },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Original {
    Meal(Meal),
    Weight {
        weight: Weight,
        revision: i64,
    },
    Note {
        day: Day,
        text: String,
        updated: i64,
    },
}
fn linked() -> String {
    copy(
        "Review the linked records on the detail page.",
        "请在详情页核对关联记录。",
    )
}
fn stale() -> String {
    copy(
        "The original changed. Nothing was saved.",
        "原记录已变化，本次未保存。",
    )
}
impl Target {
    fn read(&self, c: &rusqlite::Connection) -> Result<Original, String> {
        match self {
            Self::Meal { id } => {
                let meal = store::meal(c, id).map_err(|_| stale())?.ok_or_else(stale)?;
                if dining::for_meal(c, id).map_err(|_| stale())?.is_some()
                    || !attachments::read(c, "meal", id)
                        .map_err(|_| stale())?
                        .is_empty()
                {
                    return Err(linked());
                }
                Ok(Original::Meal(meal))
            }
            Self::Weight { day } => {
                let reading = body::reading(c, *day)
                    .map_err(|_| stale())?
                    .ok_or_else(stale)?;
                if reading.measured()
                    || !attachments::read(c, "weight", &day.to_string())
                        .map_err(|_| stale())?
                        .is_empty()
                {
                    return Err(linked());
                }
                Ok(Original::Weight {
                    weight: reading.weight,
                    revision: body::revision(c, *day).map_err(|_| stale())?,
                })
            }
            Self::Note { day } => {
                let (text, updated) = notes::snapshot(c, *day).map_err(|_| stale())?;
                Ok(Original::Note {
                    day: *day,
                    text,
                    updated,
                })
            }
        }
    }
    pub fn resolve(&self) -> Result<Original, String> {
        database::with(|c| self.read(c)).ok_or("assistant_storage")?
    }
}
impl Original {
    pub fn target(&self) -> Target {
        match self {
            Self::Meal(m) => Target::Meal { id: m.id.clone() },
            Self::Weight { weight, .. } => Target::Weight { day: weight.day },
            Self::Note { day, .. } => Target::Note { day: *day },
        }
    }
    pub fn key(&self) -> String {
        match self {
            Self::Meal(m) => format!("meal:{}", m.id),
            Self::Weight { weight, .. } => format!("weight:{}", weight.day),
            Self::Note { day, .. } => format!("note:{day}"),
        }
    }
    pub fn label(&self, restore: bool) -> String {
        let detail = match self {
            Self::Meal(m) => format!(
                "{} · {} · {}",
                m.day,
                crate::features::health::meal_labels::slot_name(crate::i18n::s(), m.slot),
                crate::features::health::meal_labels::meal_title(m)
            ),
            Self::Weight { weight, .. } => format!("{} · {} kg", weight.day, weight.kg),
            Self::Note { day, text, .. } => format!("{day} · {text}"),
        };
        format!(
            "{} · {detail}",
            if restore {
                copy("Restore", "恢复")
            } else {
                copy("Delete", "删除")
            }
        )
    }
    pub fn apply(&self, tx: &rusqlite::Transaction<'_>, restore: bool) -> Result<(), String> {
        if !restore && self.target().read(tx)? != *self {
            return Err(stale());
        }
        match (self, restore) {
            (Self::Meal(m), false) => {
                store::remove_meal_in(tx, &m.id, Some(m))
                    .map_err(|_| stale())?
                    .ok_or_else(stale)?;
            }
            (Self::Meal(m), true) => store::insert_meal(tx, m).map_err(|_| stale())?,
            (Self::Weight { weight, .. }, false) => {
                if !body::remove_weight(tx, weight.day).map_err(|_| stale())? {
                    return Err(stale());
                }
            }
            (Self::Weight { weight, revision }, true) => {
                if body::occupied(tx, weight.day).map_err(|_| stale())?
                    || revision.checked_add(1)
                        != Some(body::revision(tx, weight.day).map_err(|_| stale())?)
                {
                    return Err(stale());
                }
                body::save_weight(tx, weight).map_err(|_| stale())?;
            }
            (Self::Note { day, text, updated }, false) => {
                if !notes::remove(tx, *day, text, *updated).map_err(|_| stale())? {
                    return Err(stale());
                }
            }
            (Self::Note { day, text, updated }, true) => {
                notes::insert(tx, *day, text, *updated).map_err(|_| stale())?
            }
        }
        Ok(())
    }
    pub fn publish(self, restore: bool) {
        match self {
            Self::Meal(m) => {
                if restore {
                    meals::reflect(m)
                } else {
                    meals::forget(&m.id)
                }
            }
            Self::Weight { weight, .. } => crate::app::changes::ChangeSet::weight(weight.day),
            Self::Note { day, text, .. } => notes::reflect(day, restore.then_some(text)),
        }
    }
}
