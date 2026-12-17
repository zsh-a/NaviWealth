//! Backup files the owner keeps themselves, so recovery never depends on a
//! WebDAV folder. An export seals the same bundle as a WebDAV backup with
//! the backup passphrase and stages it for the system share sheet or a
//! desktop save dialog. Android uses its cache and retains handoff files
//! briefly so the receiving app can read from its granted URI. A picked file restores
//! exactly as a WebDAV backup does: it is opened first, and a wrong
//! passphrase or a malformed file leaves the device untouched.
//!
//! Exports use the explicitly saved backup passphrase. The passphrase
//! entered for a restore opens that backup only; it never changes the
//! saved key for future exports.

#[cfg(any(target_os = "android", test))]
use std::time::{Duration, SystemTime};
use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
};

use nsh_core::{file_dialog::SaveDialog, prelude::*};
use nsh_extra::share::{self, ShareAction, ShareRequest};

use crate::{
    features::backup::{workflow as backup, workflow::Failure},
    infrastructure::{backup::format as sealed, clock, database as db, diagnostics::Operation},
};

/// Desktop handoff folder.
#[cfg(not(target_os = "android"))]
const DIR: &str = "exports";
#[cfg(any(target_os = "android", test))]
const SHARE_RETENTION: Duration = Duration::from_secs(24 * 60 * 60);

/// A sealed backup written on the device, ready to hand over.
#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    pub name: String,
    pub path: PathBuf,
    pub missing: usize,
}

/// How handing a backup file over ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivered {
    /// The share sheet reports the owner chose a target.
    Shared,
    /// The save dialog's file was written.
    Saved,
    /// The owner closed the share sheet or the save dialog.
    Dismissed,
}

async fn export_dir() -> Result<PathBuf, Failure> {
    #[cfg(target_os = "android")]
    {
        let answer = host_call("storage.exportCache", serde_json::Value::Null)
            .await
            .map_err(|_| Failure::Storage)?;
        answer
            .as_str()
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or(Failure::Storage)
    }
    #[cfg(not(target_os = "android"))]
    {
        Ok(data_dir().unwrap_or_else(std::env::temp_dir).join(DIR))
    }
}

/// Seals the database and optional photos into a handoff file.
pub async fn export(with_photos: bool) -> Result<Export, Failure> {
    let passphrase = backup::kept_passphrase().ok_or(Failure::NoPassphrase)?;
    let previous = backup::claim().ok_or(Failure::Busy)?;
    let diagnostic = Operation::start("backup", "backup.export");
    let result = async {
        let folder = export_dir().await?;
        let snapshot = backup::seal_snapshot(passphrase, with_photos, clock::now_ms()).await?;
        background(async move {
            #[cfg(target_os = "android")]
            expire_exports(&folder, SystemTime::now());
            let file = write_snapshot(&folder, snapshot)?;
            #[cfg(not(target_os = "android"))]
            remove_exports(&folder, |path, _| path != file.path);
            Ok(file)
        })
        .await
        .map_err(|_| Failure::Storage)?
    }
    .await;
    backup::release(previous);
    backup::record_result(diagnostic, &result);
    result
}

/// A complete export appears only after its encrypted bytes have been written.
fn write_snapshot(folder: &Path, snapshot: backup::SealedSnapshot) -> Result<Export, Failure> {
    let backup::SealedSnapshot {
        name,
        bytes,
        missing,
    } = snapshot;
    let path = folder.join(&name);
    fs::create_dir_all(folder).map_err(|_| Failure::Storage)?;
    let partial = path.with_extension("partial");
    let result = fs::write(&partial, bytes).and_then(|()| fs::rename(&partial, &path));
    if result.is_err() {
        let _ = fs::remove_file(partial);
    }
    result.map_err(|_| Failure::Storage)?;
    Ok(Export {
        name,
        path,
        missing,
    })
}

fn is_export_name(name: &str) -> bool {
    let complete = match name.strip_suffix(".partial") {
        Some(stem) => Cow::Owned(format!("{stem}.{}", sealed::EXTENSION)),
        None => Cow::Borrowed(name),
    };
    let Some(day) = complete
        .strip_prefix("naviwealth-")
        .and_then(|s| s.get(..10))
    else {
        return false;
    };
    sealed::created_ms(&complete).is_some_and(|ms| {
        day.parse::<jiff::civil::Date>().is_ok()
            && sealed::file_name(day, ms, sealed::has_photos(&complete)) == complete
    })
}

fn remove_exports(folder: &Path, expired: impl Fn(&Path, &fs::Metadata) -> bool) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().is_some_and(is_export_name)
            && let Ok(metadata) = fs::symlink_metadata(entry.path())
            && metadata.is_file()
            && expired(&entry.path(), &metadata)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(any(target_os = "android", test))]
fn expire_exports(folder: &Path, now: SystemTime) {
    remove_exports(folder, |_, metadata| {
        metadata
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age >= SHARE_RETENTION)
    });
}

