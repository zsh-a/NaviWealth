//! Import-committed hooks are foreground, one-shot proposals. A receipt is
//! already committed before any script receives its grant-filtered rows.
//! Only the owner's explicit Update can patch a package's private storage.
use std::{cell::RefCell, collections::HashMap};

use navi_extensions::{
    HookInput, HookOutput, HookSuggestion, MAX_STORAGE, Permission, Scope, StoredHookBatch, Txn,
};
use navi_finance::{import::store::Receipt, journal::Transaction, repository};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};

use crate::{
    extension_host::{
        Activity, append_audit, audit, audit_changed,
        bridge::native_pages,
        clock, db, dependencies_available, get,
        hook_contract::{current_rows, exact_row},
        installed, revision, storage,
        storage::publications,
        tasks, with_db,
    },
    i18n::catalog::copy,
};

const MAX_COMMITTED: usize = 2000;
const MAX_BASELINE: usize = 8192;

fn applicable(storage: &Map<String, Value>, suggestion: &HookSuggestion) -> bool {
    suggestion
        .patch
        .iter()
        .all(|change| match &change.expected {
            Some(value) => storage.get(&change.key) == Some(&value.json()),
            None => !storage.contains_key(&change.key),
        })
}
fn enabled(id: &str, version: &str) -> bool {
    get(id).is_some_and(|ext| {
        ext.enabled
            && ext.manifest().version == version
            && ext.manifest().import_committed
            && ext.granted.contains(&Permission::ReadFinance)
            && ext.granted.contains(&Permission::ImportHook)
            && dependencies_available(id)
    })
}
struct Pending {
    ids: Vec<String>,
    remaining: usize,
}
thread_local! { static PENDING:RefCell<HashMap<String,Pending>>=RefCell::new(HashMap::new()); }
fn active(receipt: &str) -> bool {
    PENDING.with(|p| p.borrow().contains_key(receipt))
}
fn finish(receipt: &str) {
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        if let Some(work) = p.get_mut(receipt) {
            work.remaining -= 1;
            if work.remaining == 0 {
                p.remove(receipt);
            }
        }
    });
}

pub fn after_commit(receipt: &Receipt, baseline: &[Transaction]) {
    let today = clock::today();
    let committed: Vec<_> = receipt.entries().iter().filter_map(exact_row).collect();
    if committed.is_empty() {
        return;
    }
    let earlier: Vec<_> = baseline.iter().filter_map(exact_row).collect();
    let mut nonce = [0u8; 16];
    if getrandom::fill(&mut nonce).is_err() {
        return;
    }
    let receipt_id: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
    let works = untracked(installed)
        .into_iter()
        .filter_map(|ext| {
            let manifest = ext.manifest();
            let (id, version) = (manifest.id.clone(), manifest.version.clone());
            if !untracked(|| enabled(&id, &version)) {
                return None;
            }
            let range = Scope::Today.read_window(today.0, manifest.inputs.transactions_days?)?;
            let in_range = |row: &&Txn| {
                row.day
                    .parse::<jiff::civil::Date>()
                    .is_ok_and(|day| range.contains(&day))
            };
            let rows = committed
                .iter()
                .filter(in_range)
                .cloned()
                .collect::<Vec<_>>();
            let transactions = earlier.iter().filter(in_range).cloned().collect::<Vec<_>>();
            if rows.is_empty() {
                return None;
            }
            if rows.len() > MAX_COMMITTED || transactions.len() > MAX_BASELINE {
                audit(&id, "import-hook-failed");
                return None;
            }
            let storage = storage(&id).ok()?;
            let account_keys = crate::extension_host::inputs::account_keys(
                manifest,
                false,
                transactions
                    .iter()
                    .chain(&rows)
                    .filter_map(|r| r.account.as_deref()),
            )
            .ok()?;
            Some((
                id.clone(),
                version,
                revision(&id),
                HookInput {
                    account_keys,
                    today: today.to_string(),
                    receipt_id: receipt_id.clone(),
                    rows,
                    transactions,
                    storage,
                },
            ))
        })
        .collect::<Vec<_>>();
    if works.is_empty() {
        return;
    }
    PENDING.with(|p| {
        p.borrow_mut().insert(
            receipt_id.clone(),
            Pending {
                ids: receipt.entries().iter().map(|t| t.id.clone()).collect(),
                remaining: works.len(),
            },
        )
    });
    for (id, version, epoch, input) in works {
        tasks::spawn_app(async move {
            let receipt_id = input.receipt_id.clone();
            let rows = input.rows.clone();
            let result = async {
                let owner = get(&id).ok_or("extension unavailable")?;
                input.check()?;
                let value = native_pages::call_handler(
                    &owner,
                    "onImportCommitted",
                    serde_json::to_value(&input).map_err(|e| e.to_string())?,
                )
                .await?;
                let output: HookOutput =
                    serde_json::from_value(value).map_err(|e| e.to_string())?;
                output.check(&input.storage)?;
                Ok::<_, String>(output)
            }
            .await;
            if active(&receipt_id) && revision(&id) == epoch && untracked(|| enabled(&id, &version))
            {
                match result {
                    Ok(output) => {
                        let stored = keep(&id, &receipt_id, version, rows, output.suggestions);
                        if stored.is_err() {
                            audit(&id, "import-hook-failed");
                        }
                    }
                    _ => audit(&id, "import-hook-failed"),
                }
            }
            finish(&receipt_id);
        });
    }
}

