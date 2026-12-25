//! The bundled asset provider owns these three preferences. Only its typed
//! allocation keys are visible to the host goal editor, never private storage.
use super::{
    Permission, append_audit, get,
    registry::providers::{self, ProviderKey},
    storage::publications,
    storage_in,
};
use crate::features::metrics::{Bucket, Dimension};
use rusqlite::Connection;
use serde_json::json;

const OWNER: &str = ProviderKey::Assets.default_id();

pub(crate) fn available() -> bool {
    providers::available(ProviderKey::Assets).as_deref() == Some(OWNER)
        && get(OWNER).is_some_and(|e| e.bundled() && e.granted.contains(&Permission::ReadPortfolio))
}

pub(crate) fn observe() {
    publications::observe_storage(OWNER);
}

fn key(dimension: Dimension) -> String {
    format!("allocation-targets-{}", dimension.key())
}

pub(crate) fn read(c: &Connection) -> Result<Vec<(Bucket, i64)>, String> {
    if !available() {
        return Ok(vec![]);
    }
    let storage = storage_in(c, OWNER)?;
    let mut result = Vec::new();
    for dimension in Dimension::ALL {
        let Some(values) = storage.get(&key(dimension)).and_then(|v| v.as_object()) else {
            continue;
        };
        for (name, v) in values {
            let bucket = Bucket {
                dimension,
                key: name.clone(),
            };
            if bucket.valid()
                && let Some(n) = v.as_i64().filter(|n| (0..=1000).contains(n))
            {
                result.push((bucket, n));
            }
        }
    }
    Ok(result)
}

/// Keep the goal history in step when a change comes from the original
/// signed allocation editor rather than the goal editor.
pub(super) fn sync_preference(
    tx: &rusqlite::Transaction<'_>,
    extension: &str,
    preference: &str,
    before: &serde_json::Value,
    after: &serde_json::Value,
) -> rusqlite::Result<()> {
    use crate::features::goals::{Native, sync_native};
    if extension != OWNER {
        return Ok(());
    }
    let Some(dimension) = Dimension::ALL.into_iter().find(|d| key(*d) == preference) else {
        return Ok(());
    };
    if !available() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut remaining = 1000_i64;
    for name in dimension.keys() {
        let old = before
            .get(*name)
            .and_then(serde_json::Value::as_i64)
            .filter(|v| (0..=1000).contains(v));
        let new = after
            .get(*name)
            .map(|value| {
                value
                    .as_i64()
                    .filter(|v| (0..=remaining).contains(v))
                    .ok_or(rusqlite::Error::InvalidQuery)
            })
            .transpose()?;
        remaining -= new.unwrap_or_default();
        if new != old {
            let bucket = Bucket {
                dimension,
                key: (*name).into(),
            };
            sync_native(tx, Native::Allocation(bucket), old, new)
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
        }
    }
    Ok(())
}

pub(crate) fn set(c: &Connection, changes: &[(Bucket, Option<i64>)]) -> Result<(), String> {
    if !available() {
        return Err("allocation_unavailable".into());
    }
    let mut storage = storage_in(c, OWNER)?;
    for (bucket, target) in changes {
        if !bucket.valid() || target.is_some_and(|v| !(0..=1000).contains(&v)) {
            return Err("allocation_unavailable".into());
        }
        let values = storage
            .entry(key(bucket.dimension))
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or("allocation_unavailable")?;
        match target {
            Some(value) => {
                values.insert(bucket.key.clone(), json!(value));
            }
            None => {
                values.remove(&bucket.key);
            }
        }
    }
    // Validate the final distribution: two targets can trade places in one proposal.
    for dimension in Dimension::ALL {
        if !changes.iter().any(|(b, _)| b.dimension == dimension) {
            continue;
        }
        let values = storage[&key(dimension)]
            .as_object()
            .ok_or("allocation_unavailable")?;
        let mut remaining = 1000_u64;
        for v in values.values() {
            let n = v
                .as_u64()
                .filter(|n| *n <= 1000)
                .ok_or("allocation_unavailable")?;
            remaining = remaining.checked_sub(n).ok_or("allocation_total")?;
        }
    }
    let body = serde_json::to_string(&storage).map_err(|_| "allocation_unavailable")?;
    if body.len() > navi_extensions::MAX_STORAGE {
        return Err("allocation_unavailable".into());
    }
    c.execute(
        "INSERT INTO ext_storage VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body",
        rusqlite::params![OWNER, body],
    )
    .map_err(|_| "allocation_unavailable")?;
    append_audit(c, OWNER, "control-changed").map_err(|_| "allocation_unavailable")?;
    Ok(())
}
pub(crate) fn changed() {
    publications::storage_changed(OWNER);
}
