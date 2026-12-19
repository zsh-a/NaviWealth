//! Pending, explicitly shared images. Their private photo names are not
//! transaction identifiers, and leave the queue with the receipt on review.
use super::{Connection, EnqueueOutcome, Error, OptionalExtension, Report, params};
use crate::import::store::{self, Draft};
use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub image: String,
    pub check_amount: bool,
    pub check_time: bool,
    pub check_reference: bool,
}

impl Source {
    pub fn needs_review(&self) -> bool {
        self.check_amount || self.check_time || self.check_reference
    }

    pub(super) fn flags(&self) -> u8 {
        u8::from(self.check_amount)
            | (u8::from(self.check_time) << 1)
            | (u8::from(self.check_reference) << 2)
    }
}

pub(super) fn read(image: Option<String>, flags: u8) -> Option<Source> {
    image.map(|image| Source {
        image,
        check_amount: flags & 1 != 0,
        check_time: flags & 2 != 0,
        check_reference: flags & 4 != 0,
    })
}

fn valid_name(name: &str) -> bool {
    (1..=128).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

pub fn enqueue(
    c: &Connection,
    report: &Report,
    trace: Option<&str>,
    source: &Source,
) -> Result<EnqueueOutcome, Error> {
    let (provider, reference) = super::identity(report)?;
    if !valid_name(&source.image)
        || !matches!(provider, "wechat" | "alipay")
        || super::is_observation(provider, reference)
        || report.rows[0].is_payment_notice()
    {
        return Err(Error::Invalid("invalid receipt image"));
    }
    super::enqueue_source(c, report, trace, "ocr", Some(source))
}

pub fn pending(c: &Connection, report: &Report) -> Result<Option<Source>, Error> {
    let [row] = report.rows.as_slice() else {
        return Ok(None);
    };
    Ok(c.query_row(
        "SELECT image,ocr_flags FROM finance_receipt_queue WHERE provider=?1 AND reference=?2 AND origin='ocr'",
        params![report.provider.key(),row.reference],
        |r| Ok(read(r.get(0)?,r.get(1)?)),
    ).optional()?.flatten())
}

pub(in crate::import) fn check_reviewed(c: &Connection, report: &Report) -> Result<(), Error> {
    if pending(c, report)?.is_some_and(|source| source.needs_review()) {
        return Err(Error::Invalid("check the receipt image first"));
    }
    Ok(())
}

pub fn photo_names(c: &Connection) -> Result<Vec<String>, Error> {
    let mut query = c.prepare("SELECT image FROM finance_receipt_queue WHERE image IS NOT NULL")?;
    Ok(query
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

pub fn remap_photos(c: &Connection, mapping: &HashMap<String, String>) -> Result<(), Error> {
    let mut query =
        c.prepare("SELECT ordinal,image FROM finance_receipt_queue WHERE image IS NOT NULL")?;
    let photos = query
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (ordinal, name) in photos {
        if let Some(replacement) = mapping.get(&name) {
            if !valid_name(replacement) {
                return Err(Error::Invalid("invalid receipt image"));
            }
            c.execute(
                "UPDATE finance_receipt_queue SET image=?1 WHERE ordinal=?2",
                params![replacement, ordinal],
            )?;
        }
    }
    Ok(())
}

pub(super) fn validate(c: &Connection) -> Result<(), Error> {
    if c.query_row(
        "SELECT EXISTS(SELECT 1 FROM finance_receipt_queue WHERE ocr_flags NOT BETWEEN 0 AND 7
          OR (image IS NULL AND ocr_flags != 0)
          OR (image IS NOT NULL AND (origin != 'ocr' OR provider NOT IN ('wechat','alipay'))))",
        [],
        |r| r.get::<_, bool>(0),
    )? || photo_names(c)?.iter().any(|name| !valid_name(name))
    {
        return Err(Error::Invalid("invalid receipt image"));
    }
    Ok(())
}

/// The owner corrects the interpretation of a screenshot, never the screenshot
/// or an imported statement. Replace both queue identity and draft in one
/// transaction, invalidating any prior selection and matching decisions.
pub fn correct(
    c: &Connection,
    expected: &Draft,
    amount: &str,
    time: &str,
    reference: &str,
) -> Result<Draft, Error> {
    let amount = crate::money::parse(amount, false)
        .filter(|n| *n > 0)
        .ok_or(Error::Invalid("invalid receipt amount"))?;
    let time = time.trim();
    let at = jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M:%S", time)
        .map_err(|_| Error::Invalid("invalid receipt time"))?;
    let reference = reference.trim();
    if !(3..=128).contains(&reference.len())
        || !reference.as_bytes()[0].is_ascii_alphanumeric()
        || !reference
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        || reference.starts_with("notice-")
        || super::is_observation(expected.parsed.provider.key(), reference)
    {
        return Err(Error::Invalid("invalid receipt reference"));
    }
    let tx = c.unchecked_transaction()?;
    let mut draft = store::active(&tx)?
        .filter(|d| d.receipt_batch && d == expected)
        .ok_or(Error::RecordChanged)?;
    let (provider, original) = super::identity(&expected.parsed)?;
    super::validate_batch(&tx, &expected.parsed)?;
    if reference != original
        && tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM finance_receipt_queue WHERE provider=?1 AND reference=?2)",
            params![provider, reference],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(Error::Invalid("receipt already pending"));
    }
    let report = Arc::make_mut(&mut draft.parsed);
    let row = &mut report.rows[0];
    row.amount = -amount;
    row.at = at;
    row.reference = Some(reference.to_owned());
    super::identity(report)?;
    let body = serde_json::to_string(report)?;
    if body.len() > 16 * 1024 {
        return Err(Error::Invalid("payment receipt too large"));
    }
    let ordinal = tx
        .query_row(
            "UPDATE finance_receipt_queue SET reference=?1, body=?2, ocr_flags=0
         WHERE provider=?3 AND reference=?4 AND origin='ocr' AND image IS NOT NULL
         RETURNING ordinal",
            params![reference, body, provider, original],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::RecordChanged)?;
    if draft.parsed != expected.parsed {
        // An edited amount or time can both break an existing group and
        // reveal a different one. Never carry over the earlier decision.
        draft.companions = super::group::next(&tx, Some(ordinal))?
            .filter(|(main, _)| main == draft.parsed.as_ref())
            .map(|(_, peers)| peers)
            .unwrap_or_default();
        draft.combine = None;
        draft.refresh(&tx)?;
    }
    store::save(&tx, &draft)?;
    tx.commit()?;
    Ok(draft)
}
