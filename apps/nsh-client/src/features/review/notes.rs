//! The owner's review notes: one line kept on a day, in the database's
//! `review_notes` table (in backups), mirrored in a private signal. The
//! Review tab shows the notes of its period; an empty line removes one.

use navi_storage::TableSpec;
use nsh_core::prelude::*;
use rusqlite::{Connection, params};

use crate::infrastructure::{
    clock,
    database::{self as db, Store},
};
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

pub(crate) fn read_snapshot(c: &rusqlite::Connection) -> Result<impl FnOnce() + use<>, String> {
    let rows = read_all(c).map_err(|e| e.to_string())?;
    Ok(move || {
        notes().set(Notes(rows));
    })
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

pub(crate) fn snapshot(c: &Connection, day: Day) -> rusqlite::Result<(String, i64)> {
    c.query_row(
        "SELECT text,updated_at_ms FROM review_notes WHERE day=?1",
        [day.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

/// A new note for a day without one, inside a batch that can be undone.
pub(crate) fn insert(c: &Connection, day: Day, text: &str, at: i64) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO review_notes(day,text,updated_at_ms) VALUES(?1,?2,?3)",
        params![day.to_string(), text, at],
    )?;
    Ok(())
}

/// Whether the day still holds exactly this saved revision.
pub(crate) fn unchanged(c: &Connection, day: Day, text: &str, at: i64) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT EXISTS(SELECT 1 FROM review_notes WHERE day=?1 AND text=?2 AND updated_at_ms=?3)",
        params![day.to_string(), text, at],
        |r| r.get(0),
    )
}

/// Removes exactly this saved revision; `false` when the note changed.
pub(crate) fn remove(c: &Connection, day: Day, text: &str, at: i64) -> rusqlite::Result<bool> {
    let removed = c.execute(
        "DELETE FROM review_notes WHERE day=?1 AND text=?2 AND updated_at_ms=?3",
        params![day.to_string(), text, at],
    )?;
    Ok(removed == 1)
}

/// Rewrites a reviewed note; `false` when it no longer reads `from`.
pub(crate) fn rewrite(
    c: &Connection,
    day: Day,
    (from, to): (&str, &str),
    at: i64,
) -> rusqlite::Result<bool> {
    let changed = c.execute(
        "UPDATE review_notes SET text=?1,updated_at_ms=?2 WHERE day=?3 AND text=?4",
        params![to, at, day.to_string(), from],
    )?;
    Ok(changed == 1)
}

pub(crate) const STORE: Store = Store {
    validate: |c| {
        let rows = c
            .prepare("SELECT day, text FROM review_notes")
            .and_then(|mut q| {
                q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(|e| e.to_string())?;
        if rows
            .iter()
            .any(|(day, text)| day.parse::<Day>().is_err() || !valid(text))
        {
            return Err("Invalid review note".into());
        }
        Ok(())
    },
    ..Store::new(&[TableSpec::portable(
        "review_notes",
        "day, text, updated_at_ms",
    )])
};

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
    if text.is_empty() {
        reflect(day, None);
    } else {
        publish_saved(day, text);
    }
    true
}

pub(crate) fn publish_saved(day: Day, text: String) {
    reflect(day, Some(text.clone()));
    crate::extension_host::runtime::emissions::record(
        navi_extensions::ConfirmedRecordKind::Note,
        move || between(day, day).iter().any(|(_, value)| value == &text),
    );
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
