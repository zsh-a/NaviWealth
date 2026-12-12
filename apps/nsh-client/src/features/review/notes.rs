//! The owner's review notes: one line kept on a day, in the database's
//! `review_notes` table (in backups), mirrored in a private signal. The
//! Review tab shows the notes of its period; an empty line removes one.

use nsh_core::prelude::*;
use rusqlite::params;

use crate::infrastructure::{clock, database as db};
use navi_health::meal::Day;

pub use self::{MAX_NOTE_CHARS as MAX_CHARS, valid_note as valid};

#[derive(Clone, Default, PartialEq)]
struct Notes(Vec<(Day, String)>);

fn notes() -> Signal<Notes> {
    global::<Notes>()
}

/// Subscribe to committed state changes without copying its rows.
pub(crate) fn observe_changes() {
    notes().with(|_| ());
}

/// Reads the kept notes; the root calls it once, after [`db::open`].
pub fn load() {
    let list = db::with(read_all)
        .and_then(|read| {
            read.map_err(|error| log::error!("notes: cannot read the database: {error}"))
                .ok()
        })
        .unwrap_or_default();
    notes().set(Notes(list));
}

fn read_all(connection: &rusqlite::Connection) -> rusqlite::Result<Vec<(Day, String)>> {
    let mut statement = connection.prepare("SELECT day, text FROM review_notes ORDER BY day")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    Ok(rows
        .flatten()
        .filter_map(|(day, text)| Some((day.parse().ok()?, text)))
        .collect())
}

pub(crate) async fn load_async() -> Result<(), String> {
    let rows = db::read(|c| read_all(c).map_err(|e| e.to_string())).await?;
    notes().set(Notes(rows));
    Ok(())
}

pub(crate) fn reflect(day: Day, text: Option<String>) {
    notes().update(|n| {
        n.0.retain(|(kept, _)| *kept != day);
        if let Some(text) = text {
            let at = n.0.partition_point(|(kept, _)| *kept < day);
            n.0.insert(at, (day, text));
        }
    });
}

/// The notes of the days from `first` to `last`, in day order (tracked).
pub fn between(first: Day, last: Day) -> Vec<(Day, String)> {
    notes().with(|n| {
        n.0.iter()
            .filter(|(day, _)| *day >= first && *day <= last)
            .cloned()
            .collect()
    })
}

/// Keeps `text` (trimmed) as `day`'s note; an empty one removes it.
pub fn set(day: Day, text: &str) -> bool {
    let text = text.trim().replace(['\n', '\r'], " ");
    if text.chars().count() > MAX_CHARS {
        return false;
    }
    let written = db::with(|connection| {
        if text.is_empty() {
            connection.execute(
                "DELETE FROM review_notes WHERE day = ?1",
                params![day.to_string()],
            )
        } else {
            connection.execute(
                "INSERT INTO review_notes (day, text, updated_at_ms) VALUES (?1, ?2, ?3)
                 ON CONFLICT (day) DO UPDATE SET
                    text = excluded.text, updated_at_ms = excluded.updated_at_ms",
                params![day.to_string(), text, clock::now_ms()],
            )
        }
    });
    match written {
        Some(Ok(_)) => {}
        other => {
            log::error!("notes: {day} was not kept: {other:?}");
            return false;
        }
    }
    let expected = text.clone();
    notes().update(|n| {
        n.0.retain(|(kept, _)| *kept != day);
        if !text.is_empty() {
            let at = n.0.partition_point(|(kept, _)| *kept < day);
            n.0.insert(at, (day, text));
        }
    });
    if !expected.is_empty() {
        crate::extension_host::runtime::emissions::record(
            navi_extensions::ConfirmedRecordKind::Note,
            move || between(day, day).iter().any(|(_, text)| text == &expected),
        );
    }
    true
}

/// One personal review entry per local day, kept as a single line.
pub const MAX_NOTE_CHARS: usize = 280;
pub fn valid_note(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= MAX_NOTE_CHARS
        && !text.contains(['\n', '\r'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_one_short_line() {
        assert!(valid("Dinners stayed light."));
        assert!(!valid("  "));
        assert!(!valid("two\nlines"));
        assert!(!valid(&"x".repeat(MAX_CHARS + 1)));
    }
}
