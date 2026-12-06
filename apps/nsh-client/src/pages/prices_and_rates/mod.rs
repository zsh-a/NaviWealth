//! Scoped native FX editor and host policy for the valuation provider.
mod rates;
#[cfg(feature = "extensions")]
pub(crate) use rates::{backfill_start as rate_backfill_start, rate_task_page};

use crate::data::{
    clock::today,
    finance,
    market::{PriceSource, PriceSources},
};

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Rates,
    Closes,
    Changes,
}

fn initial_section(security: Option<&str>) -> Section {
    let Some(id) = security else {
        return Section::Rates;
    };
    let book = finance::holdings_snapshot();
    let source = book
        .securities
        .iter()
        .find(|sec| sec.id == id)
        .and_then(|sec| book.position(sec, today().0).ok()?.quote)
        .and_then(|q| PriceSources::current().source(&q));
    match source {
        Some(PriceSource::Manual | PriceSource::Sampled { .. }) => Section::Changes,
        Some(PriceSource::Close(_)) | None => Section::Closes,
    }
}

#[cfg(feature = "extensions")]
pub(crate) fn initial_archive_section(security: Option<&str>) -> &'static str {
    match initial_section(security) {
        Section::Rates => "rates",
        Section::Closes => "closes",
        Section::Changes => "changes",
    }
}
