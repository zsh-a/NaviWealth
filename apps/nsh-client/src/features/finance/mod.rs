pub(crate) mod catalog;
pub(crate) mod history;
pub(crate) mod ledger;
pub(crate) mod market;
pub(crate) mod portfolio;
pub(crate) mod ui;
pub(crate) mod valuation;

use crate::infrastructure::database::Store;
use navi_finance::{import::receipts::ocr, repository, research};

/// The ledger, holdings, prices and unfinished statement imports.
pub(crate) const STORE: Store = Store {
    device_only: repository::DEVICE_ONLY,
    caches: repository::CACHES,
    validate: |c| repository::validate(c).map_err(|e| e.to_string()),
    photos: |c| {
        let names = ocr::photo_names(c).map_err(|e| e.to_string())?;
        Ok(names.into_iter().collect())
    },
    rename_photos: |c, names| ocr::remap_photos(c, names).map_err(|e| e.to_string()),
    ..Store::new(repository::TABLES)
};

/// The watchlist and investment notes.
pub(crate) const RESEARCH: Store = Store {
    validate: |c| research::validate(c).map_err(|e| e.to_string()),
    ..Store::new(research::TABLES)
};
