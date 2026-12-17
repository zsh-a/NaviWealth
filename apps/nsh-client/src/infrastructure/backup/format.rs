//! NWBK 4: authenticated 1 MiB secretstream frames and one shorter FINAL frame.
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use dryoc::dryocstream::{DryocStream, Pull, Tag};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

use crate::infrastructure::backup::{bundle as backup_bundle, bundle::Bundle};

const MAGIC: &[u8; 4] = b"NWBK";
const VERSION: u8 = 4;
/// The shortest passphrase accepted.
pub const MIN_PASSPHRASE: usize = 8;
/// The file name extension.
pub const EXTENSION: &str = "nwbk";

/// Argon2id cost: 32 MiB, 3 passes (well above OWASP's minimum).
const MEMORY_KIB: u32 = 32 * 1024;
const PASSES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Header {
    pub kdf: String,
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
    pub salt: String,
    pub nonce: String,
    pub created_at_ms: i64,
    /// The database's schema version (its migrations count).
    pub schema: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vault: Option<[u8; 16]>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BackupError {
    #[error("not a NaviWealth backup")]
    NotABackup,
    #[error("this backup needs offline conversion")]
    Older,
    #[error("a backup from a newer version of the app")]
    Newer,
    #[error("wrong passphrase, or the file was changed")]
    WrongPassphrase,
    #[error("the passphrase is too short")]
    ShortPassphrase,
    #[error("no randomness available")]
    Random,
    #[error("storage failure")]
    Storage,
    #[error("image read failure")]
    PhotoRead,
}

impl From<io::Error> for BackupError {
    fn from(e: io::Error) -> Self {
        if let Some(error) = e.get_ref().and_then(|source| source.downcast_ref::<Self>()) {
            return error.clone();
        }
        match e.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData => Self::NotABackup,
            _ => Self::Storage,
        }
    }
}

pub(crate) fn derive(passphrase: &str, salt: &[u8; 16]) -> Result<[u8; 32], BackupError> {
    let params =
        Params::new(MEMORY_KIB, PASSES, 1, Some(32)).map_err(|_| BackupError::NotABackup)?;
    let mut key = [0; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|_| BackupError::NotABackup)?;
    Ok(key)
}

const CHUNK: usize = 1024 * 1024;
const OVERHEAD: usize = 17;

fn associated(json: &[u8]) -> Vec<u8> {
    let mut aad = MAGIC.to_vec();
    aad.push(VERSION);
    aad.extend_from_slice(json);
    aad
}

pub(crate) struct Snapshot<'a> {
    pub database: &'a [u8],
    pub names: &'a [String],
    pub schema: u32,
    pub now: i64,
    pub vault: Option<[u8; 16]>,
}

impl Snapshot<'_> {
    pub(crate) fn write(
        &self,
        mut dest: impl Write,
        passphrase: &str,
        load: impl FnMut(&str) -> Result<Vec<u8>, BackupError>,
    ) -> Result<(), BackupError> {
        if passphrase.chars().count() < MIN_PASSPHRASE {
            return Err(BackupError::ShortPassphrase);
        }
        let mut salt = [0; 16];
        getrandom::fill(&mut salt).map_err(|_| BackupError::Random)?;
        let (mut stream, nonce): (_, [u8; 24]) =
            DryocStream::init_push(&derive(passphrase, &salt)?);
        let header = Header {
            kdf: "argon2id".into(),
            memory_kib: MEMORY_KIB,
            passes: PASSES,
            lanes: 1,
            salt: B64.encode(salt),
            nonce: B64.encode(nonce),
            created_at_ms: self.now,
            schema: self.schema,
            vault: self.vault,
        };
        let json = serde_json::to_vec(&header).map_err(|_| BackupError::NotABackup)?;
        dest.write_all(MAGIC)?;
        dest.write_all(&[VERSION])?;
        dest.write_all(&(json.len() as u32).to_le_bytes())?;
        dest.write_all(&json)?;
        let aad = associated(&json);
        let mut send = |bytes: &[u8], tag| -> Result<(), BackupError> {
            let sealed = stream
                .push_to_vec(bytes, Some(&aad), tag)
                .map_err(|_| BackupError::Storage)?;
            dest.write_all(&sealed)?;
            Ok(())
        };
        let mut buffer = Vec::with_capacity(CHUNK);
        backup_bundle::encode(self.database, self.names, load, |mut bytes| {
            while !bytes.is_empty() {
                let n = bytes.len().min(CHUNK - buffer.len());
                buffer.extend_from_slice(&bytes[..n]);
                bytes = &bytes[n..];
                if buffer.len() == CHUNK {
                    send(&buffer, Tag::Message)?;
                    buffer.clear();
                }
            }
            Ok(())
        })?;
        send(&buffer, Tag::Final)?;
        dest.flush()?;
        Ok(())
    }
}

