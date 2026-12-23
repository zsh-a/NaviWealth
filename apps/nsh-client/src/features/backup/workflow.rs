//! Manual files, WebDAV and local recovery share one encrypted snapshot and
//! one verified restore. WebDAV snapshots reference immutable encrypted images.

use super::{
    contents::{self, Contents},
    snapshot::{Snapshot, Staged},
};
use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};

use crate::{
    features::{
        backup::webdav::{DavError, Folder},
        finance::ledger as finance,
        health::{body_metrics, favorites, meals, wearable, weights},
        review::notes,
        settings::preferences,
    },
    infrastructure::{
        backup::{format as backup, format::BackupError},
        clock, database as db,
        diagnostics::Operation,
        photos, tasks,
    },
};

const KEY: &str = crate::infrastructure::kv_key!("backup");
/// Stage a new password in the inactive slot. The metadata write is the
/// only publication point, even if the process stops between writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Slot {
    A,
    B,
}

impl Slot {
    fn key(self) -> &'static str {
        match self {
            Self::A => crate::infrastructure::kv_key!("secret.webdav-password.a"),
            Self::B => crate::infrastructure::kv_key!("secret.webdav-password.b"),
        }
    }
}

const KEY_PASSPHRASE: &str = crate::infrastructure::kv_key!("secret.backup-passphrase");

/// Why a backup or restore did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    NotConfigured,
    RemoteOnly,
    Archived,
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
    InvalidSnapshot,
    /// A backup file needs a passphrase of at least 8 characters, typed or kept.
    NoPassphrase,
    PassphraseMismatch,
    ChangedSinceCheck,
    UnsafeCleanup,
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
        Failure::InvalidSnapshot | Failure::NotABackup | Failure::Older | Failure::Newer => {
            "backup.invalid_backup"
        }
        Failure::WrongPassphrase | Failure::NoPassphrase | Failure::PassphraseMismatch => {
            "backup.password"
        }
        Failure::ChangedSinceCheck | Failure::UnsafeCleanup => "backup.changed",
        Failure::RemoteOnly | Failure::Archived | Failure::NotConfigured | Failure::Unavailable => {
            "backup.unavailable"
        }
        Failure::Busy => "backup.busy",
    };
    diagnostic.finish_as("failed", reason);
}

impl From<DavError> for Failure {
    fn from(error: DavError) -> Self {
        match error {
            DavError::Storage => Failure::Storage,
            DavError::Network => Failure::Network,
            DavError::Unauthorized => Failure::Unauthorized,
            DavError::Status(status) => Failure::Server(status),
        }
    }
}

impl From<BackupError> for Failure {
    fn from(error: BackupError) -> Self {
        match error {
            BackupError::Storage => Failure::Storage,
            BackupError::PhotoRead => Failure::PhotoRead,
            BackupError::WrongPassphrase => Failure::WrongPassphrase,
            BackupError::Older => Failure::Older,
            BackupError::Newer => Failure::Newer,
            BackupError::ShortPassphrase => Failure::NotConfigured,
            BackupError::NotABackup | BackupError::Random => Failure::NotABackup,
        }
    }
}

/// The exclusive operation is independent of the last WebDAV result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Task {
    Backup,
    Export,
    Verify,
    Restore,
    Compact,
    Archive,
    Download,
    ManageCloud,
}

/// Last WebDAV outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Kept {
    full_backup_ms: Option<i64>,
    full_export_ms: Option<i64>,
    remote_coverage: Option<Coverage>,
    export_coverage: Option<Coverage>,
    folder: Folder,
    credential: Option<Slot>,
    last_backup_ms: Option<i64>,
    last_backup_day: Option<String>,
    vault: Option<[u8; 16]>,
    /// When a backup file was last handed to the share sheet or saved.
    #[serde(default)]
    last_export_ms: Option<i64>,
}

#[derive(Clone, Default, PartialEq)]
struct State {
    kept: Kept,
    passphrase: String,
    task: Option<Task>,
    status: Status,
    retry: tasks::RetryBackoff,
}

fn state() -> Signal<State> {
    global::<State>()
}

