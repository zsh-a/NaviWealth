//! One snapshot walk for portable files, recovery copies and remote snapshots.
//! Database size and one image, not the entire photo library, bound memory.
use super::{
    vault::Vault,
    webdav::Folder,
    workflow::{self, Failure, Source},
};
use crate::infrastructure::{
    backup::{
        self,
        bundle::{self, Image},
        format::{self, BackupError},
    },
    clock, database as db, photos,
};
use nsh_core::prelude::*;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct Snapshot {
    database: Vec<u8>,
    names: Vec<String>,
    expected: usize,
    dir: Option<PathBuf>,
    now: i64,
    day: String,
    key: String,
    archive: Option<(Folder, [u8; 16])>,
}

pub(super) struct Sealed {
    pub name: String,
    pub path: tempfile::TempPath,
    pub missing: usize,
}

impl Snapshot {
    pub async fn capture(key: String, with_photos: bool, now: i64) -> Result<Self, Failure> {
        let (database, names) =
            db::export_snapshot(with_photos)
                .await
                .map_err(|error| match error {
                    db::SnapshotError::Storage => Failure::Storage,
                    db::SnapshotError::Invalid => Failure::InvalidSnapshot,
                })?;
        let dir = photos::folder();
        let expected = names.len();
        let archive = workflow::archive_config();
        let day = clock::day_of(now).to_string();
        blocking(move || {
            let mut present = Vec::new();
            for name in names {
                if !bundle::is_photo_name(&name) {
                    return Err(Failure::PhotoRead);
                }
                let path = dir.as_ref().ok_or(Failure::PhotoRead)?.join(&name);
                match fs::metadata(&path) {
                    Ok(meta)
                        if meta.is_file()
                            && (1..=photos::MAX_PHOTO_BYTES as u64).contains(&meta.len()) =>
                    {
                        present.push(name)
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound && !path.is_symlink() => (),
                    _ => return Err(Failure::PhotoRead),
                }
            }
            present.sort_unstable();
            Ok(Self {
                database,
                names: present,
                dir,
                expected,
                now,
                day,
                key,
                archive,
            })
        })
        .await
        .map_err(|_| Failure::Storage)?
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir
            .as_ref()
            .expect("validated source directory")
            .join(name)
    }

    pub fn seal(
        self,
        folder: &Path,
        remote: Option<(Folder, [u8; 16])>,
    ) -> Result<Sealed, Failure> {
        fs::create_dir_all(folder).map_err(|_| Failure::Storage)?;
        let mut file = tempfile::Builder::new()
            .prefix(backup::PARTIAL)
            .rand_bytes(backup::RANDOM_CHARS)
            .tempfile_in(folder)
            .map_err(|_| Failure::Storage)?;
        let name = format::file_name(&self.day, self.now, !self.names.is_empty());
        let mut ids = HashMap::new();
        let mut scope = None;
        let mut client = None;
        if let Some((dest, salt)) = remote {
            let mut connection = dest.connect()?;
            let mut known = connection.prepare(!self.names.is_empty())?;
            client = Some(if self.names.is_empty() {
                connection
            } else {
                let mut vault = Vault::new(connection, &self.key, salt)?;
                for n in &self.names {
                    let path = self.path(n);
                    let target = photos::backing(&path).map_err(|_| Failure::PhotoRead)?;
                    let id = if let Some(id) = photos::archive_id(&target) {
                        if !known.contains(&id) {
                            return Err(Failure::PhotoRead);
                        }
                        id
                    } else if let Some(digest) = photos::stored_digest(&target) {
                        let id = vault.object_id(&digest);
                        if known.insert(id.clone()) {
                            let data = fs::read(path).map_err(|_| Failure::PhotoRead)?;
                            if vault.id(&data) != id {
                                return Err(Failure::PhotoRead);
                            }
                            vault.store(&id, &data)?;
                        }
                        id
                    } else {
                        let data = fs::read(path).map_err(|_| Failure::PhotoRead)?;
                        let id = vault.id(&data);
                        if known.insert(id.clone()) {
                            vault.store(&id, &data)?;
                        }
                        id
                    };
                    ids.insert(n.as_str(), id.into_bytes());
                }
                scope = Some(salt);
                vault.client
            });
        }
        let mut source = None;
        let manifest = format::Snapshot {
            database: &self.database,
            names: &self.names,
            schema: db::SCHEMA,
            now: self.now,
            vault: scope,
        };
        manifest.write(&mut file, &self.key, |n| {
            if let Some(id) = ids.remove(n) {
                return Ok(id);
            }
            let path = self.path(n);
            let target = photos::backing(&path).map_err(|_| BackupError::PhotoRead)?;
            if let Some(id) = photos::archive_id(&target) {
                if source.is_none() {
                    let (folder, salt) = self.archive.clone().ok_or(BackupError::PhotoRead)?;
                    source = Some(
                        Vault::new(
                            folder.connect().map_err(|_| BackupError::PhotoRead)?,
                            &self.key,
                            salt,
                        )
                        .map_err(|_| BackupError::PhotoRead)?,
                    );
                }
                return source
                    .as_ref()
                    .unwrap()
                    .fetch(&id)
                    .map_err(|_| BackupError::PhotoRead);
            }
            fs::read(path).map_err(|_| BackupError::PhotoRead)
        })?;
        file.as_file().sync_all().map_err(|_| Failure::Storage)?;
        let path = file.into_temp_path();
        if let Some(client) = client {
            client.publish(&name, &path)?
        }
        Ok(Sealed {
            name,
            path,
            missing: self.expected - self.names.len(),
        })
    }
}

/// Images stay outside the live media namespace until the dry run passes
/// and the owner confirms. Aliases share the same staged path.
#[derive(Clone)]
pub(super) struct Staged {
    pub database: Vec<u8>,
    pub photos: Vec<(String, PathBuf)>,
    _dir: Arc<tempfile::TempDir>,
}

impl PartialEq for Staged {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self._dir, &other._dir)
    }
}