pub fn seal(
    bundle: &Bundle,
    passphrase: &str,
    schema: u32,
    now: i64,
) -> Result<Vec<u8>, BackupError> {
    let (names, photos) = bundle.parts();
    let mut out = Vec::new();
    Snapshot {
        database: &bundle.database,
        names: &names,
        schema,
        now,
        vault: None,
    }
    .write(&mut out, passphrase, |name| Ok(photos[name].clone()))?;
    Ok(out)
}

fn prefix(mut input: impl Read) -> Result<(Header, Vec<u8>), BackupError> {
    let mut prefix = [0; 9];
    input.read_exact(&mut prefix)?;
    if &prefix[..4] != MAGIC {
        return Err(BackupError::NotABackup);
    }
    if prefix[4] > VERSION {
        return Err(BackupError::Newer);
    }
    if prefix[4] < VERSION {
        return Err(BackupError::Older);
    }
    let size = u32::from_le_bytes(prefix[5..].try_into().unwrap());
    if size > 65536 {
        return Err(BackupError::NotABackup);
    }
    let mut bytes = vec![0; size as usize];
    input.read_exact(&mut bytes)?;
    let header: Header = serde_json::from_slice(&bytes).map_err(|_| BackupError::NotABackup)?;
    if header.kdf != "argon2id"
        || header.memory_kib != MEMORY_KIB
        || header.passes != PASSES
        || header.lanes != 1
    {
        return Err(BackupError::NotABackup);
    }
    Ok((header, associated(&bytes)))
}

pub fn header(file: &[u8]) -> Result<Header, BackupError> {
    Ok(prefix(file)?.0)
}

struct Reader<R> {
    stream: DryocStream<Pull>,
    input: R,
    aad: Vec<u8>,
    current: io::Cursor<Vec<u8>>,
    finished: bool,
}

impl<R: Read> Read for Reader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.current.read(buf)?;
        if n != 0 || self.finished || buf.is_empty() {
            return Ok(n);
        }
        let mut bytes = Vec::with_capacity(CHUNK + OVERHEAD);
        (&mut self.input)
            .take((CHUNK + OVERHEAD) as u64)
            .read_to_end(&mut bytes)?;
        if bytes.len() < OVERHEAD {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let (data, tag) = self
            .stream
            .pull_to_vec(&bytes, Some(&self.aad))
            .map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, BackupError::WrongPassphrase)
            })?;
        self.finished = data.len() < CHUNK;
        if tag
            != if self.finished {
                Tag::Final
            } else {
                Tag::Message
            }
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.current = io::Cursor::new(data);
        self.current.read(buf)
    }
}

pub(crate) fn reader(
    mut input: impl Read,
    passphrase: &str,
) -> Result<(Header, impl Read), BackupError> {
    let (header, aad) = prefix(&mut input)?;
    fn field<const N: usize>(s: &str) -> Result<[u8; N], BackupError> {
        B64.decode(s)
            .ok()
            .and_then(|v| v.try_into().ok())
            .ok_or(BackupError::NotABackup)
    }
    let key = derive(passphrase, &field(&header.salt)?)?;
    let stream = DryocStream::init_pull(&key, &field::<24>(&header.nonce)?);
    Ok((
        header,
        Reader {
            input,
            stream,
            aad,
            current: io::Cursor::default(),
            finished: false,
        },
    ))
}

pub fn open(file: &[u8], passphrase: &str) -> Result<(Header, Bundle), BackupError> {
    let (header, input) = reader(file, passphrase)?;
    let bundle = Bundle::read(input)?;
    Ok((header, bundle))
}

/// A new name per snapshot; another install must never overwrite a backup.
/// A backup with photos says so in its name, for the restore list.
pub fn file_name(day: &str, now_ms: i64, with_photos: bool) -> String {
    let photos = if with_photos { "-photos" } else { "" };
    format!("naviwealth-{day}-{now_ms:013}{photos}.{EXTENSION}")
}

/// When the backup named `name` was made (milliseconds), from its name.
pub fn created_ms(name: &str) -> Option<i64> {
    let stem = name.strip_suffix(&format!(".{EXTENSION}"))?;
    let stem = stem.strip_suffix("-photos").unwrap_or(stem);
    let stamp = stem.rsplit('-').next()?;
    // `file_name` writes 13 digits; anything else is not a timestamp.
    (stamp.len() == 13).then(|| stamp.parse().ok()).flatten()
}

