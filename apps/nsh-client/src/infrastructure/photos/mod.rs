//! Local meal and capture images. Re-encoding strips source metadata.
//! Capture keeps a text-preserving PNG or JPEG for subsequent recognition turns.
//! Images stay in the app directory unless explicitly sent or exported.

use std::{
    collections::{HashMap, HashSet},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

use base64::Engine;
use nsh_core::prelude::*;
#[cfg(unix)]
use sha2::{Digest, Sha256};

mod codec;
mod library;
pub(crate) use codec::{MAX_PHOTO_BYTES, reduced};
pub(crate) use library::{Asset, Library, archived, inventory};
pub(crate) use media::{cache_size, clear_cache, invalidate_names};
mod media;
pub use media::{MediaSize, resource};

// Startup cleanup and restore preparation coordinate with foreground writes.
#[derive(Clone, Default)]
struct PhotoFiles(Arc<Mutex<bool>>);

impl PartialEq for PhotoFiles {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PhotoFiles {
    /// The flag records whether a restore has invalidated the startup inventory.
    fn lock(&self) -> io::Result<MutexGuard<'_, bool>> {
        self.0
            .lock()
            .map_err(|_| io::Error::other("photo storage lock failed"))
    }
}

fn files() -> PhotoFiles {
    global::<PhotoFiles>().get_untracked()
}

fn write_new_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

fn replace_file(path: &Path, write: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().expect("a photo path names a file"));
    name.push(".part");
    let partial = path.with_file_name(name);
    let _ = std::fs::remove_file(&partial);
    let result = write(&partial).and_then(|()| std::fs::rename(&partial, path));
    if result.is_err() {
        let _ = std::fs::remove_file(partial);
    }
    result
}

#[cfg(unix)]
const BLOBS: &str = ".blobs";

/// Android allows private relative symlinks but restricts hard links. Store the
/// backing image once and keep each logical name as a link within this folder.
#[cfg(unix)]
fn write_photo(path: &Path, bytes: &[u8], replace: bool) -> io::Result<()> {
    use std::os::unix::fs::symlink;

    if !replace && std::fs::symlink_metadata(path).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let dir = path.parent().expect("a kept photo belongs to a folder");
    let hash = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(bytes));
    let target = Path::new(BLOBS).join(hash);
    let blob = dir.join(&target);
    match std::fs::read(&blob) {
        Ok(stored) if stored == bytes => {}
        Ok(_) => return Err(io::Error::other("photo blob has unexpected contents")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            std::fs::create_dir_all(dir.join(BLOBS))?;
            replace_file(&blob, |partial| write_new_file(partial, bytes))?;
        }
        Err(error) => return Err(error),
    }
    if replace {
        replace_file(path, |partial| symlink(&target, partial))
    } else {
        symlink(target, path)
    }
}

#[cfg(not(unix))]
fn write_photo(path: &Path, bytes: &[u8], replace: bool) -> io::Result<()> {
    if replace {
        replace_file(path, |partial| write_new_file(partial, bytes))
    } else {
        write_new_file(path, bytes)
    }
}

const DETAIL_KEY: &str = crate::infrastructure::kv_key!("photo-detail");

#[derive(Default, Clone, PartialEq)]
struct Detail(bool);

pub(crate) fn load() {
    global::<Detail>().set(Detail(
        nsh_core::storage::Storage::get_item(DETAIL_KEY).as_deref() == Some("true"),
    ));
}

pub(crate) fn detailed() -> bool {
    global::<Detail>().with(|v| v.0)
}

pub(crate) fn set_detailed(enabled: bool) -> Result<(), String> {
    nsh_core::storage::Storage::set_item(DETAIL_KEY, enabled.to_string())
        .map_err(|e| e.to_string())?;
    global::<Detail>().set(Detail(enabled));
    Ok(())
}

pub(crate) struct Capture(Vec<u8>);

