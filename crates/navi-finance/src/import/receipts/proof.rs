//! Minimal provenance retained with a posting; no notification text or device trace.
use super::{Connection, Error, Evidence, OptionalExtension, params};
use crate::statement::Report;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub channel: String,
    pub mode: String,
    pub method: String,
    pub posted: i64,
}

impl Proof {
    pub(crate) fn insert(&self, c: &Connection, id: &str) -> Result<(), Error> {
        c.execute("INSERT INTO finance_payment_proofs(transaction_id,channel,mode,method,posted) VALUES(?1,?2,?3,?4,?5)",
            params![id,self.channel,self.mode,self.method,self.posted])?;
        Ok(())
    }
}

pub fn get(c: &Connection, id: &str) -> Result<Option<Proof>, Error> {
    Ok(c.query_row(
        "SELECT channel,mode,method,posted FROM finance_payment_proofs WHERE transaction_id=?1",
        [id],
        |r| {
            Ok(Proof {
                channel: r.get(0)?,
                mode: r.get(1)?,
                method: r.get(2)?,
                posted: r.get(3)?,
            })
        },
    )
    .optional()?)
}

pub fn channel(report: &Report) -> &'static str {
    if report.provider.key() == "bank-sms" {
        "sms"
    } else if report.rows.first().is_some_and(|r| r.is_payment_notice()) {
        "notice"
    } else {
        "receipt"
    }
}

pub(in crate::import) fn record(
    c: &Connection,
    id: &str,
    mode: &str,
    method: &str,
    evidence: Option<&Evidence>,
) -> Result<(), Error> {
    let channel = match evidence {
        None if mode == "file" => "file",
        None => "receipt",
        Some(e) => match e.origin.as_str() {
            "ocr" => "ocr",
            "shared" => "shared",
            origin => match channel(&e.report) {
                "receipt" if origin == "capture" => "screen",
                value => value,
            },
        },
    };
    c.prepare_cached("INSERT INTO finance_payment_proofs(transaction_id,channel,mode,method) VALUES(?1,?2,?3,?4)")?
        .execute(params![id,channel,mode,method])?;
    Ok(())
}

pub(super) fn count_duplicate(c: &Connection) -> Result<(), Error> {
    c.execute(
        "DELETE FROM finance_receipt_duplicates WHERE day < unixepoch()/86400-29",
        [],
    )?;
    c.execute(
        "INSERT INTO finance_receipt_duplicates(day,hits) VALUES(unixepoch()/86400,1)
        ON CONFLICT(day) DO UPDATE SET hits=hits+1",
        [],
    )?;
    Ok(())
}

pub fn method_entries(
    c: &Connection,
    provider: &str,
    method: &str,
) -> Result<std::collections::HashSet<String>, Error> {
    let mut query=c.prepare("SELECT p.transaction_id FROM finance_payment_proofs p JOIN finance_transactions t ON t.id=p.transaction_id WHERE t.source_provider=?1 AND p.method=?2")?;
    Ok(query
        .query_map(params![provider, method], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    pub auto: i64,
    pub reviewed: i64,
    pub duplicates: i64,
}

pub fn activity(c: &Connection) -> Result<Activity, Error> {
    let sql = "SELECT count(*) FILTER(WHERE mode='auto'),
                    count(*) FILTER(WHERE mode='review'),
                    (SELECT coalesce(sum(hits),0) FROM finance_receipt_duplicates
                     WHERE day BETWEEN unixepoch()/86400-29 AND unixepoch()/86400)
             FROM finance_payment_proofs
             WHERE posted BETWEEN (unixepoch()/86400-29)*86400 AND unixepoch()";
    Ok(c.query_row(sql, [], |r| {
        Ok(Activity {
            auto: r.get(0)?,
            reviewed: r.get(1)?,
            duplicates: r.get(2)?,
        })
    })?)
}
