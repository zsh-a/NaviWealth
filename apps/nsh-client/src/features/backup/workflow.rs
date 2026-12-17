//! Manual files, WebDAV and local recovery share one encrypted snapshot and
//! one verified restore. Daily uploads deliberately omit photo files.

use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};

use crate::{
    features::{
        backup::webdav::{DavError, Folder},
        finance::ledger as finance,
        health::{body_metrics, favorites, meals, wearable, weights},
        review::notes,
    },
    infrastructure::{
        backup::{bundle::Bundle, format as backup, format::BackupError},
        clock, database as db,
        diagnostics::Operation,
        photos, tasks,
    },
};

const KEY: &str = crate::infrastructure::kv_key!("backup");
const KEY_PASSWORD: &str = crate::infrastructure::kv_key!("secret.webdav-password");
const KEY_PASSPHRASE: &str = crate::infrastructure::kv_key!("secret.backup-passphrase");

/// Why a backup or restore did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    NotConfigured,
    Network,
    Unauthorized,
    Server(u16),
    WrongPassphrase,
    Busy,
    NotABackup,
    Older,
    Newer,
    Storage,
    PhotoRead,
    /// A backup file needs a passphrase of at least 8 characters, typed or kept.
    NoPassphrase,
    PassphraseMismatch,
    ChangedSinceCheck,
    /// The device offers neither a share sheet nor a save dialog.
    Unavailable,
}

pub(crate) fn record_result<T>(diagnostic: Operation, result: &Result<T, Failure>) {
    let Err(failure) = result else {
        diagnostic.finish("success");
        return;
    };
    let reason = match failure {
        Failure::Network => "backup.network",
        Failure::Unauthorized => "backup.authentication",
        Failure::Server(_) => "backup.server",
        Failure::Storage | Failure::PhotoRead => "backup.storage",
        Failure::NotABackup | Failure::Older | Failure::Newer => "backup.invalid_backup",
        Failure::WrongPassphrase | Failure::NoPassphrase | Failure::PassphraseMismatch => {
            "backup.password"
        }
        Failure::ChangedSinceCheck => "backup.changed",
        Failure::NotConfigured | Failure::Unavailable => "backup.unavailable",
        Failure::Busy => "backup.busy",
    };
    diagnostic.finish_as("failed", reason);
}

impl From<DavError> for Failure {
    fn from(error: DavError) -> Self {
        match error {
            DavError::Network => Failure::Network,
            DavError::Unauthorized => Failure::Unauthorized,
            DavError::Status(status) => Failure::Server(status),
        }
    }
}

impl From<BackupError> for Failure {
    fn from(error: BackupError) -> Self {
        match error {
            BackupError::WrongPassphrase => Failure::WrongPassphrase,
            BackupError::Older => Failure::Older,
            BackupError::Newer => Failure::Newer,
            BackupError::ShortPassphrase => Failure::NotConfigured,
            BackupError::NotABackup | BackupError::Random => Failure::NotABackup,
        }
    }
}

/// What the backup is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Running,
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Kept {
    folder: Folder,
    last_backup_ms: Option<i64>,
    missing_photos: Option<usize>,
    last_backup_day: Option<String>,
    #[serde(default)]
    automatic_paused: bool,
    /// When a backup file was last handed to the share sheet or saved.
    #[serde(default)]
    last_export_ms: Option<i64>,
}

#[derive(Clone, Default, PartialEq)]
struct State {
    kept: Kept,
    passphrase: String,
    status: Status,
    retry: tasks::RetryBackoff,
}

fn state() -> Signal<State> {
    global::<State>()
}