impl Capture {
    pub fn save(self, stem: &str) -> Result<String, String> {
        let extension = if self.0.starts_with(b"\x89PNG") {
            "png"
        } else {
            "jpg"
        };
        let name = format!("{stem}.{extension}");
        keep(&name, &self.0)?;
        Ok(name)
    }
}

pub(crate) async fn capture(bytes: Vec<u8>) -> Option<Capture> {
    let detail = untracked(detailed);
    blocking(move || prepare_capture(&bytes, detail).map(Capture))
        .await
        .ok()
        .flatten()
}

pub fn prepare_capture(bytes: &[u8], detailed: bool) -> Option<Vec<u8>> {
    codec::capture(bytes, detailed).ok()
}

pub fn compact(bytes: &[u8]) -> Option<Vec<u8>> {
    codec::compact(bytes).ok()
}

pub(crate) fn folder() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("photos-v1"))
}

fn path_of(name: &str) -> Option<PathBuf> {
    // Names are the app's own (`<meal id>.jpg`); refuse anything else.
    if crate::infrastructure::backup::bundle::is_photo_name(name) {
        folder().map(|dir| dir.join(name))
    } else {
        None
    }
}

/// Keeps `image` as `name` and shows it at once. A small write, done in
/// place so it is never cut short by the page that asked for it closing.
pub fn keep(name: &str, image: &[u8]) -> Result<(), String> {
    if !crate::infrastructure::backup::bundle::is_photo_name(name) {
        return Err("invalid photo name".into());
    }
    let path = path_of(name);
    if let Some(path) = &path {
        let written = path
            .parent()
            .map(std::fs::create_dir_all)
            .transpose()
            .and_then(|_| {
                let files = files();
                let _guard = files.lock()?;
                write_photo(path, image, true)
            });
        if let Err(error) = written {
            log::error!("photos: could not keep {name}: {error}");
            return Err(error.to_string());
        }
    }
    media::publish_stored(name, path.is_none().then(|| Arc::from(image)));
    Ok(())
}

/// The kept photo `name`'s bytes (a small file, read in place), to send
/// again.
pub fn bytes(name: &str) -> Option<Vec<u8>> {
    if !crate::infrastructure::backup::bundle::is_photo_name(name) {
        return None;
    }
    match path_of(name) {
        Some(path) => std::fs::read(path).ok(),
        None => media::memory_original(name).map(|bytes| bytes.to_vec()),
    }
}

/// A failed read of a preview link must never turn it into an original.
pub(crate) fn backing(path: &Path) -> io::Result<PathBuf> {
    if path.symlink_metadata()?.is_symlink() {
        std::fs::read_link(path)
    } else {
        Ok(PathBuf::from(
            path.file_name().ok_or(io::ErrorKind::InvalidInput)?,
        ))
    }
}

/// Android's backing object name is already the content digest. Reuse it
/// for remote lookups; a new upload is always checked against actual bytes.
pub(crate) fn stored_digest(link: &Path) -> Option<[u8; 32]> {
    if link.parent()? != Path::new(".blobs") {
        return None;
    }
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(link.file_name()?.to_str()?)
        .ok()?
        .try_into()
        .ok()
}

pub(crate) fn archive_id(link: &Path) -> Option<String> {
    if link.parent()? != Path::new(".archive") {
        return None;
    }
    Some(link.file_name()?.to_str()?.to_owned())
}

