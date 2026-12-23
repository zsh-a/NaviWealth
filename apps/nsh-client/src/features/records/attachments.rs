//! Ordered record links. File lifetime is shared with conversations and backups.
use crate::infrastructure::{
    backup::bundle::is_photo_name,
    database::{self as db, Store},
};
use navi_storage::TableSpec;
use nsh_core::prelude::*;
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default, PartialEq)]
struct Revision(u64);

pub fn names(c: &Connection) -> Result<HashSet<String>, String> {
    c.prepare("SELECT storage_key FROM attachments")
        .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
        .map_err(|e| e.to_string())
}

pub fn validate(c: &Connection) -> Result<(), String> {
    let invalid: bool = c.query_row(
        "SELECT EXISTS(
        SELECT 1 FROM record_attachments r LEFT JOIN attachment_targets t USING(kind,record_id)
        LEFT JOIN attachments a ON a.id=r.attachment_id
        WHERE t.record_id IS NULL OR a.id IS NULL OR a.media_type!='image'
        UNION ALL SELECT 1 FROM record_attachments GROUP BY kind,record_id HAVING min(position)!=0 OR max(position)!=count(*)-1
        UNION ALL SELECT 1 FROM attachments a WHERE NOT EXISTS(SELECT 1 FROM record_attachments WHERE attachment_id=a.id)
        )",
        [],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if invalid || names(c)?.iter().any(|n| !is_photo_name(n)) {
        return Err("invalid record attachments".into());
    }
    Ok(())
}

fn rename(c: &Connection, names: &HashMap<String, String>) -> rusqlite::Result<()> {
    // Move through temporary keys so even a swap cannot violate uniqueness.
    let tx = c.unchecked_transaction()?;
    for (old, new) in names {
        tx.execute(
            "UPDATE attachments SET storage_key='/'||?1 WHERE storage_key=?2",
            [new, old],
        )?;
    }
    tx.execute(
        "UPDATE attachments SET storage_key=substr(storage_key,2) WHERE substr(storage_key,1,1)='/'",
        [],
    )?;
    tx.commit()
}

pub(crate) const STORE: Store = Store {
    validate,
    photos: Some(crate::infrastructure::database::PhotoLinks {
        names,
        rename: |c, names| rename(c, names).map_err(|e| e.to_string()),
    }),
    ..Store::new(&[
        TableSpec::portable("attachments", "id, storage_key, media_type"),
        TableSpec::portable(
            "record_attachments",
            "kind, record_id, position, attachment_id",
        ),
    ])
};

/// Only explicitly referenced photos, never unlinked files or pending inputs.
pub fn library() -> Result<Vec<String>, String> {
    db::with(|c| {
        let mut files = c
            .prepare(
                "SELECT a.storage_key FROM attachments a
             JOIN record_attachments r ON a.id=r.attachment_id
             JOIN attachment_targets t USING(kind,record_id)
             GROUP BY a.id ORDER BY max(t.day) DESC, a.id DESC",
            )
            .and_then(|mut q| {
                q.query_map([], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(|e| e.to_string())?;
        let mut seen = files.iter().cloned().collect::<HashSet<_>>();
        let mut chat = crate::features::assistant::persistence::photo_links(c)?;
        chat.sort_unstable_by_key(|link| std::cmp::Reverse(link.at_ms));
        for link in chat {
            if !link.unsent && seen.insert(link.name.clone()) {
                files.push(link.name);
            }
        }
        Ok(files)
    })
    .ok_or("database unavailable")?
}

pub fn read(c: &Connection, kind: &str, id: &str) -> rusqlite::Result<Vec<String>> {
    c.prepare_cached(
        "SELECT a.storage_key FROM record_attachments r JOIN attachments a ON r.attachment_id=a.id
        WHERE r.kind=?1 AND r.record_id=?2 ORDER BY position",
    )?
    .query_map([kind, id], |row| row.get(0))?
    .collect()
}

pub fn cover(kind: &str, id: &str) -> Option<String> {
    global::<Revision>().with(|_| ());
    db::with(|c| c.query_row("SELECT storage_key FROM record_attachments r JOIN attachments a ON a.id=r.attachment_id WHERE kind=?1 AND record_id=?2 AND position=0",[kind,id],|row|row.get(0))).and_then(Result::ok)
}

pub fn current(kind: &str, id: &str) -> Vec<String> {
    global::<Revision>().with(|_| ());
    db::with(|c| read(c, kind, id))
        .and_then(Result::ok)
        .unwrap_or_default()
}

pub fn copy_links(
    tx: &rusqlite::Transaction<'_>,
    from: (&str, &str),
    to: (&str, &str),
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO record_attachments(kind,record_id,position,attachment_id)
        SELECT ?3,?4,position,attachment_id FROM record_attachments WHERE kind=?1 AND record_id=?2",
        [from.0, from.1, to.0, to.1],
    )?;
    Ok(())
}

/// Called inside the same transaction as the record write or restore.
pub fn replace(
    c: &rusqlite::Transaction<'_>,
    kind: &str,
    id: &str,
    files: &[String],
) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM record_attachments WHERE kind=?1 AND record_id=?2",
        [kind, id],
    )?;
    for (i, file) in files.iter().enumerate() {
        if !is_photo_name(file) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        c.execute(
            "INSERT INTO attachments(storage_key, media_type) VALUES(?1, 'image')
             ON CONFLICT(storage_key) DO NOTHING",
            [file],
        )?;
        c.execute(
            "INSERT INTO record_attachments(kind,record_id,position,attachment_id)
             SELECT ?1,?2,?3,id FROM attachments WHERE storage_key=?4",
            params![kind, id, i as i64, file],
        )?;
    }
    Ok(())
}

pub fn save(kind: &str, id: &str, before: &[String], after: &[String]) -> Result<(), String> {
    db::with(|c| -> rusqlite::Result<_> {
        let tx = c.unchecked_transaction()?;
        if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM attachment_targets WHERE kind=?1 AND record_id=?2)",
            [kind, id],
            |r| r.get::<_, bool>(0),
        )? || read(&tx, kind, id)? != before
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        replace(&tx, kind, id, after)?;
        tx.commit()
    })
    .ok_or("database unavailable")?
    .map_err(|e| e.to_string())?;
    global::<Revision>().update(|r| r.0 += 1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_files_keep_independent_order_and_survive_until_last_detach() {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        let tx = c.transaction().unwrap();
        let day = "2026-12-05";
        tx.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,66,0)",
            [day],
        )
        .unwrap();
        tx.execute("INSERT INTO wearable_days VALUES('watch',?1,'{}',0)", [day])
            .unwrap();
        let watch = format!("watch:{day}");
        let mut images = (0..9).map(|i| format!("photo-{i}.png")).collect::<Vec<_>>();
        replace(&tx, "weight", day, &images).unwrap();
        replace(&tx, "garmin", &watch, &images[..2]).unwrap();
        images.reverse();
        replace(&tx, "weight", day, &images).unwrap();
        validate(&tx).unwrap();
        assert_eq!(read(&tx, "weight", day).unwrap(), images);
        assert_eq!(names(&tx).unwrap().len(), 9);
        tx.execute("DELETE FROM weights", []).unwrap();
        assert_eq!(
            read(&tx, "garmin", &watch).unwrap(),
            ["photo-0.png", "photo-1.png"]
        );
        assert_eq!(names(&tx).unwrap().len(), 2);
        tx.execute("DELETE FROM wearable_days", []).unwrap();
        assert!(names(&tx).unwrap().is_empty());
        replace(&tx, "weight", day, &images).unwrap();
        assert!(validate(&tx).is_err());
    }
}
