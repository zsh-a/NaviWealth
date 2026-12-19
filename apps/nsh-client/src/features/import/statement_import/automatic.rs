//! Single-device permission for new Android captures only. No scan on startup,
//! enabling the setting, restoring a backup or undoing a saved payment.
use super::{Receipt, db, store};
use crate::infrastructure::clock;
use nsh_core::prelude::*;
use std::rc::Rc;

#[derive(Clone, PartialEq)]
struct Permission {
    enabled: bool,
    generation: u64,
    last: Option<Rc<Receipt>>,
}

impl Default for Permission {
    fn default() -> Self {
        Self {
            enabled: db::with(|c| {
                c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM device_auto_record WHERE enabled=1)",
                    [],
                    |row| row.get(0),
                )
            })
            .and_then(Result::ok)
            .unwrap_or(false),
            generation: 0,
            last: None,
        }
    }
}

pub fn enabled() -> bool {
    global::<Permission>().with(|p| p.enabled)
}

pub fn set_enabled(enabled: bool) -> Result<(), ()> {
    let sql = if enabled {
        "INSERT OR IGNORE INTO device_auto_record VALUES(1)"
    } else {
        "DELETE FROM device_auto_record"
    };
    db::with(|c| c.execute(sql, []))
        .and_then(Result::ok)
        .ok_or(())?;
    global::<Permission>().update(|p| {
        p.enabled = enabled;
        p.generation += 1;
    });
    Ok(())
}

pub(crate) fn reset_after_restore() {
    global::<Permission>().update(|p| {
        p.enabled = false;
        p.generation += 1;
        p.last = None;
    });
}

pub fn last() -> Option<Rc<Receipt>> {
    global::<Permission>().with(|p| p.last.clone())
}

pub fn undo(expected: &Rc<Receipt>) -> Result<(), String> {
    if !untracked(last).is_some_and(|r| Rc::ptr_eq(&r, expected)) {
        return Err("capture changed".into());
    }
    super::undo(expected)?;
    global::<Permission>().update(|p| p.last = None);
    Ok(())
}

fn grant() -> Option<u64> {
    global::<Permission>().with_untracked(|p| p.enabled.then_some(p.generation))
}

pub(crate) struct Batch {
    grant: Option<u64>,
    captures: store::automatic::Captures,
    added: usize,
}

impl Batch {
    pub fn new() -> Self {
        Self {
            grant: grant(),
            captures: Default::default(),
            added: 0,
        }
    }

    pub async fn stage(&mut self, text: &str, trace: &str) -> Result<(), super::OpenFailure> {
        if super::enqueue(
            text,
            Some(trace),
            super::Delivery::Capture(&mut self.captures),
        )
        .await?
        {
            self.added += 1;
        }
        Ok(())
    }

    /// A partial batch cannot establish that all possible duplicates were checked.
    pub fn require_review(&mut self) {
        self.grant = None;
    }

    /// Return counts for one quiet foreground notice, not a toast per receipt.
    pub async fn finish(self) -> (usize, usize) {
        let saved = if self.added != 0 && self.grant.is_some() && self.grant == grant() {
            match record(self.captures, self.grant).await {
                Ok(n) => n,
                Err(_) => {
                    super::receipt_event(
                        "ledger.committed",
                        "failed",
                        Some("commit_failed"),
                        [],
                        true,
                    );
                    0
                }
            }
        } else {
            0
        };
        if saved == 0 && self.added > 0 {
            let _ = super::refresh_receipts();
        }
        (self.added - saved, saved)
    }
}

async fn record(
    captures: store::automatic::Captures,
    expected: Option<u64>,
) -> Result<usize, String> {
    let today = untracked(clock::today).0;
    let snapshot = db::with(|c| captures.snapshot(c))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
    use store::automatic::ReviewReason;
    let plan = db::read(move |c| snapshot.prepare(c, today).map_err(|e| e.to_string())).await?;
    for (trace, reason) in plan.review {
        let code = match reason {
            ReviewReason::Merchant => "unknown_merchant",
            ReviewReason::Method => "unknown_method",
            ReviewReason::Conflict => "receipt_conflict",
            ReviewReason::OpenDraft => "review_busy",
            ReviewReason::NotEligible => "ineligible_payment",
        };
        super::receipt_event(
            "review.prepared",
            "pending",
            Some(code),
            [trace.as_str()],
            true,
        );
    }
    let Some(ready) = plan.ready else {
        return Ok(0);
    };
    if expected.is_none() || grant() != expected {
        return Ok(0);
    }
    let Some(receipt) = db::with(|c| ready.commit(c))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?
    else {
        return Ok(0);
    };
    // The write is final even if refreshing a view fails.
    let saved = receipt.entries().len();
    let _ = super::reflect_commit(&receipt, ready.baseline(), true, true);
    global::<Permission>().update(|p| p.last = Some(Rc::new(receipt)));
    Ok(saved)
}