pub(crate) fn has_archive() -> io::Result<bool> {
    let Some(dir) = folder() else {
        return Ok(false);
    };
    if !dir.try_exists()? {
        return Ok(false);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink()
            && archive_id(&std::fs::read_link(entry.path())?).is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// New photo files prepared before the database commits. Existing files are
/// never overwritten: collisions receive fresh names in the restored rows.
/// Dropping an uncommitted preparation removes only files it created.
pub struct RestoredPhotos {
    restored: HashMap<String, String>,
    names: Vec<String>,
    created: Vec<PathBuf>,
    dir: Option<PathBuf>,
    files: PhotoFiles,
    committed: bool,
}

impl RestoredPhotos {
    /// Includes unchanged names so restore can distinguish present and missing images.
    pub fn restored(&self) -> &HashMap<String, String> {
        &self.restored
    }

    /// Called synchronously immediately after the database transaction commits.
    pub fn commit(mut self) {
        self.committed = true;
        media::invalidate_names(&self.names);
    }

    #[cfg(test)]
    fn write_in(
        files: &PhotoFiles,
        dir: Option<PathBuf>,
        photos: Vec<(String, Vec<u8>)>,
    ) -> io::Result<Self> {
        Self::stage(files, dir, photos, Ok)
    }

    fn stage<T>(
        files: &PhotoFiles,
        dir: Option<PathBuf>,
        photos: Vec<(String, T)>,
        read: impl Fn(T) -> io::Result<Vec<u8>>,
    ) -> io::Result<Self> {
        let mut prepared = Self {
            restored: HashMap::new(),
            names: Vec::new(),
            created: Vec::new(),
            dir: None,
            files: files.clone(),
            committed: false,
        };
        *files.lock()? = true;
        if photos.is_empty() {
            return Ok(prepared);
        }
        let dir = dir.ok_or_else(|| io::Error::other("photo storage is unavailable"))?;
        let mut seen = HashSet::new();
        if photos.iter().any(|(name, _)| {
            !crate::infrastructure::backup::bundle::is_photo_name(name) || !seen.insert(name)
        }) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid photo names",
            ));
        }
        std::fs::create_dir_all(&dir)?;
        prepared.dir = Some(dir.clone());
        for (original, source) in photos {
            let bytes = read(source)?;
            let mut name = original.clone();
            loop {
                let path = dir.join(&name);
                let _guard = files.lock()?;
                match write_photo(&path, &bytes, false) {
                    Ok(()) => {
                        prepared.created.push(path);
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                        if archive_id(&backing(&path)?).is_none() && std::fs::read(&path)? == bytes
                        {
                            break;
                        }
                        let mut random = [0u8; 16];
                        getrandom::fill(&mut random).map_err(io::Error::other)?;
                        name = format!(
                            "restored-{}.jpg",
                            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random)
                        );
                    }
                    Err(error) => return Err(error),
                }
            }
            prepared.restored.insert(original, name.clone());
            prepared.names.push(name);
        }
        Ok(prepared)
    }
}

impl Drop for RestoredPhotos {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        if self.dir.is_some()
            && let Ok(_guard) = self.files.lock()
        {
            for path in &self.created {
                if let Err(error) = std::fs::remove_file(path) {
                    log::error!("photos: could not remove an uncommitted restore file: {error}");
                }
            }
            #[cfg(unix)]
            if let Some(dir) = &self.dir {
                let _ = sweep_blobs(dir);
            }
        }
    }
}

/// Prepare all photo bytes off the engine thread. A failed write leaves current
/// records and photos intact; a crash can leave only unreferenced new files.
pub async fn prepare_restore(photos: Vec<(String, PathBuf)>) -> io::Result<RestoredPhotos> {
    let dir = folder();
    let files = files();
    blocking(move || RestoredPhotos::stage(&files, dir, photos, std::fs::read))
        .await
        .map_err(|_| io::Error::other("photo preparation was interrupted"))?
}

/// Snapshot candidates with the UI's reference inventory, before yielding to
/// another owner action. A delayed worker must never enumerate newer photos.
fn orphan_candidates(
    dir: &std::path::Path,
    referenced: &HashSet<String>,
) -> io::Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    Ok(entries
        .into_iter()
        .filter(|entry| !referenced.contains(entry.file_name().to_string_lossy().as_ref()))
        .map(|entry| entry.path())
        .collect())
}