/// Whether the backup named `name` holds photos.
pub fn has_photos(name: &str) -> bool {
    name.ends_with(&format!("-photos.{EXTENSION}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(bytes: &[u8]) -> Bundle {
        Bundle {
            database: bytes.to_vec(),
            photos: Vec::new(),
        }
    }

    #[test]
    fn a_backup_opens_only_with_its_passphrase() {
        let bundle = Bundle {
            database: b"SQLite format 3\0rows".to_vec(),
            photos: vec![("m1.jpg".into(), vec![0xff, 0xd8])],
        };
        let sealed = seal(&bundle, "correct horse", 3, 42).unwrap();
        let (header, opened) = open(&sealed, "correct horse").unwrap();
        assert_eq!(opened, bundle);
        assert_eq!((header.schema, header.created_at_ms), (3, 42));
        assert_eq!(
            open(&sealed, "wrong horse!"),
            Err(BackupError::WrongPassphrase)
        );
        // Each seal has its own salt and nonce.
        assert_ne!(
            seal(&db(b"x"), "correct horse", 3, 42).unwrap(),
            seal(&db(b"x"), "correct horse", 3, 42).unwrap()
        );
    }

    #[test]
    fn changed_or_foreign_files_are_refused() {
        let sealed = seal(&db(b"db"), "correct horse", 3, 1).unwrap();
        let mut tampered = sealed.clone();
        // The header is authenticated: change its timestamp digit.
        let at = tampered.windows(4).rposition(|w| w == b"\":1,").unwrap() + 2;
        tampered[at] = b'2';
        assert_eq!(
            open(&tampered, "correct horse"),
            Err(BackupError::WrongPassphrase)
        );
        let last = tampered.len() - 1;
        let mut flipped = sealed.clone();
        flipped[last] ^= 1;
        assert_eq!(
            open(&flipped, "correct horse"),
            Err(BackupError::WrongPassphrase)
        );
        assert_eq!(open(b"PK\x03\x04zip", "x"), Err(BackupError::NotABackup));
        let mut newer = sealed;
        newer[4] = 9;
        assert_eq!(header(&newer), Err(BackupError::Newer));
        assert_eq!(
            seal(&db(b"db"), "short", 3, 1),
            Err(BackupError::ShortPassphrase)
        );
        assert_eq!(
            file_name("2026-11-13", 1794564000000, false),
            "naviwealth-2026-11-13-1794564000000.nwbk"
        );
        let named = file_name("2026-11-13", 1794564000000, true);
        assert_eq!(named, "naviwealth-2026-11-13-1794564000000-photos.nwbk");
        assert!(has_photos(&named) && !has_photos("naviwealth-2026-11-13-1.nwbk"));
        assert_eq!(created_ms(&named), Some(1794564000000));
        assert_eq!(
            created_ms("naviwealth-2026-11-13-0000000000042.nwbk"),
            Some(42)
        );
        assert_eq!(created_ms("notes.txt"), None);
        assert_eq!(created_ms("naviwealth-2026-11-13.nwbk"), None);
    }

    #[test]
    fn refuses_other_generations_before_decryption() {
        for version in [1, 2, 3] {
            let mut file = b"NWBK\0\0\0\0\0".to_vec();
            file[4] = version;
            assert_eq!(header(&file), Err(BackupError::Older));
        }
    }

    #[test]
    fn alias_and_frame_boundaries_are_authenticated() {
        let photo = vec![17; CHUNK + 120];
        let original = Bundle {
            database: b"db".to_vec(),
            photos: vec![("one.jpg".into(), photo.clone()), ("two.jpg".into(), photo)],
        };
        let sealed = seal(&original, "correct horse", 1, 42).unwrap();
        assert!(sealed.len() < CHUNK + 1024);
        assert_eq!(open(&sealed, "correct horse").unwrap().1, original);
        let start = 9 + u32::from_le_bytes(sealed[5..9].try_into().unwrap()) as usize;
        let first = start + CHUNK + OVERHEAD;
        assert!(open(&sealed[..first], "correct horse").is_err());
        let mut extra = sealed;
        extra.push(0);
        assert!(open(&extra, "correct horse").is_err());
    }

    #[test]
    #[ignore = "large-library verification: writes and authenticates 130 MiB"]
    fn large_photo_library_streams_past_128_mib() {
        use std::io::{Seek, SeekFrom};
        let mut file = tempfile::tempfile().unwrap();
        let names = (0..65).map(|i| format!("{i}")).collect::<Vec<_>>();
        Snapshot {
            database: b"db",
            names: &names,
            schema: 1,
            now: 1234,
            vault: None,
        }
        .write(&mut file, "large library", |s| {
            Ok(vec![s.parse().unwrap(); CHUNK * 2])
        })
        .unwrap();
        assert!(file.metadata().unwrap().len() > 128 * 1024 * 1024);
        file.seek(SeekFrom::Start(0)).unwrap();
        let (_, input) = reader(file, "large library").unwrap();
        let mut count = 0;
        let database = backup_bundle::decode(input, |name, image| {
            let backup_bundle::Image::Bytes(bytes) = image else {
                panic!("unexpected alias")
            };
            assert_eq!(bytes.len(), 2 * CHUNK);
            assert_eq!(name, names[count]);
            assert!(bytes.iter().all(|&v| v == count as u8));
            count += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(count, names.len());
        assert_eq!(database, b"db");
    }
}