impl Staged {
    pub async fn open(source: Source, key: String) -> Result<Self, Failure> {
        let root = db::scratch_dir();
        let folder = workflow::folder();
        let safety = db::safety_dir();
        blocking(move || {
            fs::create_dir_all(&root).map_err(|_| Failure::Storage)?;
            let temp = tempfile::Builder::new()
                .prefix(backup::STAGED_MEDIA)
                .rand_bytes(backup::RANDOM_CHARS)
                .tempdir_in(root)
                .map_err(|_| Failure::Storage)?;
            let input: Box<dyn Read + '_> = match &source {
                Source::Remote(name) => {
                    if !folder.is_complete() {
                        return Err(Failure::NotConfigured);
                    }
                    Box::new(folder.clone().connect()?.snapshot(name)?)
                }
                Source::Safety(name) => {
                    Box::new(File::open(safety.join(name)).map_err(|_| Failure::Storage)?)
                }
                #[cfg(not(target_os = "android"))]
                Source::Local(file) => Box::new(file.data.bytes()),
                #[cfg(target_os = "android")]
                Source::Local(file) => {
                    Box::new(File::open(&*file.path).map_err(|_| Failure::Storage)?)
                }
            };
            let (header, reader) = format::reader(input, &key)?;
            let mut photos: Vec<(String, PathBuf)> = Vec::new();
            let mut pending = HashMap::new();
            let database = bundle::decode(reader, |name, image| {
                let path = match image {
                    Image::Alias(i) => photos[i].1.clone(),
                    Image::Bytes(bytes) => {
                        let path = temp.path().join(photos.len().to_string());
                        if header.vault.is_some() {
                            if bytes.len() != 43 {
                                return Err(BackupError::NotABackup);
                            }
                            pending.insert(
                                path.clone(),
                                String::from_utf8(bytes).map_err(|_| BackupError::NotABackup)?,
                            );
                        } else {
                            fs::write(&path, bytes)?
                        }
                        path
                    }
                };
                photos.push((name, path));
                Ok(())
            })?;
            if let Some(salt) = header.vault {
                if !matches!(source, Source::Remote(_)) {
                    return Err(Failure::RemoteOnly);
                }
                let vault = Vault::new(folder.connect()?, &key, salt)?;
                for (path, id) in pending {
                    fs::write(path, vault.fetch(&id)?).map_err(|_| Failure::Storage)?;
                }
            }
            Ok(Self {
                database,
                photos,
                _dir: Arc::new(temp),
            })
        })
        .await
        .map_err(|_| Failure::Storage)?
    }
}