/// Reads the configuration; the root calls it once.
pub fn load() {
    let mut kept = match Storage::get_item(KEY)
        .map(|raw| serde_json::from_str::<Kept>(&raw))
        .transpose()
    {
        Ok(value) => {
            let kept = value.unwrap_or_default();
            for slot in [Slot::A, Slot::B] {
                if kept.credential != Some(slot) {
                    Storage::remove_item(slot.key());
                }
            }
            kept
        }
        Err(_) => Kept::default(),
    };
    if kept.remote_coverage == Some(Coverage::Complete) {
        kept.full_backup_ms = kept.last_backup_ms;
    }
    if kept.export_coverage == Some(Coverage::Complete) {
        kept.full_export_ms = kept.last_export_ms;
    }
    kept.folder.password = kept
        .credential
        .and_then(|slot| Storage::get_item(slot.key()))
        .unwrap_or_default();
    let passphrase = Storage::get_item(KEY_PASSPHRASE).unwrap_or_default();
    state().set(State {
        kept,
        passphrase,
        task: None,
        status: Status::Idle,
        retry: tasks::RetryBackoff::default(),
    });
}

fn persist(kept: &Kept) -> Result<(), Failure> {
    let json = serde_json::to_string(kept).map_err(|_| Failure::Storage)?;
    Storage::set_item(KEY, json).map_err(|_| Failure::Storage)
}

fn edit(change: impl FnOnce(&mut State)) -> Result<(), Failure> {
    let mut next = state().get_untracked();
    change(&mut next);
    persist(&next.kept)?;
    state().set(next);
    Ok(())
}

/// Whether backups can run (tracked).
pub fn configured() -> bool {
    state().with(|s| {
        s.kept.folder.is_complete() && s.passphrase.chars().count() >= backup::MIN_PASSPHRASE
    })
}

/// The folder as kept, with its password (untracked), for the form.
pub fn folder() -> Folder {
    let mut folder = state().with_untracked(|s| s.kept.folder.clone());
    if folder == Folder::default() {
        untracked(|| {
            preferences::with(|s| {
                folder.url.clone_from(&s.backup.url);
                folder.username.clone_from(&s.backup.username);
            })
        });
    }
    folder
}

/// Whether any WebDAV folder configuration is saved (tracked).
pub fn has_folder() -> bool {
    state().with(|s| s.kept.folder.is_complete())
}

/// Whether a passphrase is kept (tracked).
pub fn has_passphrase() -> bool {
    state().with(|s| s.passphrase.chars().count() >= backup::MIN_PASSPHRASE)
}

/// Last WebDAV outcome (tracked).
pub fn status() -> Status {
    state().with(|s| s.status)
}

/// When the last backup was put (tracked).
pub fn last_backup_ms() -> Option<i64> {
    state().with(|s| s.kept.last_backup_ms)
}