fn remove_candidates(candidates: Vec<PathBuf>) {
    for path in candidates {
        let _ = std::fs::remove_file(path);
    }
}

/// Deletes kept photos no meal, favorite or draft refers to (meals deleted
/// earlier, after their Undo window). Only initial candidates are considered;
/// file deletion runs off the engine thread.
pub fn sweep_orphans() {
    let Some(dir) = folder() else {
        return;
    };
    let mut referenced = crate::features::health::meals::photo_names();
    referenced.extend(crate::features::health::favorites::photo_names());
    referenced.extend(crate::features::capture::workflow::photo_names());
    match crate::infrastructure::database::with(
        crate::features::assistant::persistence::photo_names,
    ) {
        Some(Ok(names)) => referenced.extend(names),
        // If any durable reference cannot be read, retaining files is safer
        // than collecting a still-live conversation attachment.
        _ => return,
    }
    let Ok(candidates) = orphan_candidates(&dir, &referenced) else {
        return;
    };
    let files = files();
    spawn(async move {
        let _ = blocking(move || sweep_files(files, &dir, candidates)).await;
    });
}

fn sweep_files(files: PhotoFiles, dir: &Path, candidates: Vec<PathBuf>) {
    let Ok(restoring) = files.lock() else {
        return;
    };
    // If a restore won the race, the startup inventory may describe old rows.
    if *restoring {
        return;
    }
    remove_candidates(candidates);
    drop(restoring);

    #[cfg(unix)]
    {
        if let Ok(_guard) = files.lock()
            && let Err(error) = sweep_blobs(dir)
        {
            log::debug!("photos: could not sweep image blobs: {error}");
        }
    }
    #[cfg(not(unix))]
    let _ = dir;
}

