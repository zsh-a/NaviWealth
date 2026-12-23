//! The same row participates in the live transaction, backup rehearsal and rollback.
use super::{Settings, model_profiles::hex_id, normalize};
use crate::{
    features::{backup::webdav::Folder, models::profile::AccountError},
    infrastructure::database::{RestoreSettings, Store},
};
use navi_finance::account::AccountKind;
use navi_storage::TableSpec;
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashSet;

pub(crate) fn read(c: &Connection) -> Result<Option<Settings>, String> {
    let body: Option<String> = c
        .query_row("SELECT body FROM app_preferences WHERE id=1", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    body.map(|raw| serde_json::from_str(&raw).map_err(|e| e.to_string()))
        .transpose()
}

pub(super) fn write(c: &Connection, value: &Settings) -> Result<(), String> {
    let raw = serde_json::to_string(value).map_err(|e| e.to_string())?;
    c.execute("INSERT INTO app_preferences(id,body) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET body=excluded.body", [raw])
        .map_err(|e| e.to_string())?;
    Ok(())
}

impl Settings {
    pub(crate) fn model_count(&self) -> i64 {
        self.models.len() as i64
    }

    fn validate_destinations(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        let mut destinations = HashSet::new();
        for profile in &self.models {
            if !hex_id(&profile.id)
                || !ids.insert(&profile.id)
                || !destinations.insert(profile.account.fingerprint())
                || profile.name.chars().any(char::is_control)
                || profile
                    .account
                    .validate()
                    .iter()
                    .any(|e| *e != AccountError::ApiKey)
            {
                return Err("invalid model profile".into());
            }
        }
        if !self.backup.url.is_empty()
            && (Folder {
                url: self.backup.url.clone(),
                username: self.backup.username.clone(),
                ..Default::default()
            })
            .base()
            .is_none()
        {
            return Err("invalid backup destination".into());
        }
        Ok(())
    }

    fn reconcile(&mut self, c: &Connection) -> Result<(), String> {
        normalize(self);
        if let Some(id) = &self.active_model
            && !self.models.iter().any(|p| &p.id == id)
        {
            self.active_model = None;
        }
        let accounts = navi_finance::repository::accounts(c).map_err(|e| e.to_string())?;
        let valid = |name: &mut Option<String>, kind: Option<AccountKind>| {
            if let Some(id) = name
                && !accounts.iter().any(|a| {
                    a.as_str() == id && kind.map_or_else(|| a.kind().is_own(), |k| k == a.kind())
                })
            {
                *name = None;
            }
        };
        valid(&mut self.ledger.own, None);
        valid(&mut self.ledger.other, None);
        valid(&mut self.ledger.expense, Some(AccountKind::Expenses));
        valid(&mut self.ledger.income, Some(AccountKind::Income));
        let ids = |sql: &str| -> rusqlite::Result<HashSet<String>> {
            c.prepare(sql)?.query_map([], |r| r.get(0))?.collect()
        };
        let threads = ids("SELECT id FROM assistant_threads").map_err(|e| e.to_string())?;
        self.topics.pinned.retain(|id| threads.contains(id));
        self.topics.archived.retain(|id| threads.contains(id));
        let installed = ids("SELECT ext FROM ext_packages").map_err(|e| e.to_string())?;
        self.providers
            .retain(|key, id| id != key.default_id() && installed.contains(id));
        Ok(())
    }
}

/// Export even the default settings, so an empty profile can be restored deliberately.
pub(crate) fn prepare_export(copy: &Connection) -> Result<(), String> {
    let mut prefs = read(copy)?.unwrap_or_default();
    prefs.validate_destinations()?;
    for p in &mut prefs.models {
        p.needs_key |= p.credential_revision.take().is_some();
    }
    write(copy, &prefs)
}

pub(crate) fn prepare_restore(
    source: &Connection,
    current: &Connection,
    policy: RestoreSettings,
) -> Result<(), String> {
    let local = read(current)?.unwrap_or_default();
    let incoming = read(source)?;
    if let Some(prefs) = &incoming {
        prefs.validate_destinations()?;
        if prefs.models.iter().any(|p| p.credential_revision.is_some()) {
            return Err("backup contains a local credential reference".into());
        }
    }
    let mut chosen = if let Some(mut prefs) = incoming.filter(|_| policy != RestoreSettings::Keep) {
        // Keep the upload scope and schedule paired with the authorized destination.
        if policy == RestoreSettings::ImportExceptWebDav {
            prefs.backup = local.backup;
        }
        // Never use a backup-supplied slot, even for a known profile ID.
        for p in &mut prefs.models {
            if p.needs_key
                && let Some(previous) = local.models.iter().find(|old| {
                    old.id == p.id && old.account.fingerprint() == p.account.fingerprint()
                })
            {
                p.credential_revision
                    .clone_from(&previous.credential_revision);
            }
        }
        prefs
    } else {
        local
    };
    chosen.reconcile(source)?;
    write(source, &chosen)
}

pub(crate) const STORE: Store = Store {
    export: prepare_export,
    restore: prepare_restore,
    ..Store::new(&[TableSpec::portable("app_preferences", "id, body")])
};