pub fn missing_photos() -> usize {
    match coverage(true) {
        Some(Coverage::Missing(n)) => n,
        _ => 0,
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Coverage {
    Complete,
    DataOnly,
    Missing(usize),
}
impl Coverage {
    fn new(photos: bool, missing: usize) -> Self {
        if !photos {
            Self::DataOnly
        } else if missing > 0 {
            Self::Missing(missing)
        } else {
            Self::Complete
        }
    }
}
pub fn coverage(remote: bool) -> Option<Coverage> {
    state().with(|s| {
        if remote {
            s.kept.remote_coverage
        } else {
            s.kept.export_coverage
        }
    })
}

pub(super) fn full_backup_ms() -> Option<i64> {
    state().with_untracked(|s| s.kept.full_backup_ms)
}

pub(crate) fn last_complete() -> Option<(i64, bool)> {
    state().with(|s| {
        let remote = s.kept.full_backup_ms;
        let file = s.kept.full_export_ms;
        remote.max(file).map(|at| (at, remote == Some(at)))
    })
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
    if untracked(busy) {
        return Err(Failure::Busy);
    }
    if phrase.chars().count() < backup::MIN_PASSPHRASE {
        return Err(Failure::NoPassphrase);
    }
    if phrase != confirmation {
        return Err(Failure::PassphraseMismatch);
    }
    if kept_passphrase().as_ref() != Some(&phrase) {
        if photos::has_archive().map_err(|_| Failure::Storage)? {
            return Err(Failure::Archived);
        }
        // Clearing the schedule first is safe even if writing the key fails:
        // at worst the next backup runs early with the previous key.
        edit(|s| {
            s.retry = tasks::RetryBackoff::default();
            s.kept.last_backup_day = None;
            s.kept.vault = None;
        })?;
        Storage::set_item(KEY_PASSPHRASE, phrase.clone()).map_err(|_| Failure::Storage)?;
        state().update(|s| s.passphrase = phrase);
    }
    Ok(())
}

impl preferences::BackupPlan {
    fn matches(&self, folder: &Folder) -> bool {
        self.url == folder.url && self.username == folder.username
    }

    fn bind(&mut self, folder: &Folder) {
        self.url.clone_from(&folder.url);
        self.username.clone_from(&folder.username);
    }
}

/// A saved password alone never authorizes scheduled uploads.
pub fn automatic_enabled() -> bool {
    configured()
        && preferences::with(|s| {
            !s.backup.paused && state().with(|local| s.backup.matches(&local.kept.folder))
        })
}

pub fn automatic_images() -> bool {
    preferences::with(|s| s.backup.images)
}

pub fn set_automatic_images(enabled: bool) -> Result<(), Failure> {
    if untracked(busy) {
        return Err(Failure::Busy);
    }
    edit(|s| s.kept.last_backup_day = None)?;
    preferences::edit(|s| s.backup.images = enabled).map_err(|_| Failure::Storage)
}

pub fn set_automatic(enabled: bool) -> Result<(), Failure> {
    if enabled {
        state().update(|s| s.retry = tasks::RetryBackoff::default());
    }
    preferences::edit(|s| {
        state().with_untracked(|local| s.backup.bind(&local.kept.folder));
        s.backup.paused = !enabled;
    })
    .map_err(|_| Failure::Storage)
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
pub(crate) fn exported(at_ms: i64, photos: bool, missing: usize) {
    if edit(|s| {
        s.kept.last_export_ms = Some(at_ms);
        s.kept.export_coverage = Some(Coverage::new(photos, missing));
        if s.kept.export_coverage == Some(Coverage::Complete) {
            s.kept.full_export_ms = Some(at_ms);
        }
    })
    .is_err()
    {
        log::warn!("backup: could not save export time");
    }
}

pub(crate) fn task() -> Option<Task> {
    state().with(|s| s.task)
}
pub(crate) fn busy() -> bool {
    task().is_some()
}

/// Run on the app owner. Never touch reactive state from a destructor:
/// the engine may already be gone when a task is dropped at shutdown.
pub(crate) async fn run<T>(
    task: Task,
    job: impl Future<Output = Result<T, Failure>>,
) -> Result<T, Failure> {
    if untracked(busy) {
        return Err(Failure::Busy);
    }
    state().update(|s| {
        s.task = Some(task);
        if task == Task::Backup {
            s.status = Status::Idle;
        }
    });
    let result = job.await;
    state().update(|s| s.task = None);
    result
}

/// Keeps the explicitly saved WebDAV credentials, independently of the key.
pub fn configure(folder: Folder) -> Result<(), Failure> {
    if !folder.is_complete() {
        return Err(Failure::NotConfigured);
    }
    replace_folder(folder)
}

pub fn clear_folder() -> Result<(), Failure> {
    replace_folder(Folder::default())
}

fn replace_folder(folder: Folder) -> Result<(), Failure> {
    if untracked(busy) {
        return Err(Failure::Busy);
    }
    let mut next = state().get_untracked();
    if next.kept.folder == folder && untracked(|| preferences::with(|s| s.backup.matches(&folder)))
    {
        return Ok(());
    }
    if next.kept.folder.url != folder.url || next.kept.folder.username != folder.username {
        if photos::has_archive().map_err(|_| Failure::Storage)? {
            return Err(Failure::Archived);
        }
        next.kept.vault = None;
    }
    let old = next.kept.credential;
    let staged = if folder.password.is_empty() {
        None
    } else {
        let slot = if old == Some(Slot::A) {
            Slot::B
        } else {
            Slot::A
        };
        Storage::set_item(slot.key(), &folder.password).map_err(|_| Failure::Storage)?;
        Some(slot)
    };
    next.kept.folder = folder;
    next.kept.credential = staged;
    next.kept.last_backup_day = None;
    next.kept.last_backup_ms = None;
    next.kept.full_backup_ms = None;
    next.kept.remote_coverage = None;
    next.retry = tasks::RetryBackoff::default();
    next.status = Status::Idle;
    // Only this device can authorize a destination. A restored address is a form
    // preset until the owner supplies its password here.
    let save = || {
        persist(&next.kept)?;
        let folder = &next.kept.folder;
        if preferences::edit(|s| {
            let plan = &mut s.backup;
            if plan.url.is_empty() && folder.is_complete() {
                plan.images = true;
            }
            plan.bind(folder);
        })
        .is_err()
        {
            state().with_untracked(|s| persist(&s.kept))?;
            return Err(Failure::Storage);
        }
        Ok(())
    };
    if let Err(error) = save() {
        if let Some(slot) = staged {
            Storage::remove_item(slot.key());
        }
        return Err(error);
    }
    state().set(next);
    if let Some(slot) = old {
        Storage::remove_item(slot.key());
    }
    Ok(())
}

fn begin() -> Result<(Folder, String), Failure> {
    let ready = untracked(configured);
    state().with_untracked(|s| {
        if s.task.is_some() {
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

pub(crate) fn archive_config() -> Option<(Folder, [u8; 16])> {
    state().with_untracked(|s| s.kept.vault.map(|id| (s.kept.folder.clone(), id)))
}

fn scope() -> Result<[u8; 16], Failure> {
    if let Some((_, salt)) = archive_config() {
        return Ok(salt);
    }
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(|_| Failure::Storage)?;
    edit(|s| s.kept.vault = Some(salt))?;
    Ok(salt)
}

fn automatic_due() -> bool {
    let today = clock::today().to_string();
    lifecycle() == nsh_core::platform::Lifecycle::Active
        && !reopen_required()
        && !untracked(busy)
        && untracked(automatic_enabled)
        && network().online()
        && state().with_untracked(|s| {
            s.retry.ready(clock::now_ms()) && s.kept.last_backup_day.as_deref() != Some(&today)
        })
}

/// Recheck after waiting: another task may have run or the day may have changed.
pub async fn backup_now(force: bool) -> Result<(), Failure> {
    let _permit = if force {
        None
    } else {
        if !automatic_due() {
            return Ok(());
        }
        let Some(permit) = tasks::automatic(tasks::AutomaticTask::Backup).await else {
            return Ok(());
        };
        if !automatic_due() {
            return Ok(());
        }
        Some(permit)
    };
    let today = clock::today().to_string();
    let (folder, passphrase) = begin()?;
    let diagnostic = Operation::start("backup", "backup.webdav");
    let result = run(Task::Backup, async {
        let salt = scope()?;
        let photos = force || untracked(automatic_images);
        let snapshot = Snapshot::capture(passphrase, photos, clock::now_ms()).await?;
        let dir = db::scratch_dir();
        let snapshot = blocking(move || snapshot.seal(&dir, Some((folder, salt))))
            .await
            .map_err(|_| Failure::Storage)??;
        edit(|s| {
            s.kept.last_backup_ms = Some(clock::now_ms());
            s.kept.last_backup_day = Some(today);
            s.kept.remote_coverage = Some(Coverage::new(photos, snapshot.missing));
            if s.kept.remote_coverage == Some(Coverage::Complete) {
                s.kept.full_backup_ms = s.kept.last_backup_ms;
            }
        })
    })
    .await;
    record_result(diagnostic, &result);
    finish(result)
}

/// The backups in the folder, newest first.
pub async fn list() -> Result<Vec<super::webdav::RemoteFile>, Failure> {
    let folder = folder();
    if !folder.is_complete() {
        return Err(Failure::NotConfigured);
    }
    Ok(folder.list().await?)
}

#[cfg(not(target_os = "android"))]
pub(crate) type LocalFile = nsh_core::picker::PickedFile;
#[cfg(target_os = "android")]
#[derive(Clone)]
pub(crate) struct LocalFile {
    pub name: String,
    pub path: std::sync::Arc<tempfile::TempPath>,
}

#[cfg(target_os = "android")]
impl PartialEq for LocalFile {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.path, &other.path)
    }
}

#[derive(Clone, PartialEq)]
pub(crate) enum Source {
    Remote(String),
    Safety(String),
    Local(LocalFile),
}

#[derive(Clone, Copy, PartialEq)]
pub struct Impact {
    pub backup: Contents,
    pub current: Contents,
    pub photos: usize,
    pub missing: usize,
}

#[derive(Clone, PartialEq)]
pub struct Preview {
    pub impact: Impact,
    bundle: Staged,
    revision: (u64, i64),
    passphrase: String,
}

pub(crate) async fn preview(source: Source, typed: String) -> Result<Preview, Failure> {
    let passphrase = restore_key(&typed)?;
    run(Task::Verify, open_preview(source, passphrase)).await
}

async fn open_preview(source: Source, passphrase: String) -> Result<Preview, Failure> {
    let mut bundle = Staged::open(source, passphrase.clone()).await?;
    // Capture the exact current revision and inventory before exercising the
    // replacement on a disposable copy.
    let revision = revision()?;
    let names = bundle
        .photos
        .iter()
        .map(|(name, _)| (name.clone(), name.clone()))
        .collect();
    let mut rehearsal = db::inspect(bundle.database, names, contents::of)
        .await
        .map_err(restore_failure)?;
    check_revision(revision)?;
    bundle.database = rehearsal.file;
    rehearsal.after.settings = rehearsal.settings;
    if !rehearsal.settings {
        rehearsal.after.models = 0;
    }
    Ok(Preview {
        impact: Impact {
            current: rehearsal.before,
            backup: rehearsal.after,
            missing: rehearsal.missing,
            photos: bundle.photos.len(),
        },
        bundle,
        revision,
        passphrase,
    })
}

// Count all writes on the owner connection and commits by other connections.
// This also catches same-count edits between acknowledgement and replacement.
pub(crate) fn revision() -> Result<(u64, i64), Failure> {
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
pub async fn restore_previewed(preview: Preview, restore_settings: bool) -> Result<usize, Failure> {
    let diagnostic = Operation::start("backup", "backup.restore");
    let result = run(Task::Restore, async {
        check_revision(preview.revision)?;
        let key = kept_passphrase().unwrap_or_else(|| preview.passphrase.clone());
        let safety = crate::features::backup::backup_file::safety_copy(key).await?;
        check_revision(preview.revision)?;
        apply(preview.bundle, preview.revision, safety, restore_settings).await
    })
    .await;
    record_result(diagnostic, &result);
    result
}

#[derive(Clone, Default)]
struct ReopenRequired(bool);

pub(crate) fn reopen_required() -> bool {
    global::<ReopenRequired>().with(|state| state.0)
}

/// Puts an opened backup in place: its photos are prepared, the records
/// replaced in one transaction, then every in-memory view reloads. A
/// failure before the replacement leaves the device as it was.
async fn apply(
    bundle: Staged,
    expected: (u64, i64),
    safety: super::backup_file::SafetyCopy,
    restore_settings: bool,
) -> Result<usize, Failure> {
    let photos = photos::prepare_restore(bundle.photos)
        .await
        .map_err(|_| Failure::Storage)?;
    check_revision(expected)?;
    let policy = if !restore_settings {
        db::RestoreSettings::Keep
    } else if untracked(has_folder) {
        db::RestoreSettings::ImportExceptWebDav
    } else {
        db::RestoreSettings::Import
    };
    let prepared = db::prepare_replace(bundle.database, photos.restored().clone(), policy)
        .await
        .map_err(restore_failure)?;
    check_revision(expected)?;
    crate::features::assistant::stop_for_restore();
    let committed = db::replace_prepared(prepared).map_err(restore_failure)?;
    // No errors below this line may discard photos, report a rejected restore
    // or invite the owner to replace the same data a second time.
    photos.commit();
    let missing = safety.commit();
    batch(|| {
        crate::features::import::statement_import::automatic::reset_after_restore();
        crate::extension_host::suspend_for_restore();
        crate::extension_host::capabilities::integrations::clear_after_restore();
        crate::features::health::measurements::clear_live();
        if committed == navi_storage::Replacement::Reopen || reload_restored().is_err() {
            log::error!("backup: restore committed; reopen required");
            global::<ReopenRequired>().set(ReopenRequired(true));
        }
    });
    Ok(missing)
}

fn reload_restored() -> Result<(), String> {
    preferences::load()?;
    crate::features::capture::workflow::load()?;
    crate::features::assistant::load()?;
    meals::load()?;
    favorites::load()?;
    notes::load()?;
    weights::load()?;
    body_metrics::load()?;
    wearable::load()?;
    finance::load()?;
    crate::features::import::statement_import::load()?;
    crate::features::finance::catalog::load()?;
    crate::extension_host::resume_after_restore()?;
    crate::features::finance::history::clear_attempts();
    crate::features::finance::valuation::invalidate();
    if edit(|s| s.kept.last_backup_day = Some(clock::today().to_string())).is_err() {
        log::warn!("backup: could not save next backup date");
    }
    Ok(())
}

fn restore_failure(error: db::RestoreError) -> Failure {
    match error {
        db::RestoreError::Newer => Failure::Newer,
        db::RestoreError::Unreadable => Failure::NotABackup,
        db::RestoreError::Storage => Failure::Storage,
    }
}
