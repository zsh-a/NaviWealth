//! Listings the owner follows and dated notes about them. Following a listing
//! never creates a holding.

use navi_storage::TableSpec;
use std::collections::HashMap;

use navi_storage::sqlite::{self, Connection, OptionalExtension, params};

use crate::{
    catalog::{self, Entry},
    currency::Currency,
    holdings::{self, Security},
};

/// Backup tables and their columns.
pub const TABLES: &[TableSpec] = &[
    TableSpec::portable("watchlist", "security, rank"),
    TableSpec::portable("investment_notes", "id, security, day, price, body"),
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("unsupported listing")]
    Unsupported,
    #[error("invalid investment note")]
    Note,
    #[error(transparent)]
    Catalog(#[from] catalog::Error),
    #[error(transparent)]
    Holdings(#[from] holdings::Error),
    #[error(transparent)]
    Sql(#[from] sqlite::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Note {
    pub id: String,
    pub security: String,
    pub day: String,
    /// The price that day, in millionths of the security's currency.
    pub price: Option<i64>,
    pub body: String,
}

/// Followed securities, most recently added or raised first.
pub fn watched(c: &Connection) -> sqlite::Result<Vec<String>> {
    c.prepare("SELECT security FROM watchlist ORDER BY rank DESC,security")?
        .query_map([], |r| r.get(0))?
        .collect()
}

/// Follows a saved security, leaving one that is already followed in place.
pub fn watch(c: &Connection, security: &str) -> sqlite::Result<()> {
    c.execute(
        "INSERT OR IGNORE INTO watchlist(security,rank)
         VALUES(?1,(SELECT coalesce(max(rank),0)+1 FROM watchlist))",
        [security],
    )?;
    Ok(())
}

/// Follows a listing, saving its security and binding when they are new.
pub fn follow(c: &Connection, row: &Entry) -> Result<String, Error> {
    let tx = c.unchecked_transaction()?;
    let known = catalog::bindings(&tx)?
        .into_iter()
        .find(|b| b.market == row.market && b.symbol == row.symbol && b.currency == row.currency);
    let id = if let Some(old) = known {
        old.security
    } else {
        let currency = Currency::parse(&row.currency)
            .filter(|_| row.supported())
            .ok_or(Error::Unsupported)?;
        let book = holdings::store::load(&tx)?;
        let name = holdings::suggested_name(row.name(), &row.symbol, &book.securities);
        let id: String = tx.query_row("SELECT lower(hex(randomblob(12)))", [], |r| r.get(0))?;
        holdings::store::insert_security(&tx, &Security::new_in(&id, &name, currency)?)?;
        catalog::bind(&tx, &row.binding(&id))?;
        id
    };
    watch(&tx, &id)?;
    tx.commit()?;
    Ok(id)
}

/// Stops following and returns the old place for [`watch_at`].
pub fn unwatch(c: &Connection, security: &str) -> sqlite::Result<Option<i64>> {
    c.query_row(
        "DELETE FROM watchlist WHERE security=?1 RETURNING rank",
        [security],
        |r| r.get(0),
    )
    .optional()
}

pub fn watch_at(c: &Connection, security: &str, rank: i64) -> sqlite::Result<()> {
    c.execute(
        "INSERT OR IGNORE INTO watchlist(security,rank) VALUES(?1,?2)",
        params![security, rank],
    )?;
    Ok(())
}

/// Moves a followed security to the head of the list.
pub fn raise(c: &Connection, security: &str) -> sqlite::Result<()> {
    c.execute(
        "UPDATE watchlist SET rank=(SELECT max(rank)+1 FROM watchlist) WHERE security=?1",
        [security],
    )?;
    Ok(())
}

fn note(row: &sqlite::Row<'_>) -> sqlite::Result<Note> {
    Ok(Note {
        id: row.get(0)?,
        security: row.get(1)?,
        day: row.get(2)?,
        price: row.get(3)?,
        body: row.get(4)?,
    })
}

/// The notes on one security, newest first.
pub fn notes(c: &Connection, security: &str) -> sqlite::Result<Vec<Note>> {
    c.prepare(
        "SELECT id,security,day,price,body FROM investment_notes
         WHERE security=?1 ORDER BY rowid DESC",
    )?
    .query_map([security], note)?
    .collect()
}

/// Every note dated from `first` to `last` with its security's name, newest first.
pub fn notes_between(
    c: &Connection,
    first: jiff::civil::Date,
    last: jiff::civil::Date,
) -> sqlite::Result<Vec<(Note, String)>> {
    c.prepare(
        "SELECT n.id,n.security,n.day,n.price,n.body,s.name FROM investment_notes n
         JOIN finance_securities s ON s.id=n.security WHERE n.day BETWEEN ?1 AND ?2
         ORDER BY n.day DESC,n.rowid DESC",
    )?
    .query_map([first.to_string(), last.to_string()], |r| {
        Ok((note(r)?, r.get(5)?))
    })?
    .collect()
}

/// The security each note is about, by note.
pub fn note_securities(c: &Connection) -> sqlite::Result<HashMap<String, String>> {
    c.prepare("SELECT id,security FROM investment_notes")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

pub fn add_note(
    c: &Connection,
    security: &str,
    day: jiff::civil::Date,
    price: Option<i64>,
    body: &str,
) -> sqlite::Result<()> {
    insert_note(
        c,
        &Note {
            id: c.query_row("SELECT lower(hex(randomblob(12)))", [], |r| r.get(0))?,
            security: security.into(),
            day: day.to_string(),
            price,
            body: body.into(),
        },
    )
}

/// Insert a reviewed or restored note with its original identity and price.
pub fn insert_note(c: &Connection, note: &Note) -> sqlite::Result<()> {
    c.execute(
        "INSERT INTO investment_notes(id,security,day,price,body)
         VALUES(?1,?2,?3,?4,?5)",
        params![
            note.id,
            note.security,
            note.day,
            note.price,
            note.body.trim()
        ],
    )?;
    Ok(())
}

/// Rewrites a note's text; `false` when it no longer exists.
pub fn edit_note(c: &Connection, id: &str, body: &str) -> sqlite::Result<bool> {
    let changed = c.execute(
        "UPDATE investment_notes SET body=?1 WHERE id=?2",
        [body.trim(), id],
    )?;
    Ok(changed == 1)
}

pub fn remove_note(c: &Connection, id: &str) -> sqlite::Result<bool> {
    Ok(c.execute("DELETE FROM investment_notes WHERE id=?1", [id])? == 1)
}

/// Table constraints and foreign keys cover everything else.
pub fn validate(c: &Connection) -> Result<(), Error> {
    let invalid: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM investment_notes WHERE date(day) IS NOT day OR price<=0)",
        [],
        |r| r.get(0),
    )?;
    if invalid {
        return Err(Error::Note);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> Connection {
        let c = navi_storage::memory(&[crate::SCHEMA]).unwrap();
        c.execute_batch(
            "CREATE TABLE watchlist(security TEXT PRIMARY KEY NOT NULL, rank INTEGER NOT NULL);
             CREATE TABLE investment_notes(id TEXT PRIMARY KEY NOT NULL,security TEXT NOT NULL,
                day TEXT NOT NULL,price INTEGER,body TEXT NOT NULL CHECK(length(trim(body))>0));",
        )
        .unwrap();
        c
    }
    fn listing(symbol: &str) -> Entry {
        Entry {
            symbol: symbol.into(),
            market: "us_stock".into(),
            kind: "stock".into(),
            currency: "USD".into(),
            english: format!("Example {symbol}"),
            chinese: String::new(),
            pinyin: String::new(),
            initials: String::new(),
            aliases: String::new(),
        }
    }

    #[test]
    fn following_twice_never_creates_an_opening_or_a_second_identity() {
        let c = database();
        let id = follow(&c, &listing("ABC")).unwrap();
        assert_eq!(follow(&c, &listing("ABC")).unwrap(), id);
        let book = holdings::store::load(&c).unwrap();
        assert_eq!(book.securities.len(), 1);
        assert!(book.trades.is_empty());
        assert!(crate::repository::transactions(&c).unwrap().is_empty());
        assert_eq!(watched(&c).unwrap(), [id]);
    }

    #[test]
    fn a_listing_returns_to_its_old_place_or_moves_to_the_head() {
        let c = database();
        let [a, b, last] = ["AAA", "BBB", "CCC"].map(|s| follow(&c, &listing(s)).unwrap());
        assert_eq!(watched(&c).unwrap(), [&last, &b, &a].map(String::clone));
        let rank = unwatch(&c, &b).unwrap().unwrap();
        assert_eq!(unwatch(&c, &b).unwrap(), None);
        watch_at(&c, &b, rank).unwrap();
        assert_eq!(watched(&c).unwrap(), [&last, &b, &a].map(String::clone));
        raise(&c, &a).unwrap();
        assert_eq!(watched(&c).unwrap(), [&a, &last, &b].map(String::clone));
    }

    #[test]
    fn notes_keep_their_day_and_price_when_edited() {
        let c = database();
        let id = follow(&c, &listing("ABC")).unwrap();
        let day = jiff::civil::date(2026, 12, 1);
        add_note(&c, &id, day, Some(4_100_000), " First ").unwrap();
        assert!(add_note(&c, &id, day, None, "  ").is_err());
        let first = notes(&c, &id).unwrap().remove(0);
        assert!(edit_note(&c, &first.id, "Changed").unwrap());
        let (kept, name) = notes_between(&c, day, day).unwrap().remove(0);
        assert_eq!(name, "Example ABC");
        let body = "Changed".to_owned();
        assert_eq!(kept, Note { body, ..first });
        assert_eq!(note_securities(&c).unwrap()[&kept.id], id);
        validate(&c).unwrap();
        c.execute("UPDATE investment_notes SET day='2026-02-30'", [])
            .unwrap();
        assert!(validate(&c).is_err());
        assert!(remove_note(&c, &kept.id).unwrap());
        assert!(!remove_note(&c, &kept.id).unwrap());
    }
}
