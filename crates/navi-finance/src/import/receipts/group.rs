//! Compare normalized payment evidence before an account has been assigned.
//! A group is a question for the owner, never a duplicate identity.
use super::{Connection, Error, Report, identity, params};
use crate::import::payment_match;

// Put a real order number first so confirming a match preserves the
// identity that a later official export will use.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Channel {
    Order,
    Screen,
    Notice,
    Sms,
}

fn channel(report: &Report) -> Channel {
    let provider = report.provider.key();
    let row = &report.rows[0];
    if provider == "bank-sms" {
        Channel::Sms
    } else if row.is_payment_notice() {
        Channel::Notice
    } else if row
        .reference
        .as_deref()
        .is_some_and(|id| super::is_observation(provider, id))
    {
        Channel::Screen
    } else {
        Channel::Order
    }
}

fn nearby(a: &Report, b: &Report) -> bool {
    let (a, b) = (&a.rows[0], &b.rows[0]);
    let (start, end) = payment_match::window(a.at);
    a.amount == b.amount && (start..=end).contains(&b.at)
}

// A screen has the merchant and usually a payment method. Prefer it to a
// notice or SMS regardless of arrival order. Never pair two wallets.
fn compatible(main: &Report, peers: &[Report]) -> bool {
    if !(1..=3).contains(&peers.len()) {
        return false;
    }
    let mut last = channel(main);
    for (i, peer) in peers.iter().enumerate() {
        let next = channel(peer);
        if next <= last
            || (next != Channel::Sms && peer.provider.key() != main.provider.key())
            || !nearby(main, peer)
            || peers[..i].iter().any(|other| !nearby(other, peer))
        {
            return false;
        }
        last = next;
    }
    true
}

pub(in crate::import) fn check(main: &Report, peers: &[Report]) -> Result<(), Error> {
    identity(main)?;
    for peer in peers {
        identity(peer)?;
    }
    if !compatible(main, peers) {
        return Err(Error::Invalid("unrelated receipt evidence"));
    }
    Ok(())
}

/// Only project fields for a combination the owner chose. Keep the original
/// reports untouched for identity checks, separate review and Undo.
pub(in crate::import) fn supplement(main: &mut Report, peers: &[Report]) {
    let [primary] = main.rows.as_mut_slice() else {
        return;
    };
    // A saved review may be read before validation. Never index untrusted rows.
    let rows = peers.iter().filter_map(|peer| peer.rows.first());
    fn agreed<'a>(values: impl Iterator<Item = &'a str>) -> Option<String> {
        let mut values = values.filter(|value| !value.trim().is_empty());
        let first = values.next()?;
        values.all(|value| value == first).then(|| first.to_owned())
    }
    if primary.payee.is_none() {
        primary.payee = agreed(rows.clone().filter_map(|row| row.payee.as_deref()));
    }
    if primary.payment_method.is_none() {
        primary.payment_method = agreed(rows.filter_map(|row| row.payment_method.as_deref()));
    }
}

/// Find an isolated set with one observation per channel. Overlapping time
/// windows, repeated channels and conflicting wallets keep ordinary review.
pub(in crate::import) fn next(
    c: &Connection,
    target: Option<i64>,
) -> Result<Option<(Report, Vec<Report>)>, Error> {
    if super::count(c)? < 2 {
        return Ok(None);
    }
    let mut query =
        c.prepare("SELECT ordinal, body FROM finance_receipt_queue ORDER BY ordinal")?;
    let mut pending = Vec::new();
    for row in query.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, body) = row?;
        let report = serde_json::from_str(&body)?;
        identity(&report)?;
        pending.push((id, report));
    }
    pending.sort_by_key(|(_, report)| (report.rows[0].amount, report.rows[0].at));
    let mut first = None;
    let mut start = 0;
    while start < pending.len() {
        let mut end = start + 1;
        while end < pending.len() && nearby(&pending[end - 1].1, &pending[end].1) {
            end += 1;
        }
        let group = &pending[start..end];
        if (2..=4).contains(&group.len())
            && target.is_none_or(|id| group.iter().any(|(ordinal, _)| *ordinal == id))
        {
            let oldest = group.iter().map(|(id, _)| *id).min().unwrap();
            if first.as_ref().is_none_or(|(id, _, _)| oldest < *id) {
                let mut reports: Vec<_> = group.iter().map(|(_, r)| r.clone()).collect();
                reports.sort_by_key(channel);
                let main = reports.remove(0);
                if compatible(&main, &reports) {
                    first = Some((oldest, main, reports));
                }
            }
        }
        start = end;
    }
    Ok(first.map(|(_, main, peers)| (main, peers)))
}

pub(crate) fn link(c: &Connection, entry: &str, report: &Report) -> Result<(), Error> {
    let (provider, reference) = super::linked_identity(report)?;
    c.execute("INSERT INTO finance_receipt_links(transaction_id,provider,reference,body) VALUES(?1,?2,?3,?4)",
        params![entry,provider,reference,serde_json::to_string(report)?])?;
    Ok(())
}

pub fn linked(c: &Connection, entry: &str) -> Result<Vec<Report>, Error> {
    let mut query =
        c.prepare("SELECT body FROM finance_receipt_links WHERE transaction_id=?1 ORDER BY rowid")?;
    query
        .query_map([entry], |r| r.get::<_, String>(0))?
        .map(|body| Ok(serde_json::from_str(&body?)?))
        .collect()
}

pub(super) fn validate(c: &Connection) -> Result<(), Error> {
    let mut query = c.prepare("SELECT provider, reference, body FROM finance_receipt_links")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let report = serde_json::from_str(&row.get::<_, String>(2)?)?;
        if super::linked_identity(&report)?
            != (
                row.get::<_, String>(0)?.as_str(),
                row.get::<_, String>(1)?.as_str(),
            )
        {
            return Err(Error::Invalid("linked receipt identity mismatch"));
        }
    }
    Ok(())
}
