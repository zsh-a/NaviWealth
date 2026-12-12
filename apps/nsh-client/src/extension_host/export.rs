//! Owner-initiated portable package or scoped, readable data export.
//! Neither format grants permissions or changes the installed extension.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use navi_extensions::{OwnerKind, Package, StoredEvent, valid_extension_id};
use nsh_core::{file_dialog::SaveDialog, prelude::*};
use nsh_extra::share::{self, ShareAction, ShareRequest};
use rusqlite::{Connection, OptionalExtension};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::{
    i18n::catalog::copy,
    infrastructure::{clock, database as db},
};

const PREFIX: &str = "naviwealth-extension-export-";
const SHARE_RETENTION: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ROWS: usize = 100_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExportMode {
    Package,
    Root,
    Data,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Delivered {
    Shared,
    Saved,
    Dismissed,
}

fn read_error(_: impl std::fmt::Display) -> String {
    copy("Could not read the extension data.", "无法读取扩展数据。").into()
}

fn file_error(_: impl std::fmt::Display) -> String {
    copy(
        "Could not write the extension export.",
        "无法写入扩展导出文件。",
    )
    .into()
}

fn too_large() -> String {
    copy(
        "Extension data is too large for a scoped export. Use encrypted backup instead.",
        "扩展数据超出单独导出限制，请改用加密备份。",
    )
    .into()
}

#[derive(Default)]
struct Budget {
    bytes: usize,
    rows: usize,
}

impl Budget {
    fn account(&mut self, body: &str) -> Result<(), String> {
        self.bytes = self.bytes.saturating_add(body.len());
        self.rows += 1;
        if self.bytes > MAX_BYTES || self.rows > MAX_ROWS {
            return Err(too_large());
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct ArchivedVersion {
    archived_at_ms: i64,
    manifest: navi_extensions::Manifest,
    package: Package,
}

#[derive(Serialize)]
struct Dismissal {
    key: String,
    at_ms: i64,
}

#[derive(Serialize)]
struct DataExport {
    format: &'static str,
    version: u32,
    manifest: navi_extensions::Manifest,
    package: Package,
    private_storage: Map<String, Value>,
    private_tables: Option<navi_extensions::PrivateDatabase>,
    event_records: Vec<StoredEvent>,
    owner_kinds: Vec<OwnerKind>,
    archived_versions: Vec<ArchivedVersion>,
    dismissed_suggestions: Vec<Dismissal>,
}

fn decode<T: DeserializeOwned>(body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(read_error)
}

fn scoped_data(
    c: &Connection,
    id: &str,
    package: Package,
    mut budget: Budget,
) -> Result<Vec<u8>, String> {
    let body: Option<String> = c
        .query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(read_error)?;
    let private_storage = match body {
        Some(body) => {
            budget.account(&body)?;
            decode(&body)?
        }
        None => Map::new(),
    };
    let body: Option<String> = c
        .query_row(
            "SELECT body FROM ext_private_data WHERE ext=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(read_error)?;
    let private_tables = match body {
        Some(body) => {
            budget.account(&body)?;
            let data: navi_extensions::PrivateDatabase = decode(&body)?;
            data.check().map_err(read_error)?;
            if package
                .manifest
                .private_data
                .as_ref()
                .is_none_or(|schema| !data.schema.definition_eq(schema))
            {
                return Err(read_error("private schema"));
            }
            Some(data)
        }
        None if package.manifest.private_data.is_some() => {
            return Err(read_error("private schema missing"));
        }
        None => None,
    };
    let mut event_records = Vec::new();
    let mut q = c
        .prepare("SELECT id,body FROM ext_events WHERE ext=?1 ORDER BY id")
        .map_err(read_error)?;
    let mut rows = q.query([id]).map_err(read_error)?;
    while let Some(row) = rows.next().map_err(read_error)? {
        let row_id: String = row.get(0).map_err(read_error)?;
        let body: String = row.get(1).map_err(read_error)?;
        budget.account(&body)?;
        let event: StoredEvent = decode(&body)?;
        event.check().map_err(read_error)?;
        if event.extension_id != id || event.id != row_id {
            return Err(read_error("event identity"));
        }
        event_records.push(event);
    }
    let mut owner_kinds = Vec::new();
    let mut q = c
        .prepare("SELECT id,body FROM ext_event_kinds WHERE ext=?1 ORDER BY id")
        .map_err(read_error)?;
    let mut rows = q.query([id]).map_err(read_error)?;
    while let Some(row) = rows.next().map_err(read_error)? {
        let row_id: String = row.get(0).map_err(read_error)?;
        let body: String = row.get(1).map_err(read_error)?;
        budget.account(&body)?;
        let kind: OwnerKind = decode(&body)?;
        kind.check().map_err(read_error)?;
        if kind.kind.id != row_id {
            return Err(read_error("kind identity"));
        }
        owner_kinds.push(kind);
    }
    let mut archived_versions = Vec::new();
    let mut q = c.prepare("SELECT version,body,archived_at_ms FROM ext_versions WHERE ext=?1 ORDER BY archived_at_ms,version").map_err(read_error)?;
    let mut rows = q.query([id]).map_err(read_error)?;
    while let Some(row) = rows.next().map_err(read_error)? {
        let version: String = row.get(0).map_err(read_error)?;
        let body: String = row.get(1).map_err(read_error)?;
        let archived_at_ms: i64 = row.get(2).map_err(read_error)?;
        budget.account(&body)?;
        let package =
            Package::parse_revision(body.as_bytes(), id, Some(&version)).map_err(read_error)?;
        if archived_at_ms < 0 {
            return Err(read_error("archive identity"));
        }
        archived_versions.push(ArchivedVersion {
            archived_at_ms,
            manifest: package.manifest.clone(),
            package,
        });
    }
    let mut dismissed_suggestions = Vec::new();
    let mut q = c
        .prepare("SELECT key,at FROM ext_dismissals WHERE ext=?1 ORDER BY key")
        .map_err(read_error)?;
    let mut rows = q.query([id]).map_err(read_error)?;
    while let Some(row) = rows.next().map_err(read_error)? {
        let key: String = row.get(0).map_err(read_error)?;
        let at_ms: i64 = row.get(1).map_err(read_error)?;
        budget.account(&key)?;
        dismissed_suggestions.push(Dismissal { key, at_ms });
    }
    let bytes = serde_json::to_vec(&DataExport {
        format: "naviwealth-extension-data",
        version: 2,
        manifest: package.manifest.clone(),
        package,
        private_storage,
        private_tables,
        event_records,
        owner_kinds,
        archived_versions,
        dismissed_suggestions,
    })
    .map_err(read_error)?;
    if bytes.len() > MAX_BYTES {
        return Err(too_large());
    }
    Ok(bytes)
}

fn snapshot(id: &str, mode: ExportMode) -> Result<Vec<u8>, String> {
    db::with(|c| {
        let tx = c.unchecked_transaction().map_err(read_error)?;
        let body: String = tx
            .query_row(
                "SELECT body FROM ext_packages WHERE ext=?1 AND body IS NOT NULL",
                [id],
                |r| r.get(0),
            )
            .map_err(read_error)?;
        let package = Package::parse_revision(body.as_bytes(), id, None).map_err(read_error)?;
        let bytes = match mode {
            ExportMode::Package => package.bytes().to_vec(),
            ExportMode::Root => package.root().as_bytes().to_vec(),
            ExportMode::Data => {
                let mut budget = Budget::default();
                budget.account(&body)?;
                scoped_data(&tx, id, package, budget)?
            }
        };
        tx.commit().map_err(read_error)?;
        Ok(bytes)
    })
    .ok_or_else(|| read_error("database"))?
}

async fn export_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    {
        host_call("storage.exportCache", Value::Null)
            .await
            .map_err(file_error)?
            .as_str()
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or_else(|| file_error("cache directory"))
    }
    #[cfg(not(target_os = "android"))]
    {
        data_dir()
            .map(|path| path.join("extension-exports"))
            .ok_or_else(|| file_error("data directory"))
    }
}

fn is_export_name(name: &str) -> bool {
    let complete = name.strip_suffix(".partial").unwrap_or(name);
    let Some(stem) = complete.strip_prefix(PREFIX).and_then(|name| {
        name.strip_suffix(".nshpkg-data.json")
            .or_else(|| name.strip_suffix(".nshpkg"))
            .or_else(|| name.strip_suffix(".pub"))
    }) else {
        return false;
    };
    let mut parts = stem.rsplitn(3, '-');
    matches!((parts.next(),parts.next(),parts.next()),(Some(nonce),Some(ms),Some(id))
        if nonce.len()==16 && nonce.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && ms.parse::<u64>().is_ok() && valid_extension_id(id))
}

fn expire_exports(folder: &Path, now: SystemTime) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().is_some_and(is_export_name)
            && let Ok(metadata) = fs::symlink_metadata(entry.path())
            && metadata.is_file()
            && metadata
                .modified()
                .ok()
                .and_then(|modified| now.duration_since(modified).ok())
                .is_some_and(|age| age >= SHARE_RETENTION)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub(super) async fn sweep_exports() {
    if let Ok(folder) = export_dir().await {
        let _ = background(async move {
            expire_exports(&folder, SystemTime::now());
        })
        .await;
    }
}

fn private_file(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn stage(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let path = folder.join(name);
    let partial = folder.join(format!("{name}.partial"));
    let mut file = private_file(&partial)?;
    let result = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            drop(file);
            fs::rename(&partial, &path)
        });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.map(|()| path)
}

// Write a complete copy beside the destination before replacing it. A disk
// error cannot truncate an existing owner-selected file.
fn save_copy(source: &Path, target: &Path) -> std::io::Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| std::io::Error::other("Invalid destination"))?;
    let name = source
        .file_name()
        .ok_or_else(|| std::io::Error::other("Invalid handoff"))?;
    let partial = parent.join(format!("{}.saving", name.to_string_lossy()));
    let mut input = fs::File::open(source)?;
    let mut output = private_file(&partial)?;
    let result = std::io::copy(&mut input, &mut output)
        .and_then(|_| output.sync_all())
        .and_then(|()| {
            drop(output);
            fs::rename(&partial, target)
        });
    if result.is_err() {
        let _ = fs::remove_file(partial);
    }
    result
}

async fn deliver(path: &Path, name: &str) -> Result<Delivered, String> {
    if share::available().await {
        let outcome = share::show(
            ShareRequest::new()
                .title(name.to_owned())
                .file(path.to_owned()),
        )
        .await
        .map_err(file_error)?;
        if outcome.action == ShareAction::Dismissed {
            return Ok(Delivered::Dismissed);
        }
        let _ = fs::File::open(path).and_then(|file| file.set_modified(SystemTime::now()));
        return Ok(Delivered::Shared);
    }
    let target = pick_save_path(SaveDialog::new().file_name(name.to_owned()))
        .await
        .map_err(file_error)?;
    let Some(target) = target else {
        return Ok(Delivered::Dismissed);
    };
    // Keep user-saved copies outside the temporary handoff namespace.
    let source = path.to_owned();
    background(async move {
        let target_in_cache = source.parent().and_then(|p| fs::canonicalize(p).ok())
            == target.parent().and_then(|p| fs::canonicalize(p).ok())
            && target
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(is_export_name);
        if target_in_cache
            || fs::canonicalize(&target).ok().as_ref() == fs::canonicalize(&source).ok().as_ref()
        {
            return Err(std::io::Error::other(
                "Choose a destination outside the temporary export folder",
            ));
        }
        save_copy(&source, &target)
    })
    .await
    .map_err(file_error)?
    .map_err(file_error)?;
    Ok(Delivered::Saved)
}

/// A scoped read snapshot is taken before any handoff file is staged.
/// Caller obtains the owner's explicit clear-text consent for Data mode.
pub async fn export(id: &str, mode: ExportMode) -> Result<Delivered, String> {
    if !valid_extension_id(id) {
        return Err(read_error("extension identity"));
    }
    let bytes = snapshot(id, mode)?;
    let mut nonce = [0; 8];
    getrandom::fill(&mut nonce).map_err(file_error)?;
    let suffix = match mode {
        ExportMode::Package => "nshpkg",
        ExportMode::Root => "pub",
        ExportMode::Data => "nshpkg-data.json",
    };
    let name = format!(
        "{PREFIX}{id}-{}-{:016x}.{suffix}",
        clock::now_ms(),
        u64::from_le_bytes(nonce)
    );
    let folder = export_dir().await?;
    let stage_name = name.clone();
    let path = background(async move {
        expire_exports(&folder, SystemTime::now());
        stage(&folder, &stage_name, &bytes)
    })
    .await
    .map_err(file_error)?
    .map_err(file_error)?;
    let result = deliver(&path, &name).await;
    if !matches!(result, Ok(Delivered::Shared)) {
        let _ = fs::remove_file(path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_copy_replaces_only_after_complete_write() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("handoff.nshpkg");
        let target = folder.path().join("saved.nshpkg");
        fs::write(&source, "new export").unwrap();
        fs::write(&target, "previous export").unwrap();
        save_copy(&source, &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new export");
        let invalid = folder.path().join("directory");
        fs::create_dir(&invalid).unwrap();
        assert!(save_copy(&source, &invalid).is_err());
        assert!(invalid.is_dir());
        assert!(!folder.path().join("handoff.nshpkg.saving").exists());
    }

    #[test]
    fn sweep_only_expired_extension_handoffs() {
        let folder = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        let stale = "naviwealth-extension-export-my-ext-123-0123456789abcdef.nshpkg-data.json";
        let partial = format!("{stale}.partial");
        let recent = "naviwealth-extension-export-my-ext-456-0123456789abcdef.nshpkg";
        let unrelated = "my-personal-copy.nshpkg";
        for (name, age) in [
            (stale, SHARE_RETENTION),
            (&partial, SHARE_RETENTION),
            (recent, Duration::from_secs(1)),
            (unrelated, SHARE_RETENTION),
        ] {
            fs::File::create(folder.path().join(name))
                .unwrap()
                .set_modified(now - age)
                .unwrap();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let link = folder
                .path()
                .join("naviwealth-extension-export-test-1-0123456789abcdef.nshpkg");
            symlink(folder.path().join(unrelated), &link).unwrap();
            expire_exports(folder.path(), now);
            assert!(link.is_symlink());
        }
        #[cfg(not(unix))]
        expire_exports(folder.path(), now);
        assert!(!folder.path().join(stale).exists());
        assert!(!folder.path().join(partial).exists());
        assert!(folder.path().join(recent).exists());
        assert!(folder.path().join(unrelated).exists());
    }
}
