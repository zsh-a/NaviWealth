use super::*;
/// Reject malformed records before replacing anything, using the same health
/// contracts as normal loading and confirmed writes.
pub(super) fn validate_extensions(connection: &Connection) -> Result<(), String> {
    let check = || -> rusqlite::Result<()> {
        use navi_extensions::{
            MAX_STORAGE, OwnerKind, Package, StoredEvent, is_owner_kind_id, valid_extension_id,
        };
        let mut manifests = std::collections::HashMap::new();
        let mut namespace_ids = std::collections::HashSet::new();
        let mut q = connection.prepare("SELECT ext, body FROM ext_packages")?;
        for row in q.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })? {
            let (id, body) = row?;
            if !valid_extension_id(&id) || !namespace_ids.insert(id.clone()) {
                return Err(rusqlite::Error::InvalidQuery);
            }
            if let Some(body) = body {
                let package = Package::parse_revision(body.as_bytes(), &id, None)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
                manifests.insert(id, package.manifest);
            }
        }
        bundled_defaults::validate(connection)?;
        navi_extensions::check_dependency_graph(manifests.values())
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let mut private_schemas = std::collections::HashMap::new();
        let mut private = connection.prepare("SELECT ext,body FROM ext_private_data")?;
        for row in
            private.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        {
            let (id, body) = row?;
            if !namespace_ids.contains(&id) || body.len() > navi_extensions::MAX_PRIVATE_BYTES {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let data: navi_extensions::PrivateDatabase =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            data.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
            if manifests.get(&id).is_some_and(|manifest| {
                manifest
                    .private_data
                    .as_ref()
                    .is_none_or(|schema| !data.schema.definition_eq(schema))
            }) || private_schemas.insert(id, data.schema).is_some()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        if manifests.iter().any(|(id, manifest)| {
            manifest.private_data.is_some() != private_schemas.contains_key(id)
        }) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut pairs =
            connection.prepare("SELECT reader,provider,body,granted FROM ext_pair_grants")?;
        let mut pair_count = 0usize;
        let mut pair_ids = std::collections::HashSet::new();
        for row in pairs.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (reader, provider, body, granted) = row?;
            let dep: navi_extensions::Dependency =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            if dep.provider != provider
                || !matches!(granted, 0 | 1)
                || dep.check(&reader).is_err()
                || manifests
                    .get(&reader)
                    .is_none_or(|manifest| !manifest.dependencies.contains(&dep))
                || (granted == 1 && !manifests.contains_key(&provider))
                || !pair_ids.insert((reader, provider))
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            pair_count += 1;
        }
        if pair_count
            != manifests
                .values()
                .map(|manifest| manifest.dependencies.len())
                .sum::<usize>()
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let hook_count: i64 =
            connection.query_row("SELECT count(*) FROM ext_import_hook_batches", [], |r| {
                r.get(0)
            })?;
        if hook_count > 0 {
            let journal = navi_finance::repository::transactions(connection)
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            let mut hook_batches =
                connection.prepare("SELECT ext,receipt,body FROM ext_import_hook_batches")?;
            let mut counts = std::collections::HashMap::<String, usize>::new();
            let mut seen = std::collections::HashSet::new();
            for row in hook_batches.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })? {
                let (ext, receipt, body) = row?;
                if !valid_extension_id(&ext)
                    || !navi_extensions::valid_hook_receipt(&receipt)
                    || body.len() > navi_extensions::MAX_HOOK_BATCH_BYTES
                    || !seen.insert((ext.clone(), receipt))
                {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                let batch: navi_extensions::StoredHookBatch =
                    serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
                batch.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
                let count = counts.entry(ext.clone()).or_default();
                *count += 1;
                let active:bool=connection.query_row("SELECT EXISTS(SELECT 1 FROM ext_state WHERE ext=?1 AND enabled=1) AND EXISTS(SELECT 1 FROM ext_grants WHERE ext=?1 AND permission='read-finance' AND granted=1) AND EXISTS(SELECT 1 FROM ext_grants WHERE ext=?1 AND permission='import-hook' AND granted=1)",[&ext],|r|r.get(0))?;
                if *count > navi_extensions::MAX_HOOK_BATCHES
                    || !active
                    || manifests
                        .get(&ext)
                        .is_none_or(|m| !m.import_committed || m.version != batch.version)
                    || !crate::extension_host::hook_contract::current_rows(&journal, &batch.rows)
                {
                    return Err(rusqlite::Error::InvalidQuery);
                }
            }
        }
        let mut q = connection.prepare("SELECT ext,body FROM ext_storage")?;
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, body) = row?;
            if !valid_extension_id(&id)
                || body.len() > MAX_STORAGE
                || serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&body)
                    .is_err()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let invalid: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM ext_state WHERE enabled NOT IN (0,1) OR enabled IS NULL)
                 OR EXISTS(SELECT 1 FROM ext_grants WHERE granted NOT IN (0,1) OR granted IS NULL OR permission IS NULL)
                 OR EXISTS(SELECT ext FROM ext_audit GROUP BY ext HAVING count(*) > 20)
                 OR EXISTS(SELECT ext FROM ext_event_kinds GROUP BY ext HAVING count(*) > 24)",
            [], |r| r.get(0))?;
        if invalid {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut permissions = connection.prepare("SELECT DISTINCT permission FROM ext_grants")?;
        for key in permissions.query_map([], |r| r.get::<_, String>(0))? {
            if serde_json::from_value::<navi_extensions::Permission>(serde_json::Value::String(
                key?,
            ))
            .is_err()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut namespaces = connection.prepare(
            "SELECT ext FROM ext_state UNION SELECT ext FROM ext_grants UNION SELECT ext FROM ext_audit",
        )?;
        for id in namespaces.query_map([], |r| r.get::<_, String>(0))? {
            if !valid_extension_id(&id?) {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut audit = connection.prepare("SELECT at,event FROM ext_audit")?;
        for row in audit.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (at, event) = row?;
            if at < 0
                || !matches!(
                    event.as_str(),
                    "contract-passed"
                        | "contract-failed"
                        | "ran"
                        | "action-ran"
                        | "effect-failed"
                        | "effect-limit"
                        | "storage-failed"
                        | "private-data-failed"
                        | "runtime-disabled"
                        | "run-failed"
                        | "enabled"
                        | "disabled"
                        | "grant-added"
                        | "grant-revoked"
                        | "installed"
                        | "uninstalled"
                        | "event-recorded"
                        | "event-updated"
                        | "event-removed"
                        | "event-restored"
                        | "updated"
                        | "rolled-back"
                        | "event-kind-added"
                        | "event-kind-updated"
                        | "suggestion-dismissed"
                        | "statement-parsed"
                        | "statement-parse-failed"
                        | "pair-granted"
                        | "pair-revoked"
                        | "control-changed"
                        | "source-task-requested"
                        | "source-task-cancelled"
                        | "source-task-discarded"
                        | "source-task-failed"
                        | "source-task-completed"
                        | "file-task-requested"
                        | "file-task-cancelled"
                        | "file-task-discarded"
                        | "file-task-failed"
                        | "file-task-completed"
                        | "model-task-requested"
                        | "model-task-cancelled"
                        | "model-task-discarded"
                        | "model-task-failed"
                        | "model-task-completed"
                        | "model-review-requested"
                        | "model-review-discarded"
                        | "model-review-failed"
                        | "model-review-completed"
                        | "service-ran"
                        | "service-failed"
                        | "foreground-ran"
                        | "foreground-failed"
                        | "foreground-dismissed"
                        | "foreground-applied"
                        | "import-hook-ran"
                        | "import-hook-failed"
                        | "import-hook-updated"
                        | "import-hook-ignored"
                        | "statement-enriched"
                        | "statement-enrichment-failed"
                        | "statement-enrichment-applied"
                        | "assistant-tool-requested"
                        | "assistant-tool-ran"
                        | "assistant-tool-failed"
                        | "assistant-tool-discarded"
                )
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let too_many: bool = connection.query_row(
            "SELECT EXISTS(SELECT ext FROM ext_dismissals GROUP BY ext HAVING count(*)>128)",
            [],
            |r| r.get(0),
        )?;
        if too_many {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut dismissals = connection.prepare("SELECT ext,key,at FROM ext_dismissals")?;
        for row in dismissals.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })? {
            let (ext, key, at) = row?;
            if !valid_extension_id(&ext)
                || key.is_empty()
                || key.len() > 120
                || key.chars().any(char::is_control)
                || at < 0
                || jiff::Timestamp::from_millisecond(at).is_err()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut retained_private = std::collections::HashSet::new();
        let mut versions =
            connection.prepare("SELECT ext,version,body,archived_at_ms FROM ext_versions")?;
        let mut seen = std::collections::HashSet::new();
        for row in versions.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (ext, version, body, at) = row?;
            let package = Package::parse_revision(body.as_bytes(), &ext, Some(&version))
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            if !manifests.contains_key(&ext)
                && private_schemas.get(&ext).is_some_and(|schema| {
                    package
                        .manifest
                        .private_data
                        .as_ref()
                        .is_some_and(|candidate| schema.definition_eq(candidate))
                })
            {
                retained_private.insert(ext.clone());
            }
            if at < 0
                || jiff::Timestamp::from_millisecond(at).is_err()
                || manifests.get(&ext).is_some_and(|m| m.version == version)
                || !seen.insert((ext, version))
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        if private_schemas
            .keys()
            .any(|id| !manifests.contains_key(id) && !retained_private.contains(id))
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut kinds = connection.prepare("SELECT ext,id,body FROM ext_event_kinds")?;
        let mut owner_kinds = std::collections::HashMap::new();
        let mut counts = std::collections::HashMap::<String, (usize, usize)>::new();
        for row in kinds.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (ext, id, body) = row?;
            if !valid_extension_id(&ext) || body.len() > 8192 {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let kind: OwnerKind =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            kind.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
            if kind.kind.id != id
                || manifests.get(&ext).is_some_and(|manifest| {
                    manifest
                        .record_kinds
                        .iter()
                        .any(|k| k.id == id && k.value != kind.kind.value)
                })
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let count = counts.entry(ext.clone()).or_default();
            if kind.custom {
                count.0 += 1;
            } else {
                count.1 += 1;
            }
            if count.0 > 12 || count.1 > 12 || owner_kinds.insert((ext, id), kind).is_some() {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut records = connection.prepare("SELECT id,ext,body FROM ext_events")?;
        for row in records.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (id, ext, body) = row?;
            if body.len() > 8192 {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let event: StoredEvent =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            event.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
            let owner = owner_kinds.get(&(ext.clone(), event.kind.id.clone()));
            if event.id != id
                || event.extension_id != ext
                || event.day.parse::<navi_health::meal::Day>().is_err()
                || jiff::Timestamp::from_millisecond(event.at_ms).is_err()
                || manifests.get(&ext).is_some_and(|manifest| {
                    manifest
                        .record_kinds
                        .iter()
                        .any(|k| k.id == event.kind.id && k.value != event.kind.value)
                })
                || owner.is_some_and(|kind| kind.kind.value != event.kind.value)
                || (is_owner_kind_id(&event.kind.id) && owner.is_none())
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        Ok(())
    };
    check().map_err(|e| e.to_string())
}
