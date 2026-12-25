//! Learn from the final owner-confirmed portion, never from a chat, a draft,
//! an extension's private data, or the initial estimate itself. No second log.
use super::*;
use crate::{
    features::{dining, finance::ledger, health::meals, settings::preferences},
    infrastructure::database as db,
};
use navi_health::{
    meal::{Meal, MealSlot},
    nutrition::{FoodSource, valid_grams},
};
use rusqlite::Connection;
use std::collections::BTreeMap;

const WINDOW: i32 = 90;
const VISITS: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sample {
    meal: String,
    food: u64,
    pub day: Day,
    pub estimated: f64,
    pub confirmed: f64,
}

impl Sample {
    fn key(&self) -> String {
        format!("{}:{}", self.meal, self.food)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Offer {
    pub merchant: String,
    pub food: String,
    pub slot: MealSlot,
    pub samples: Vec<Sample>,
    pub grams: f64,
    pub hits: usize,
}

impl Offer {
    pub fn wording(&self) -> String {
        let grams = crate::i18n::format::grams(self.grams);
        let meal = crate::features::health::meal_labels::slot_name(crate::i18n::s(), self.slot);
        if crate::i18n::s().lang == navi_health::recognition::Lang::Zh {
            format!(
                "在「{}」吃{}时，「{}」通常为 {grams} g。实称重量优先。",
                self.merchant, meal, self.food
            )
        } else {
            format!(
                "At {} for {}, my usual {} portion is {grams} g. Use a measured weight when available.",
                self.merchant, meal, self.food
            )
        }
    }
}

type Seen = BTreeMap<String, Day>;

/// Count at most one named food per bill. An adjusted weight must converge on
/// the same amount from the same direction on at least five of six visits.
fn select(visits: impl IntoIterator<Item = (String, Meal)>, seen: &Seen) -> Option<Offer> {
    let mut groups: BTreeMap<(String, String, u8), Vec<Sample>> = BTreeMap::new();
    for (payee, meal) in visits {
        let merchant = payee.trim();
        let valid =
            |s: &str| !s.is_empty() && s.chars().count() <= 80 && !s.chars().any(char::is_control);
        if !valid(merchant) {
            continue;
        }
        for food in &meal.foods {
            let name = food.name.trim();
            if !valid(name)
                || matches!(food.source, FoodSource::ExtensionEstimate)
                || meal.foods.iter().filter(|f| f.name.trim() == name).count() != 1
            {
                continue;
            }
            let Some(estimated) = food.estimated_grams.filter(|g| valid_grams(*g)) else {
                continue;
            };
            let rows = groups
                .entry((merchant.to_owned(), name.to_owned(), meal.slot as u8))
                .or_default();
            if rows.len() >= VISITS {
                continue;
            }
            rows.push(Sample {
                meal: meal.id.clone(),
                food: food.id,
                day: meal.day,
                confirmed: food.grams,
                estimated,
            });
            if rows.len() != VISITS || rows.iter().any(|r| seen.contains_key(&r.key())) {
                continue;
            }
            for sample in rows.iter() {
                let grams = sample.confirmed;
                let up = sample.confirmed > sample.estimated;
                let hits = rows
                    .iter()
                    .filter(|v| {
                        v.confirmed == grams
                            && v.estimated != v.confirmed
                            && (v.confirmed > v.estimated) == up
                    })
                    .count();
                if hits >= 5 {
                    return Some(Offer {
                        merchant: merchant.into(),
                        food: name.into(),
                        slot: meal.slot,
                        samples: rows.clone(),
                        grams,
                        hits,
                    });
                }
            }
        }
    }
    None
}

fn source(c: &Connection, today: Day, seen: &Seen) -> Result<Option<Offer>, String> {
    // A split, delivery or shared bill does not establish whose portion this is.
    let mut q = c
        .prepare_cached(
            "SELECT t.payee,m.body FROM meals m
         JOIN meal_payments link ON link.meal_id=m.id
         JOIN dining_bills bill ON bill.transaction_id=link.transaction_id
         JOIN finance_transactions t ON t.id=bill.transaction_id
         WHERE m.day BETWEEN ?1 AND ?2 AND bill.diners=1 AND bill.delivery=0
           AND NOT EXISTS(SELECT 1 FROM meal_payments other
                          WHERE other.transaction_id=bill.transaction_id AND other.meal_id<>m.id)
         ORDER BY m.day DESC,m.logged_at_ms DESC,m.id LIMIT 512",
        )
        .map_err(|_| "assistant_storage")?;
    let rows = q
        .query_map(
            [today.plus_days(1 - WINDOW).to_string(), today.to_string()],
            |r| {
                let body: String = r.get(1)?;
                let meal: Meal =
                    serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
                Ok((r.get::<_, String>(0)?, meal))
            },
        )
        .map_err(|_| "assistant_storage")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| "assistant_storage")?;
    Ok(select(rows, seen))
}

pub(crate) fn watch() -> Memo<Option<Offer>> {
    let enabled =
        computed(|| !studio::workspace().pause_memory && !preferences::insight_options().disabled);
    let seen = computed(|| preferences::with(|s| s.portion_responses.clone()));
    let offer = nsh_core::element::resource(
        move || {
            enabled.get().then(|| {
                dining::observe_changes();
                meals::snapshot();
                ledger::transactions_snapshot();
                (clock::today(), seen.get())
            })
        },
        |(today, seen), _| async move { db::read(move |c| source(c, today, &seen)).await },
    );
    computed(move || {
        if enabled.get() && offer.state() == nsh_core::element::ResourceState::Ready {
            offer.get().flatten()
        } else {
            None
        }
    })
}

pub(crate) fn resolve(
    expected: &Offer,
    answer: Option<(&str, Option<&Memory>)>,
) -> Result<(), String> {
    let stale = || {
        copy(
            "These examples changed. Review them again.",
            "样本已变化，请重新核对。",
        )
    };
    if busy() || studio::workspace().pause_memory || preferences::insight_options().disabled {
        return Err(stale());
    }
    let day = clock::today();
    let seen = local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        let mut seen = preferences::read(&tx)?
            .unwrap_or_default()
            .portion_responses;
        if source(&tx, day, &seen)?.as_ref() != Some(expected) {
            return Err(stale());
        }
        if let Some((text, previous)) = answer {
            write(&tx, text, previous, None, None)?;
        }
        // One reference is enough to suppress the same set on restart,
        // undo, a memory revocation, or an edited wording. No copied text.
        seen.retain(|_, d| day.days_since(*d) < WINDOW);
        let newest = expected.samples.first().ok_or_else(stale)?;
        seen.insert(newest.key(), newest.day);
        preferences::edit_in(&tx, |s| {
            s.portion_responses = seen.clone();
            Ok(())
        })?;
        tx.commit().map_err(|_| "assistant_storage")?;
        Ok(seen)
    })?;
    preferences::publish_edits(|s| s.portion_responses = seen);
    if answer.is_some() {
        refresh_memories()?
    }
    Ok(())
}
