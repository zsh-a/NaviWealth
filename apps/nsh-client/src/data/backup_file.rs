//! Backup files the owner keeps themselves, so recovery never depends on a
//! WebDAV folder. An export seals the same bundle as a WebDAV backup with
//! the backup passphrase and stages it for the system share sheet or a
//! desktop save dialog. Android uses its cache and retains handoff files
//! briefly so the receiving app can read from its granted URI. A picked file restores
//! exactly as a WebDAV backup does: it is opened first, and a wrong
//! passphrase or a malformed file leaves the device untouched.
//!
//! The passphrase is the one typed on the backup page, else the kept one.
//! A typed passphrase that sealed an export becomes the kept one; one that
//! opened a restored file is kept only when none was kept before (a fresh
//! install), never replacing the passphrase later backups use.

#[cfg(any(target_os = "android", test))]
use std::time::{Duration, SystemTime};
use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
};

use nsh_core::{file_dialog::SaveDialog, prelude::*};
use nsh_extra::share::{self, ShareAction, ShareRequest};

use super::{
    backup::{self, Failure},
    clock, db, photos,
};
use crate::domain::{
    backup::{self as sealed, MIN_PASSPHRASE},
    backup_bundle::Bundle,
};

/// Desktop handoff folder and the location used by earlier Android builds.
const DIR: &str = "exports";
#[cfg(any(target_os = "android", test))]
const SHARE_RETENTION: Duration = Duration::from_secs(24 * 60 * 60);

/// A sealed backup written on the device, ready to hand over.
#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    pub name: String,
    pub path: PathBuf,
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
            .map_err(|error| {
                log::warn!("backup file: Android cache unavailable: {error}");
                Failure::Storage
            })?;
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

/// The passphrase a file operation uses: the one `typed`, else the kept
/// one; [`Failure::NoPassphrase`] when neither is long enough.
pub fn passphrase(typed: &str) -> Result<String, Failure> {
    if typed.is_empty() {
        return backup::kept_passphrase().ok_or(Failure::NoPassphrase);
    }
    if typed.chars().count() >= MIN_PASSPHRASE {
        Ok(typed.to_owned())
    } else {
        Err(Failure::NoPassphrase)
    }
}

/// Seals the database and optional photos into a handoff file.
pub async fn export(typed: String, with_photos: bool) -> Result<Export, Failure> {
    let passphrase = passphrase(&typed)?;
    let previous = backup::claim().ok_or(Failure::Busy)?;
    let result = async {
        let folder = export_dir().await?;
        let database = db::snapshot().map_err(|error| {
            log::error!("backup file: no snapshot: {error}");
            Failure::Storage
        })?;
        let photos = if with_photos {
            photos::read_for_backup().await
        } else {
            Vec::new()
        };
        let now = clock::now_ms();
        let name = sealed::file_name(&clock::today().to_string(), now, !photos.is_empty());
        let bundle = Bundle { database, photos };
        let path = folder.join(&name);
        let target = path.clone();
        background(async move {
            #[cfg(target_os = "android")]
            expire_exports(&folder, SystemTime::now());
            let bytes = sealed::seal(&bundle, &passphrase, db::SCHEMA, now)?;
            write_export(&folder, &target, &bytes).map_err(|error| {
                log::error!("backup file: could not write the export: {error}");
                Failure::Storage
            })?;
            #[cfg(not(target_os = "android"))]
            remove_exports(&folder, |path, _| path != target);
            Ok::<_, Failure>(())
        })
        .await
        .map_err(|_| Failure::Storage)??;
        Ok(Export { name, path })
    }
    .await;
    backup::release(previous);
    if result.is_ok() && !typed.is_empty() {
        backup::keep_passphrase(typed);
    }
    result
}

/// A complete export appears only after its encrypted bytes have been written.
fn write_export(folder: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    let partial = path.with_extension("partial");
    let result = fs::write(&partial, bytes).and_then(|()| fs::rename(&partial, path));
    if result.is_err() {
        let _ = fs::remove_file(partial);
    }
    result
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

/// Sweep expired cache files, and the app-owned handoff copies from upgrades.
#[cfg(target_os = "android")]
pub async fn sweep_exports() {
    let legacy = data_dir().map(|path| path.join(DIR));
    let cache = export_dir().await.ok();
    let _ = background(async move {
        for folder in [legacy, cache].into_iter().flatten() {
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

/// Restores the backup `file` (its bytes, as picked). It is decrypted and
/// checked before anything on the device changes.
/// Seals the current database (no photos) into the app's private safety folder, keeping only
/// this latest copy, before a restore replaces the data.
pub(super) async fn safety_copy(passphrase: String) -> Result<String, Failure> {
    let database = db::snapshot().map_err(|error| {
        log::error!("backup file: no snapshot for the safety copy: {error}");
        Failure::Storage
    })?;
    let now = clock::now_ms();
    let name = sealed::file_name(&clock::today().to_string(), now, false);
    let folder = db::safety_dir();
    let target = folder.join(&name);
    background(async move {
        let bundle = Bundle {
            database,
            photos: Vec::new(),
        };
        let bytes = sealed::seal(&bundle, &passphrase, db::SCHEMA, now)?;
        write_export(&folder, &target, &bytes).map_err(|error| {
            log::error!("backup file: could not write the safety copy: {error}");
            Failure::Storage
        })?;
        remove_exports(&folder, |path, _| path != target);
        Ok::<_, Failure>(())
    })
    .await
    .map_err(|_| Failure::Storage)??;
    Ok(name)
}

/// Stage one of restoring a backup file: open it with the typed (or kept) passphrase and
/// dry-run it. Nothing changes; `backup::restore_previewed` finishes the restore.
pub async fn preview(file: Vec<u8>, typed: String) -> Result<backup::Preview, Failure> {
    let passphrase = passphrase(&typed)?;
    let previous = backup::claim().ok_or(Failure::Busy)?;
    let result = backup::open_preview(file, passphrase).await;
    backup::release(previous);
    if result.is_ok() && !typed.is_empty() && backup::kept_passphrase().is_none() {
        backup::keep_passphrase(typed);
    }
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