/// Reads the configuration; the root calls it once.
pub fn load() {
    let mut kept: Kept = Storage::get_item(KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    kept.folder.password = Storage::get_item(KEY_PASSWORD).unwrap_or_default();
    let passphrase = Storage::get_item(KEY_PASSPHRASE).unwrap_or_default();
    state().set(State {
        kept,
        passphrase,
        status: Status::Idle,
        retry: tasks::RetryBackoff::default(),
    });
}

fn persist(kept: &Kept) {
    if let Ok(json) = serde_json::to_string(kept) {
        let _ = Storage::set_item(KEY, json);
    }
}

/// Whether backups can run (tracked).
pub fn configured() -> bool {
    state().with(|s| {
        s.kept.folder.is_complete() && s.passphrase.chars().count() >= backup::MIN_PASSPHRASE
    })
}

/// The folder as kept, with its password (untracked), for the form.
pub fn folder() -> Folder {
    state().with_untracked(|s| s.kept.folder.clone())
}

/// Whether any WebDAV folder configuration is saved (tracked).
pub fn has_folder() -> bool {
    state().with(|s| s.kept.folder.is_complete())
}

/// Whether a passphrase is kept (tracked).
pub fn has_passphrase() -> bool {
    state().with(|s| s.passphrase.chars().count() >= backup::MIN_PASSPHRASE)
}

/// What the backup is doing (tracked).
pub fn status() -> Status {
    state().with(|s| s.status)
}

/// When the last backup was put (tracked).
pub fn last_backup_ms() -> Option<i64> {
    state().with(|s| s.kept.last_backup_ms)
}

pub fn missing_photos() -> usize {
    state().with(|s| s.kept.missing_photos.unwrap_or_default())
}

/// When a backup file was last exported (tracked).
pub fn last_export_ms() -> Option<i64> {
    state().with(|s| s.kept.last_export_ms)
}

/// The kept passphrase, when it is long enough to seal (untracked).
pub(crate) fn kept_passphrase() -> Option<String> {
    state().with_untracked(|s| {
        (s.passphrase.chars().count() >= backup::MIN_PASSPHRASE).then(|| s.passphrase.clone())
    })
}

/// Only an explicit confirmed preference Save changes the encryption key.
pub fn save_passphrase(phrase: String, confirmation: &str) -> Result<(), Failure> {
    if status() == Status::Running {
        return Err(Failure::Busy);
    }
    if phrase.chars().count() < backup::MIN_PASSPHRASE {
        return Err(Failure::NoPassphrase);
    }
    if phrase != confirmation {
        return Err(Failure::PassphraseMismatch);
    }
    Storage::set_item(KEY_PASSPHRASE, phrase.clone()).map_err(|_| Failure::Storage)?;
    state().update(|s| {
        if s.passphrase != phrase {
            s.passphrase = phrase;
            s.retry = tasks::RetryBackoff::default();
            // The next automatic backup uses the new key; previous files stay unchanged.
            s.kept.last_backup_day = None;
            persist(&s.kept);
        }
    });
    Ok(())
}

/// Automatic work can be paused independently of manual backup and restore.
pub fn automatic_enabled() -> bool {
    configured() && state().with(|s| !s.kept.automatic_paused)
}

pub fn set_automatic(enabled: bool) {
    state().update(|s| {
        if enabled && s.kept.automatic_paused {
            s.retry = tasks::RetryBackoff::default();
        }
        s.kept.automatic_paused = !enabled;
        persist(&s.kept);
    });
}

/// A restore can use the current key or the key specific to an older backup.
/// This is never a settings write.
pub(crate) fn restore_key(typed: &str) -> Result<String, Failure> {
    if typed.is_empty() {
        return kept_passphrase().ok_or(Failure::NoPassphrase);
    }
    if typed.chars().count() < backup::MIN_PASSPHRASE {
        return Err(Failure::NoPassphrase);
    }
    Ok(typed.to_owned())
}

/// Notes that a backup file left the app.
pub(crate) fn exported(at_ms: i64) {
    state().update(|s| {
        s.kept.last_export_ms = Some(at_ms);
        persist(&s.kept);
    });
}

/// Marks a backup file operation as running, so WebDAV work waits for it;
/// the status it replaced comes back from [`release`]. `None` when busy.
pub(crate) fn claim() -> Option<Status> {
    let previous = state().with_untracked(|s| s.status);
    if previous == Status::Running {
        return None;
    }
    state().update(|s| s.status = Status::Running);
    Some(previous)
}

/// Ends a file operation: the WebDAV status it replaced stands again.
pub(crate) fn release(previous: Status) {
    state().update(|s| s.status = previous);
}

/// Keeps the explicitly saved WebDAV credentials, independently of the key.
pub fn configure(folder: Folder) -> Result<(), Failure> {
    if status() == Status::Running {
        return Err(Failure::Busy);
    }
    if !folder.is_complete() {
        return Err(Failure::NotConfigured);
    }
    let mut next = state().get_untracked();
    let old_password = next.kept.folder.password.clone();
    if next.kept.folder != folder {
        next.kept.last_backup_day = None;
        next.kept.last_backup_ms = None;
        next.kept.missing_photos = None;
        next.retry = tasks::RetryBackoff::default();
    }
    next.kept.folder = folder;
    next.status = Status::Idle;
    let json = serde_json::to_string(&next.kept).map_err(|_| Failure::Storage)?;
    Storage::set_item(KEY_PASSWORD, next.kept.folder.password.clone())
        .map_err(|_| Failure::Storage)?;
    if Storage::set_item(KEY, json).is_err() {
        if old_password.is_empty() {
            Storage::remove_item(KEY_PASSWORD);
        } else {
            let _ = Storage::set_item(KEY_PASSWORD, old_password);
        }
        return Err(Failure::Storage);
    }
    state().set(next);
    Ok(())
}

/// Removes the saved WebDAV folder and password while preserving the local
/// backup passphrase for manual file exports.
pub fn clear_folder() {
    if status() == Status::Running {
        return;
    }
    Storage::remove_item(KEY_PASSWORD);
    state().update(|s| {
        s.kept.folder = Folder::default();
        s.kept.last_backup_day = None;
        s.kept.last_backup_ms = None;
        s.kept.missing_photos = None;
        s.retry = tasks::RetryBackoff::default();
        s.status = Status::Idle;
        persist(&s.kept);
    });
}

fn begin() -> Result<(Folder, String), Failure> {
    let ready = untracked(configured);
    state().with_untracked(|s| {
        if s.status == Status::Running {
            Err(Failure::Busy)
        } else if !ready {
            Err(Failure::NotConfigured)
        } else {
            Ok((s.kept.folder.clone(), s.passphrase.clone()))
        }
    })
}

fn finish(result: Result<(), Failure>) -> Result<(), Failure> {
    state().update(|s| {
        s.status = match result {
            Ok(()) => {
                s.retry = tasks::RetryBackoff::default();
                Status::Idle
            }
            Err(failure) => {
                s.retry.failed(clock::now_ms());
                Status::Failed(failure)
            }
        }
    });
    result
}

pub(crate) struct SealedSnapshot {
    pub name: String,
    pub bytes: Vec<u8>,
    pub missing: usize,
}

pub(crate) async fn seal_snapshot(
    passphrase: String,
    include_photos: bool,
    now: i64,
) -> Result<SealedSnapshot, Failure> {
    let (database, names) = db::export_snapshot(include_photos)
        .await
        .map_err(|_| Failure::Storage)?;
    let expected = names.len();
    let photos = if names.is_empty() {
        Vec::new()
    } else {
        photos::read_for_backup(names)
            .await
            .map_err(|_| Failure::PhotoRead)?
    };
    let missing = expected - photos.len();
    let name = backup::file_name(&clock::day_of(now).to_string(), now, !photos.is_empty());
    background(async move {
        let bytes = backup::seal(&Bundle { database, photos }, &passphrase, db::SCHEMA, now)?;
        Ok(SealedSnapshot {
            name,
            bytes,
            missing,
        })
    })
    .await
    .map_err(|_| Failure::Storage)?
}

/// Backs up when configured: always when `force`, else once a day.
pub async fn backup_now(force: bool) -> Result<(), Failure> {
    if !force
        && (!untracked(automatic_enabled)
            || !network().online()
            || !state().with_untracked(|s| s.retry.ready(clock::now_ms())))
    {
        return Ok(());
    }
    let today = clock::today().to_string();
    let due = force
        || state().with_untracked(|s| s.kept.last_backup_day.as_deref() != Some(today.as_str()));
    if !due {
        return Ok(());
    }
    let _permit = if force {
        None
    } else {
        let Some(permit) = tasks::automatic(tasks::AutomaticTask::Backup).await else {
            return Ok(());
        };
        if lifecycle() != nsh_core::platform::Lifecycle::Active
            || !untracked(automatic_enabled)
            || !network().online()
            || !state().with_untracked(|s| s.retry.ready(clock::now_ms()))
        {
            return Ok(());
        }
        Some(permit)
    };
    let today = clock::today().to_string();
    if !force
        && state().with_untracked(|s| s.kept.last_backup_day.as_deref() == Some(today.as_str()))
    {
        return Ok(());
    }
    let (folder, passphrase) = begin()?;
    let diagnostic = Operation::start("backup", "backup.webdav");
    state().update(|s| s.status = Status::Running);
    let result = async {
        let snapshot = seal_snapshot(passphrase, force, clock::now_ms()).await?;
        folder.put(&snapshot.name, snapshot.bytes).await?;
        state().update(|s| {
            s.kept.last_backup_ms = Some(clock::now_ms());
            s.kept.last_backup_day = Some(today.clone());
            s.kept.missing_photos = Some(snapshot.missing);
            persist(&s.kept);
        });
        Ok(())
    }
    .await;
    record_result(diagnostic, &result);
    finish(result)
}

/// The backups in the folder, newest first.
pub async fn list() -> Result<Vec<String>, Failure> {
    let folder = folder();
    if !folder.is_complete() {
        return Err(Failure::NotConfigured);
    }
    Ok(folder.list().await?)
}

/// A backup fetched, opened and checked without touching the device: what it holds against
/// what the device holds now. Restoring it takes a safety copy first.
#[derive(Clone)]
pub struct Preview {
    pub backup: db::Contents,
    pub current: db::Contents,
    pub photos: usize,
    pub missing: usize,
    bundle: std::rc::Rc<Bundle>,
    revision: (u64, i64),
    /// The passphrase that opened it; safety copy uses the current key if saved.
    passphrase: String,
}

impl PartialEq for Preview {
    /// Two previews are the same check of the same backup.
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.bundle, &other.bundle)
    }
}

