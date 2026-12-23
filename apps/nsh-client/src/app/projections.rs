//! Startup runs these two reads on separate WAL workers. Restore uses the
//! same inventory on the owner connection. No signal is touched while reading.
use crate::{
    features::{
        capture::workflow as capture,
        health::{favorites, meals, wearable, weights},
        import::statement_import,
        review::notes,
    },
    infrastructure::database as db,
};
use rusqlite::Connection;

pub(super) fn journal(c: &Connection) -> Result<impl FnOnce() + use<>, String> {
    let drafts = capture::read_snapshot(c)?;
    let review = statement_import::read_snapshot(c)?;
    let food = meals::read_snapshot(c)?;
    let saved = favorites::read_snapshot(c)?;
    Ok(move || {
        drafts();
        review();
        food();
        saved();
    })
}

pub(super) fn body(c: &Connection) -> Result<impl FnOnce() + use<>, String> {
    let measurements = weights::read_snapshot(c)?;
    let observations = wearable::read_snapshot(c)?;
    let annotations = notes::read_snapshot(c)?;
    Ok(move || {
        measurements();
        observations();
        annotations();
    })
}

pub(crate) fn reload_records() -> Result<(), String> {
    let (journal, body) =
        db::with(|c| Ok::<_, String>((journal(c)?, body(c)?))).ok_or("database unavailable")??;
    nsh_core::prelude::batch(|| {
        journal();
        body();
    });
    Ok(())
}