#[cfg(unix)]
fn sweep_blobs(dir: &Path) -> io::Result<()> {
    // Include every surviving link, including captures staged after the
    // startup reference snapshot. A new write holds the same lock.
    let mut live = HashSet::new();
    let mut logical_bytes = 0;
    let mut duplicate_count = 0;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_symlink() {
            continue;
        }
        let target = std::fs::read_link(entry.path())?;
        if target.parent() == Some(Path::new(BLOBS))
            || target.parent() == Some(Path::new(".archive"))
        {
            duplicate_count += usize::from(!live.insert(target));
            if let Ok(metadata) = std::fs::metadata(entry.path()) {
                logical_bytes += metadata.len();
            }
        }
    }
    for sub in [BLOBS, ".archive"] {
        let blob_dir = dir.join(sub);
        if blob_dir.is_dir() {
            for entry in std::fs::read_dir(&blob_dir)? {
                let entry = entry?;
                if !live.contains(&Path::new(sub).join(entry.file_name())) {
                    std::fs::remove_file(entry.path())?;
                }
            }
            let _ = std::fs::remove_dir(blob_dir);
        }
    }
    log::debug!("photos: {logical_bytes} logical image bytes, {duplicate_count} shared references");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageEncoder, RgbImage, codecs::png::PngEncoder};

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, 90])
        });
        let mut out = Vec::new();
        PngEncoder::new(&mut out)
            .write_image(
                image.as_raw(),
                width,
                height,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        out
    }

    #[test]
    fn restore_collisions_keep_existing_bytes_and_reuse_identical_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("m1.jpg"), b"existing").unwrap();
        std::fs::write(dir.path().join("same.jpg"), b"same").unwrap();
        let prepared = RestoredPhotos::write_in(
            &PhotoFiles::default(),
            Some(dir.path().to_owned()),
            vec![
                ("m1.jpg".into(), b"restored".to_vec()),
                ("same.jpg".into(), b"same".to_vec()),
            ],
        )
        .unwrap();
        let renamed = prepared.restored["m1.jpg"].clone();
        assert_ne!(renamed, "m1.jpg");
        assert_eq!(
            std::fs::read(dir.path().join("m1.jpg")).unwrap(),
            b"existing"
        );
        assert_eq!(
            std::fs::read(dir.path().join(&renamed)).unwrap(),
            b"restored"
        );
        assert_eq!(prepared.created.len(), 1);
        assert_eq!(prepared.restored["same.jpg"], "same.jpg");
        drop(prepared); // Database rejected the backup: only new files go away.
        assert!(!dir.path().join(renamed).exists());
        assert_eq!(std::fs::read(dir.path().join("same.jpg")).unwrap(), b"same");
    }

    #[test]
    fn photo_preparation_failure_cleans_earlier_writes_without_touching_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("blocked.jpg")).unwrap();
        std::fs::write(dir.path().join("kept.jpg"), b"kept").unwrap();
        assert!(
            RestoredPhotos::write_in(
                &PhotoFiles::default(),
                Some(dir.path().to_owned()),
                vec![
                    ("new.jpg".into(), b"new".to_vec()),
                    ("blocked.jpg".into(), b"cannot write".to_vec()),
                ],
            )
            .is_err()
        );
        assert!(!dir.path().join("new.jpg").exists());
        assert_eq!(std::fs::read(dir.path().join("kept.jpg")).unwrap(), b"kept");
        assert!(dir.path().join("blocked.jpg").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn equal_photos_share_disk_blocks_and_replacing_one_preserves_the_other() {
        use std::os::unix::fs::MetadataExt;

        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("old.jpg");
        let second = dir.path().join("other-old.jpg");
        let third = dir.path().join("new.jpg");
        let bytes = png(200, 100);
        write_photo(&first, &bytes, false).unwrap();
        write_photo(&second, &bytes, false).unwrap();
        let inode = |path| std::fs::metadata(path).unwrap().ino();
        let files = PhotoFiles::default();
        write_photo(&third, &bytes, true).unwrap();
        assert_eq!(inode(&first), inode(&second));
        assert_eq!(inode(&first), inode(&third));
        assert_eq!(
            std::fs::read_dir(dir.path().join(BLOBS)).unwrap().count(),
            1
        );

        let prepared = RestoredPhotos::write_in(
            &files,
            Some(dir.path().into()),
            vec![("restored.jpg".into(), bytes.clone())],
        )
        .unwrap();
        let restored = dir.path().join("restored.jpg");
        assert_eq!(inode(&restored), inode(&second));
        drop(prepared);
        assert!(!restored.exists());

        write_photo(&first, b"different photo", true).unwrap();
        assert_ne!(inode(&first), inode(&second));
        assert_eq!(std::fs::read(&third).unwrap(), bytes);
        assert_eq!(std::fs::read(&first).unwrap(), b"different photo");
        remove_candidates(vec![second, third]);
        sweep_blobs(dir.path()).unwrap();
        assert_eq!(
            std::fs::read_dir(dir.path().join(BLOBS)).unwrap().count(),
            1
        );
        assert_eq!(std::fs::read(&first).unwrap(), b"different photo");
    }

    #[test]
    fn a_delayed_orphan_sweep_never_deletes_photos_created_after_its_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("old-orphan.jpg"), b"old").unwrap();
        std::fs::write(dir.path().join("referenced.jpg"), b"kept").unwrap();
        let referenced = HashSet::from(["referenced.jpg".to_owned()]);
        let candidates = orphan_candidates(dir.path(), &referenced).unwrap();
        // A normal capture can keep a new image while the worker is queued.
        std::fs::write(dir.path().join("new-capture.jpg"), b"new").unwrap();
        remove_candidates(candidates);
        assert!(!dir.path().join("old-orphan.jpg").exists());
        assert_eq!(
            std::fs::read(dir.path().join("referenced.jpg")).unwrap(),
            b"kept"
        );
        assert_eq!(
            std::fs::read(dir.path().join("new-capture.jpg")).unwrap(),
            b"new"
        );
    }
}