/// Stage one of a restore: fetch `name`, open it with the kept passphrase and dry-run its
/// database. A wrong passphrase or a malformed backup fails here with nothing changed.
pub async fn preview(name: String, typed: String) -> Result<Preview, Failure> {
    let folder = folder();
    if !folder.is_complete() {
        return Err(Failure::NotConfigured);
    }
    let passphrase = restore_key(&typed)?;
    let previous = claim().ok_or(Failure::Busy)?;
    let result = async {
        let file = folder.get(&name).await?;
        open_preview(file, passphrase).await
    }
    .await;
    release(previous);
    result
}

/// Opens `file` with `passphrase` off the main thread and dry-runs its database.
pub(crate) async fn open_preview(file: Vec<u8>, passphrase: String) -> Result<Preview, Failure> {
    let key = passphrase.clone();
    let (_, bundle) = background(async move { backup::open(&file, &key) })
        .await
        .map_err(|_| Failure::Storage)??;
    // Capture the exact current revision and inventory before exercising the
    // replacement on a disposable copy.
    let revision = revision()?;
    let names = bundle
        .photos
        .iter()
        .map(|(name, _)| (name.clone(), name.clone()))
        .collect();
    let (database, current, backup, missing) = db::inspect(bundle.database, names)
        .await
        .map_err(restore_failure)?;
    check_revision(revision)?;
    Ok(Preview {
        backup,
        current,
        missing,
        photos: bundle.photos.len(),
        bundle: std::rc::Rc::new(Bundle {
            database,
            photos: bundle.photos,
        }),
        revision,
        passphrase,
    })
}