fn keep(
    id: &str,
    receipt: &str,
    version: String,
    rows: Vec<Txn>,
    suggestions: Vec<HookSuggestion>,
) -> Result<(), String> {
    let saved=db::with(|c|->Result<bool,String>{
        let tx=c.unchecked_transaction().map_err(|e|e.to_string())?;
        let journal=repository::transactions(&tx).map_err(|e|e.to_string())?;
        if !current_rows(&journal,&rows){return Ok(false);}
        let private=private_in(&tx,id)?;
        let suggestions=suggestions.into_iter().filter(|s|applicable(&private,s)).collect::<Vec<_>>();
        if !suggestions.is_empty(){
            let batch=StoredHookBatch{version,rows,suggestions};
            batch.check()?;
            let body=serde_json::to_string(&batch).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO ext_import_hook_batches(ext,receipt,body) VALUES(?1,?2,?3)",params![id,receipt,body]).map_err(|e|e.to_string())?;
            tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1 AND rowid NOT IN (SELECT rowid FROM ext_import_hook_batches WHERE ext=?1 ORDER BY rowid DESC LIMIT 12)",[id]).map_err(|e|e.to_string())?;
        }
        append_audit(&tx,id,"import-hook-ran").map_err(|e|e.to_string())?;
        tx.commit().map_err(|e|e.to_string())?;
        Ok(true)
    }).ok_or("database unavailable")??;
    if saved {
        audit_changed();
    }
    Ok(())
}

/// A successful receipt Undo cancels outstanding results even when the same
/// provider ids are imported again before an old script replies. The schema
/// also removes durable batches linked to any deleted transaction atomically.
pub fn cancel_undo(receipt: &Receipt) {
    PENDING.with(|p| {
        p.borrow_mut().retain(|_, pending| {
            !receipt
                .entries()
                .iter()
                .any(|t| pending.ids.contains(&t.id))
        })
    });
    audit_changed();
}

fn private_in(c: &rusqlite::Connection, id: &str) -> Result<Map<String, Value>, String> {
    let body: Option<String> = c
        .query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    body.map(|body| serde_json::from_str(&body).map_err(|e| e.to_string()))
        .unwrap_or_else(|| Ok(Map::new()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookCard {
    pub owner: String,
    pub name: String,
    pub receipt: String,
    pub version: String,
    pub suggestion: HookSuggestion,
}

pub fn hook_suggestions() -> Vec<HookCard> {
    global::<Activity>().get();
    let journal = crate::features::finance::ledger::transactions_snapshot();
    let Ok(batches) = with_db(|c| {
        let mut q =
            c.prepare("SELECT ext,receipt,body FROM ext_import_hook_batches ORDER BY rowid DESC")?;
        q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()
    }) else {
        return Vec::new();
    };
    batches
        .into_iter()
        .filter_map(|(id, receipt, body)| {
            let batch: StoredHookBatch = serde_json::from_str(&body).ok()?;
            let ext = get(&id)?;
            if !enabled(&id, &batch.version) || !current_rows(&journal, &batch.rows) {
                return None;
            }
            let private = storage(&id).ok()?;
            let cards = batch
                .suggestions
                .into_iter()
                .filter(|s| applicable(&private, s))
                .map(|suggestion| HookCard {
                    owner: id.clone(),
                    name: ext.manifest().name.clone(),
                    receipt: receipt.clone(),
                    version: batch.version.clone(),
                    suggestion,
                })
                .collect::<Vec<_>>();
            Some(cards)
        })
        .flatten()
        .collect()
}
fn stale() -> String {
    copy(
        "This import suggestion is no longer current.",
        "这条导入建议已失效。",
    )
    .into()
}
pub fn resolve_hook(card: &HookCard, apply: bool) -> Result<(), String> {
    if !untracked(hook_suggestions).contains(card) {
        return Err(stale());
    }
    let result=db::with(|c|->Result<(),String>{
        let tx=c.unchecked_transaction().map_err(|e|e.to_string())?;
        let body:String=tx.query_row("SELECT body FROM ext_import_hook_batches WHERE ext=?1 AND receipt=?2",params![card.owner,card.receipt],|r|r.get(0)).map_err(|_|stale())?;
        let mut batch:StoredHookBatch=serde_json::from_str(&body).map_err(|_|stale())?;
        if batch.version!=card.version || !batch.suggestions.contains(&card.suggestion) || !current_rows(&repository::transactions(&tx).map_err(|e|e.to_string())?,&batch.rows){return Err(stale());}
        let mut private=private_in(&tx,&card.owner)?;
        if !applicable(&private,&card.suggestion){return Err(stale());}
        if apply {
            for change in &card.suggestion.patch {private.insert(change.key.clone(),change.value.json());}
            let body=serde_json::to_string(&private).map_err(|e|e.to_string())?;
            if body.len()>MAX_STORAGE {return Err(copy("The extension's private storage is full.","扩展自有数据空间已满。").into());}
            tx.execute("INSERT INTO ext_storage VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body",params![card.owner,body]).map_err(|e|e.to_string())?;
        }
        batch.suggestions.retain(|s|s!=&card.suggestion);
        if batch.suggestions.is_empty(){tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1 AND receipt=?2",params![card.owner,card.receipt]).map_err(|e|e.to_string())?;}
        else{tx.execute("UPDATE ext_import_hook_batches SET body=?3 WHERE ext=?1 AND receipt=?2",params![card.owner,card.receipt,serde_json::to_string(&batch).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?;}
        append_audit(&tx,&card.owner,if apply{"import-hook-updated"}else{"import-hook-ignored"}).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e|e.to_string())
    }).ok_or("database unavailable")?;
    result?;
    if apply {
        publications::storage_changed(&card.owner);
    } else {
        audit_changed();
    }
    Ok(())
}
