//! Inventory counts each backing object once, including aliases. A logical
//! link always points at either the full object or a WebDAV-backed preview.
use super::*;
use std::fs;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Asset {
    pub names: Vec<String>,
    pub bytes: u64,
    pub archive: Option<String>,
    target: PathBuf,
    modified: std::time::SystemTime,
}

impl Asset {
    pub fn key(&self) -> &Path {
        &self.target
    }
    pub fn modified(&self) -> std::time::SystemTime {
        self.modified
    }
    pub fn original_bytes(&self) -> Option<u64> {
        self.archive.as_ref()?;
        self.target.extension()?.to_str()?.parse().ok()
    }
}

pub(crate) fn inventory(dir: &Path) -> io::Result<Vec<Asset>> {
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let names = fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()?;
    inspect(dir, names)
}

fn inspect(dir: &Path, names: Vec<String>) -> io::Result<Vec<Asset>> {
    let mut groups = HashMap::<PathBuf, Asset>::new();
    for name in names {
        if !crate::infrastructure::backup::bundle::is_photo_name(&name) {
            continue;
        }
        let path = dir.join(&name);
        let target = backing(&path)?;
        if let Some(group) = groups.get_mut(&target) {
            group.names.push(name);
            continue;
        }
        let metadata = fs::metadata(&path)?;
        if !metadata.is_file() {
            continue;
        }
        groups.insert(
            target.clone(),
            Asset {
                names: vec![name],
                bytes: metadata.len(),
                archive: archive_id(&target),
                target,
                modified: metadata.modified()?,
            },
        );
    }
    let mut items: Vec<_> = groups.into_values().collect();
    for item in &mut items {
        item.names.sort_unstable()
    }
    items.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then(a.names.cmp(&b.names)));
    Ok(items)
}

#[derive(Clone)]
pub(crate) struct Library {
    pub dir: PathBuf,
    files: PhotoFiles,
}
impl Library {
    pub fn current() -> Option<Self> {
        Some(Self {
            dir: folder()?,
            files: files(),
        })
    }

    pub fn read(&self, asset: &Asset) -> io::Result<Vec<u8>> {
        let path = self.dir.join(&asset.names[0]);
        let bytes = fs::read(&path)?;
        if bytes.len() as u64 != asset.bytes || fs::metadata(&path)?.modified()? != asset.modified {
            return Err(io::Error::other("image changed"));
        }
        Ok(bytes)
    }

    /// No network or image encoding under this lock. Recheck all selected
    /// names so that a stale confirmation cannot replace newer attachments.
    pub fn replace(
        &self,
        asset: &Asset,
        before: &[u8],
        after: &[u8],
        archive: Option<&str>,
    ) -> io::Result<()> {
        let _guard = self.files.lock()?;
        for name in &asset.names {
            let path = self.dir.join(name);
            if backing(&path)? != asset.target || fs::read(path)? != before {
                return Err(io::Error::other("image changed"));
            }
        }
        #[cfg(unix)]
        if let Some(id) = archive {
            let target = Path::new(".archive").join(format!("{id}.{}", before.len()));
            fs::create_dir_all(self.dir.join(".archive"))?;
            replace_file(&self.dir.join(&target), |partial| {
                write_new_file(partial, after)
            })?;
            for name in &asset.names {
                replace_file(&self.dir.join(name), |partial| {
                    std::os::unix::fs::symlink(&target, partial)
                })?;
            }
            return Ok(());
        }
        #[cfg(not(unix))]
        if archive.is_some() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        for name in &asset.names {
            write_photo(&self.dir.join(name), after, true)?
        }
        Ok(())
    }

    pub fn changed(&self, names: Vec<String>) -> io::Result<Vec<Asset>> {
        inspect(&self.dir, names)
    }

    pub fn reclaim(&self) -> io::Result<()> {
        let _guard = self.files.lock()?;
        #[cfg(unix)]
        sweep_blobs(&self.dir)?;
        Ok(())
    }
}

pub(crate) fn archived(name: &str) -> bool {
    path_of(name)
        .and_then(|path| backing(&path).ok())
        .as_deref()
        .and_then(archive_id)
        .is_some()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn previews_and_rehydration_follow_every_alias_without_double_counting() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library {
            dir: dir.path().to_owned(),
            files: PhotoFiles::default(),
        };
        let original = b"large full resolution image";
        for name in ["chat.png", "meal.png"] {
            write_photo(&dir.path().join(name), original, false).unwrap();
        }
        let items = inventory(dir.path()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].bytes, original.len() as u64);
        let before = library.read(&items[0]).unwrap();
        library
            .replace(&items[0], &before, b"preview", Some("opaque"))
            .unwrap();
        library.reclaim().unwrap();
        assert!(library.replace(&items[0], &before, b"stale", None).is_err());
        let items = inventory(dir.path()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].archive.as_deref(), Some("opaque"));
        library
            .replace(&items[0], b"preview", original, None)
            .unwrap();
        library.reclaim().unwrap();
        assert!(!dir.path().join(".archive").exists());
        assert_eq!(fs::read(dir.path().join("meal.png")).unwrap(), original);
        assert_eq!(inventory(dir.path()).unwrap()[0].names.len(), 2);
    }
}