/// Sweep expired handoff files from the Android cache.
#[cfg(target_os = "android")]
pub async fn sweep_exports() {
    let cache = export_dir()
        .await
        .inspect_err(|_| log::warn!("backup file: cache sweep unavailable"))
        .ok();
    let _ = background(async move {
        if let Some(folder) = cache {
            expire_exports(&folder, SystemTime::now());
        }
    })
    .await;
}

/// Hands `export` to the share sheet, or to a save dialog where there is
/// none. A share or save that went through is remembered as the last export.
pub async fn deliver(export: Export) -> Result<Delivered, Failure> {
    let delivered = if share::available().await {
        let request = ShareRequest::new()
            .title(export.name.clone())
            .file(export.path.clone());
        match share::show(request).await {
            Ok(outcome) if outcome.action == ShareAction::Dismissed => Delivered::Dismissed,
            Ok(_) => Delivered::Shared,
            Err(error) => {
                log::warn!("backup file: share failed: {}", error.message);
                return Err(Failure::Unavailable);
            }
        }
    } else {
        let dialog = SaveDialog::new().file_name(export.name.clone());
        match pick_save_path(dialog).await {
            Ok(Some(target)) => {
                let source = export.path.clone();
                background(async move { std::fs::copy(source, target).map(drop) })
                    .await
                    .map_err(|_| Failure::Storage)?
                    .map_err(|error| {
                        log::error!("backup file: could not save the copy: {error}");
                        Failure::Storage
                    })?;
                Delivered::Saved
            }
            Ok(None) => Delivered::Dismissed,
            Err(error) => {
                log::warn!("backup file: no save dialog: {error}");
                return Err(Failure::Unavailable);
            }
        }
    };
    #[cfg(target_os = "android")]
    match delivered {
        Delivered::Shared => {
            // The receiver can open its URI after the chooser returns.
            let _ =
                fs::File::open(&export.path).and_then(|file| file.set_modified(SystemTime::now()));
        }
        Delivered::Dismissed => {
            let _ = fs::remove_file(&export.path);
        }
        Delivered::Saved => {}
    }
    if delivered != Delivered::Dismissed {
        backup::exported(clock::now_ms());
    }
    Ok(delivered)
}

pub(crate) fn latest_safety() -> Option<String> {
    fs::read_dir(db::safety_dir())
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_export_name(name) && name.ends_with(".nwbk"))
        .max_by_key(|name| sealed::created_ms(name))
}

/// Keep the previous recovery point until the live transaction commits.
pub(crate) struct SafetyCopy(Option<Export>);

impl Drop for SafetyCopy {
    fn drop(&mut self) {
        if let Some(file) = self.0.take() {
            let _ = fs::remove_file(file.path);
        }
    }
}

impl SafetyCopy {
    pub(super) fn commit(mut self) -> usize {
        let file = self.0.take().expect("uncommitted safety copy");
        remove_exports(&db::safety_dir(), |path, _| path != file.path);
        file.missing
    }
}

pub(super) async fn safety_copy(passphrase: String) -> Result<SafetyCopy, Failure> {
    let folder = db::safety_dir();
    let last = latest_safety()
        .as_deref()
        .and_then(sealed::created_ms)
        .unwrap_or_default();
    let snapshot = backup::seal_snapshot(passphrase, true, clock::now_ms().max(last + 1)).await?;
    background(async move { write_snapshot(&folder, snapshot).map(|file| SafetyCopy(Some(file))) })
        .await
        .map_err(|_| Failure::Storage)?
}

pub(super) async fn read_safety(name: String) -> Result<Vec<u8>, Failure> {
    let path = db::safety_dir().join(name);
    background(async move { fs::read(path) })
        .await
        .map_err(|_| Failure::Storage)?
        .map_err(|_| Failure::Storage)
}

/// Stage one of restoring a backup file: open it with the typed (or kept) passphrase and
/// dry-run it. Nothing changes; `backup::restore_previewed` finishes the restore.
pub async fn preview(file: Vec<u8>, typed: String) -> Result<backup::Preview, Failure> {
    let passphrase = backup::restore_key(&typed)?;
    let previous = backup::claim().ok_or(Failure::Busy)?;
    let result = backup::open_preview(file, passphrase).await;
    backup::release(previous);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_retains_recent_handoffs_and_other_files() {
        let folder = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        let old = sealed::file_name("2026-12-01", 1_796_083_200_000, true);
        let partial = Path::new(&old).with_extension("partial");
        let recent = sealed::file_name("2026-12-02", 1_796_169_600_000, false);
        let unrelated = "my-personal-copy-1796083200000.nwbk";
        for (path, last_modified) in [
            (Path::new(&old), now - SHARE_RETENTION),
            (partial.as_path(), now - SHARE_RETENTION),
            (Path::new(&recent), now - Duration::from_secs(60)),
            (Path::new(unrelated), now - SHARE_RETENTION),
        ] {
            fs::File::create(folder.path().join(path))
                .unwrap()
                .set_modified(last_modified)
                .unwrap();
        }
        expire_exports(folder.path(), now);
        assert!(!folder.path().join(old).exists());
        assert!(!folder.path().join(partial).exists());
        assert!(folder.path().join(recent).exists());
        assert!(folder.path().join(unrelated).exists());
    }
}