// Count all writes on the owner connection and commits by other connections.
// This also catches same-count edits between acknowledgement and replacement.
fn revision() -> Result<(u64, i64), Failure> {
    db::with(|c| {
        let external = c
            .pragma_query_value(None, "data_version", |row| row.get::<_, i64>(0))
            .map_err(|_| Failure::Storage)?;
        Ok((c.total_changes(), external))
    })
    .ok_or(Failure::Storage)?
}

fn check_revision(expected: (u64, i64)) -> Result<(), Failure> {
    if revision()? != expected {
        Err(Failure::ChangedSinceCheck)
    } else {
        Ok(())
    }
}

/// Returns the number of unavailable originals in the recovery copy.
pub async fn restore_previewed(preview: Preview) -> Result<usize, Failure> {
    let previous = claim().ok_or(Failure::Busy)?;
    let diagnostic = Operation::start("backup", "backup.restore");
    let result = async {
        check_revision(preview.revision)?;
        let key = kept_passphrase().unwrap_or_else(|| preview.passphrase.clone());
        let safety = crate::features::backup::backup_file::safety_copy(key).await?;
        check_revision(preview.revision)?;
        let bundle = std::rc::Rc::try_unwrap(preview.bundle).unwrap_or_else(|rc| (*rc).clone());
        apply(bundle, preview.revision, safety).await
    }
    .await;
    release(previous);
    record_result(diagnostic, &result);
    result
}

