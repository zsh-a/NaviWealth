//! Favorite changes share the native meal and photo writes. Keep a single
//! transaction-local view so a batch need not decode the entire list per row.
use super::*;
use navi_health::store;

impl Snapshot {
    pub(super) fn is_favorite(&self) -> bool {
        matches!(
            self,
            Self::LogSource { .. }
                | Self::Logged(..)
                | Self::FavoriteSource { .. }
                | Self::RemovedFavorite(_)
                | Self::Favorite(_)
        )
    }
}

pub(super) fn apply(
    tx: &rusqlite::Transaction<'_>,
    saved: &mut Vec<Favorite>,
    before: &Snapshot,
    after: &Snapshot,
) -> Result<(), String> {
    let conflict = || {
        copy(
            "The meal or favorite changed. Nothing was saved.",
            "饮食记录或常用餐已变化，本次未保存。",
        )
    };
    let expected = match before {
        Snapshot::Favorite(f)
        | Snapshot::Logged(f, _)
        | Snapshot::LogSource { favorite: f, .. } => Some(f),
        _ => None,
    };
    if let Some(old) = expected {
        let index = saved
            .iter()
            .position(|row| row == old.as_ref())
            .ok_or_else(conflict)?;
        saved.swap_remove(index);
    }
    let replacement = match after {
        Snapshot::Favorite(f)
        | Snapshot::Logged(f, _)
        | Snapshot::LogSource { favorite: f, .. } => Some(f),
        _ => None,
    };
    if let Some(new) = replacement {
        if saved.iter().any(|row| {
            row.id == new.id
                || (expected.is_none()
                    && row.source_meal.is_some()
                    && row.source_meal == new.source_meal)
        }) {
            return Err(conflict());
        }
        saved.push(new.as_ref().clone());
    }
    match (before, after) {
        (Snapshot::LogSource { .. }, Snapshot::Logged(next, meal)) => {
            favorites::log_in(tx, next, meal).map_err(|_| conflict())?
        }
        (Snapshot::Logged(_, meal), Snapshot::LogSource { favorite, .. }) => {
            if saved
                .iter()
                .any(|f| f.source_meal.as_ref() == Some(&meal.id))
                || dining::for_meal(tx, &meal.id)
                    .map_err(|_| conflict())?
                    .is_some()
                || attachments::read(tx, "meal", &meal.id).map_err(|_| conflict())?
                    != attachments::read(tx, "favorite", &favorite.id).map_err(|_| conflict())?
            {
                return Err(conflict());
            }
            store::remove_meal_in(tx, &meal.id, Some(meal))
                .map_err(|_| conflict())?
                .ok_or_else(conflict)?;
            store::save_favorite(tx, favorite).map_err(|_| conflict())?;
        }
        (Snapshot::FavoriteSource { meal, .. }, Snapshot::Favorite(f)) => {
            if store::meal(tx, &meal.id).map_err(|_| conflict())?.as_ref() != Some(meal.as_ref()) {
                return Err(conflict());
            }
            favorites::save_from_in(tx, &meal.id, f).map_err(|_| conflict())?;
        }
        (Snapshot::Favorite(_) | Snapshot::RemovedFavorite(_), Snapshot::Favorite(new)) => {
            store::save_favorite(tx, new).map_err(|_| conflict())?;
        }
        (
            Snapshot::Favorite(old),
            Snapshot::FavoriteSource { .. } | Snapshot::RemovedFavorite(_),
        ) => {
            let expected_files = match after {
                Snapshot::FavoriteSource { meal, .. } => {
                    attachments::read(tx, "meal", &meal.id).map_err(|_| conflict())?
                }
                _ => Vec::new(),
            };
            if attachments::read(tx, "favorite", &old.id).map_err(|_| conflict())? != expected_files
            {
                return Err(conflict());
            }
            store::remove_favorite_in(tx, &old.id)
                .map_err(|_| conflict())?
                .ok_or_else(conflict)?;
        }
        _ => return Err("invalid_edit".into()),
    }
    Ok(())
}
