//! Explicit, reviewed maintenance of a single-owner WebDAV folder. Merely
//! listing the folder or running a backup never moves or deletes a file.
use super::{
    vault::Vault,
    webdav::{Client, Inventory, RemoteFile},
    workflow::{self, Failure},
};
use crate::infrastructure::{
    backup::{
        bundle::{self, Image},
        format::{self, BackupError},
    },
    photos,
};
use nsh_core::prelude::blocking;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Organize,
    Clean { keep: usize },
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Usage {
    pub backups: usize,
    pub photos: usize,
    pub flat: usize,
    pub snapshot_bytes: Option<u64>,
    pub image_bytes: Option<u64>,
}

fn bytes(files: &[RemoteFile]) -> Option<u64> {
    files
        .iter()
        .try_fold(0u64, |sum, f| sum.checked_add(f.bytes?))
}

pub(super) async fn usage() -> Result<Usage, Failure> {
    let folder = workflow::folder();
    blocking(move || {
        let files = folder.connect()?.inventory()?;
        if !files.complete && !files.snapshots.is_empty() {
            return Err(Failure::UnsafeCleanup);
        }
        Ok(Usage {
            backups: files.snapshots.len(),
            photos: files.images.len(),
            flat: files
                .images
                .iter()
                .filter(|f| !f.name.contains('/'))
                .count(),
            snapshot_bytes: bytes(&files.snapshots),
            image_bytes: bytes(&files.images),
        })
    })
    .await
    .map_err(|_| Failure::Storage)?
}

fn archived(dir: &Path) -> Result<HashSet<String>, Failure> {
    Ok(photos::inventory(dir)
        .map_err(|_| Failure::Storage)?
        .into_iter()
        .filter_map(|asset| asset.archive)
        .collect())
}

pub(super) struct Plan {
    client: Client,
    dir: PathBuf,
    local: HashSet<String>,
    before: Inventory,
    action: Action,
    snapshots: Vec<RemoteFile>,
    images: Vec<RemoteFile>,
}

// The caller holds the app's exclusive file-operation lease through the
// review dialog. A new archive or destination cannot slip into the plan.
pub(super) async fn preview(action: Action) -> Result<Plan, Failure> {
    let folder = workflow::folder();
    let passphrase = workflow::kept_passphrase().ok_or(Failure::NoPassphrase)?;
    let salt = workflow::archive_config().map(|(_, salt)| salt);
    let full = workflow::full_backup_ms();
    let dir = photos::folder().ok_or(Failure::Storage)?;
    blocking(move || {
        let mut client = folder.connect()?;
        let before = client.inventory()?;
        let local = archived(&dir)?;
        let mut plan = Plan {
            client,
            dir,
            local,
            before,
            action,
            snapshots: vec![],
            images: vec![],
        };
        plan.check(passphrase, salt, full)?;
        Ok(plan)
    })
    .await
    .map_err(|_| Failure::Storage)?
}

impl Plan {
    fn check(
        &mut self,
        key: String,
        salt: Option<[u8; 16]>,
        full: Option<i64>,
    ) -> Result<(), Failure> {
        let files = &self.before;
        if !files.complete
            || files.snapshots.is_empty()
            || files.snapshots.iter().any(|f| f.tag().is_err())
        {
            return Err(Failure::UnsafeCleanup);
        }
        let available: HashSet<_> = files
            .images
            .iter()
            .filter_map(RemoteFile::image_id)
            .collect();
        if available.len() != files.images.len()
            || !self.local.iter().all(|id| available.contains(id.as_str()))
        {
            return Err(Failure::UnsafeCleanup);
        }
        let mut protected = self.local.clone();
        let mut expired = HashSet::new();
        let mut kept_photos = false;
        let mut kept_full = false;
        for (index, file) in files.snapshots.iter().enumerate() {
            let (header, reader) = format::reader(self.client.snapshot(&file.name)?, &key)?;
            let mut ids = HashSet::new();
            let mut has_photos = false;
            // Consume the authenticated FINAL frame even for data-only files.
            bundle::decode(reader, |_, image| {
                has_photos = true;
                if header.vault.is_some()
                    && let Image::Bytes(bytes) = image
                {
                    let id = String::from_utf8(bytes).map_err(|_| BackupError::NotABackup)?;
                    if !available.contains(id.as_str()) {
                        return Err(BackupError::NotABackup);
                    }
                    ids.insert(id);
                }
                Ok(())
            })?;
            let stamp = header.created_at_ms;
            if format::created_ms(&file.name) != Some(stamp)
                || format::has_photos(&file.name) != has_photos
            {
                return Err(Failure::UnsafeCleanup);
            }
            // Saved completion times can be slightly later than capture.
            let last_full = !kept_full && full.is_some_and(|t| stamp <= t);
            kept_full |= last_full;
            let latest_photos = has_photos && !kept_photos;
            kept_photos |= has_photos;
            if let Action::Clean { keep } = self.action
                && index >= keep.max(1)
                && !latest_photos
                && !last_full
            {
                self.snapshots.push(file.clone());
                expired.extend(ids);
            } else {
                protected.extend(ids);
            }
        }

        let mut vault = None;
        for file in &files.images {
            let id = file.image_id().ok_or(Failure::UnsafeCleanup)?;
            match self.action {
                Action::Organize if file.name.contains('/') || !protected.contains(id) => continue,
                Action::Clean { .. } if protected.contains(id) => continue,
                Action::Clean { .. } if !expired.contains(id) => {
                    // Interrupted uploads have no manifest. Only reclaim an
                    // object if it authenticates under this device's vault.
                    let Some(scope) = salt else { continue };
                    if vault.is_none() {
                        vault = Some(Vault::new(self.client.clone(), &key, scope)?);
                    }
                    match vault.as_ref().unwrap().fetch(id) {
                        Err(Failure::NotABackup) => continue,
                        result => {
                            result?;
                        }
                    }
                }
                _ => {}
            }
            file.tag().map_err(|_| Failure::UnsafeCleanup)?;
            self.images.push(file.clone());
        }
        Ok(())
    }

    pub fn counts(&self) -> (usize, usize, Option<u64>) {
        let size = bytes(&self.snapshots).and_then(|n| n.checked_add(bytes(&self.images)?));
        (self.snapshots.len(), self.images.len(), size)
    }

    pub async fn apply(mut self) -> Result<(), Failure> {
        blocking(move || {
            if self.before != self.client.inventory()? || self.local != archived(&self.dir)? {
                return Err(Failure::UnsafeCleanup);
            }
            if self.action == Action::Organize {
                for file in &self.images {
                    self.client.relocate(file)?;
                }
                return Ok(());
            }
            // An interruption must leave extra objects, never a dangling
            // reference. Re-list before sweeping, including after HTTP 2xx.
            for file in &self.snapshots {
                self.client.delete(file)?;
            }
            if !self.snapshots.is_empty() && !self.images.is_empty() {
                let removed: HashSet<_> = self.snapshots.iter().map(|f| &f.name).collect();
                self.before.snapshots.retain(|f| !removed.contains(&f.name));
                if self.client.inventory()? != self.before {
                    return Err(Failure::UnsafeCleanup);
                }
            }
            for file in &self.images {
                self.client.delete(file)?;
            }
            Ok(())
        })
        .await
        .map_err(|_| Failure::Storage)?
    }
}