/// Puts an opened backup in place: its photos are prepared, the records
/// replaced in one transaction, then every in-memory view reloads. A
/// failure before the replacement leaves the device as it was.
async fn apply(
    bundle: Bundle,
    expected: (u64, i64),
    safety: super::backup_file::SafetyCopy,
) -> Result<usize, Failure> {
    let photos = photos::prepare_restore(bundle.photos)
        .await
        .map_err(|_| Failure::Storage)?;
    check_revision(expected)?;
    let prepared = db::prepare_replace(bundle.database, photos.restored().clone())
        .await
        .map_err(restore_failure)?;
    check_revision(expected)?;
    crate::features::assistant::stop_for_restore();
    db::replace_prepared(prepared).map_err(restore_failure)?;
    let missing = safety.commit();
    crate::features::import::statement_import::automatic::reset_after_restore();
    crate::extension_host::suspend_for_restore();
    photos.commit();
    crate::features::capture::workflow::load().map_err(|_| Failure::Storage)?;
    crate::features::assistant::load().map_err(|_| Failure::Storage)?;
    meals::load().map_err(|_| Failure::Storage)?;
    favorites::load().map_err(|_| Failure::Storage)?;
    notes::load();
    weights::load();
    body_metrics::load();
    wearable::load();
    crate::extension_host::capabilities::integrations::clear_after_restore();
    crate::features::health::measurements::clear_live();
    finance::load().map_err(|_| Failure::Storage)?;
    crate::features::import::statement_import::load().map_err(|_| Failure::Storage)?;
    crate::features::finance::catalog::load().map_err(|_| Failure::Storage)?;
    crate::features::finance::market::load().map_err(|_| Failure::Storage)?;
    crate::extension_host::reload();
    crate::features::finance::history::clear_attempts();
    crate::features::finance::valuation::invalidate();
    state().update(|s| {
        s.kept.last_backup_day = Some(clock::today().to_string());
        persist(&s.kept);
    });
    Ok(missing)
}

fn restore_failure(error: db::RestoreError) -> Failure {
    match error {
        db::RestoreError::Newer => Failure::Newer,
        db::RestoreError::Unreadable => Failure::NotABackup,
        db::RestoreError::Storage => Failure::Storage,
    }
}
