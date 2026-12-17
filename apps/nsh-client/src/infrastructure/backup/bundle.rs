//! Streaming NWBD: database, then named image objects or earlier object indices.
const MAGIC: &[u8; 4] = b"NWBD";
/// The longest photo name kept (the app's own names are far shorter).
const MAX_NAME: usize = 128;

/// A backup's content.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bundle {
    pub database: Vec<u8>,
    /// Photo file names and their encoded bytes.
    pub photos: Vec<(String, Vec<u8>)>,
}

/// Whether `name` is one of the app's photo names: letters, digits, `-`,
/// `_` and `.`, not leading with a dot (never a path).
pub fn is_photo_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

use super::format::BackupError::{self, NotABackup};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
};

pub(super) fn encode(
    database: &[u8],
    names: &[String],
    mut load: impl FnMut(&str) -> Result<Vec<u8>, BackupError>,
    mut write: impl FnMut(&[u8]) -> Result<(), BackupError>,
) -> Result<(), BackupError> {
    fn size(n: usize) -> Result<[u8; 4], BackupError> {
        Ok(u32::try_from(n).map_err(|_| NotABackup)?.to_le_bytes())
    }
    write(MAGIC)?;
    write(&size(database.len())?)?;
    write(database)?;
    write(&size(names.len())?)?;
    let mut seen = HashSet::new();
    let mut objects = HashMap::new();
    for (i, name) in names.iter().enumerate() {
        if !is_photo_name(name) || !seen.insert(name) {
            return Err(NotABackup);
        }
        let bytes = load(name)?;
        if bytes.is_empty() || bytes.len() > MAX_IMAGE {
            return Err(NotABackup);
        }
        write(&(name.len() as u16).to_le_bytes())?;
        write(name.as_bytes())?;
        // A zero length introduces a backward reference, never an empty image.
        let index = *objects.entry(Sha256::digest(&bytes)).or_insert(i);
        if index == i {
            write(&size(bytes.len())?)?;
            write(&bytes)?;
        } else {
            write(&0u32.to_le_bytes())?;
            write(&size(index)?)?;
        }
    }
    Ok(())
}

const MAX_IMAGE: usize = crate::infrastructure::photos::MAX_PHOTO_BYTES;
pub(crate) enum Image {
    Bytes(Vec<u8>),
    Alias(usize),
}

pub(crate) fn decode(
    mut input: impl Read,
    mut save: impl FnMut(String, Image) -> Result<(), BackupError>,
) -> Result<Vec<u8>, BackupError> {
    fn field<const N: usize>(input: &mut impl Read) -> Result<[u8; N], BackupError> {
        let mut bytes = [0; N];
        input.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    fn take(input: &mut impl Read, len: usize) -> Result<Vec<u8>, BackupError> {
        let mut bytes = Vec::new();
        input.take(len as u64).read_to_end(&mut bytes)?;
        if bytes.len() != len {
            return Err(NotABackup);
        }
        Ok(bytes)
    }
    if &field::<4>(&mut input)? != MAGIC {
        return Err(NotABackup);
    }
    let length = u32::from_le_bytes(field(&mut input)?) as usize;
    let database = take(&mut input, length)?;
    let count = u32::from_le_bytes(field(&mut input)?);
    let mut seen = HashSet::new();
    for i in 0..count {
        let length = u16::from_le_bytes(field(&mut input)?) as usize;
        if length > MAX_NAME {
            return Err(NotABackup);
        }
        let name = String::from_utf8(take(&mut input, length)?).map_err(|_| NotABackup)?;
        if !is_photo_name(&name) || !seen.insert(name.clone()) {
            return Err(NotABackup);
        }
        let length = u32::from_le_bytes(field(&mut input)?) as usize;
        let image = if length == 0 {
            let index = u32::from_le_bytes(field(&mut input)?);
            if index >= i {
                return Err(NotABackup);
            }
            Image::Alias(index as usize)
        } else if length <= MAX_IMAGE {
            Image::Bytes(take(&mut input, length)?)
        } else {
            return Err(NotABackup);
        };
        save(name, image)?;
    }
    if input.read(&mut [0])? != 0 {
        return Err(NotABackup);
    }
    Ok(database)
}

impl Bundle {
    pub(super) fn parts(&self) -> (Vec<String>, HashMap<&str, &Vec<u8>>) {
        (
            self.photos.iter().map(|(n, _)| n.clone()).collect(),
            self.photos.iter().map(|(n, b)| (n.as_str(), b)).collect(),
        )
    }
    pub(super) fn read(input: impl Read) -> Result<Self, BackupError> {
        let mut photos: Vec<(String, Vec<u8>)> = Vec::new();
        let database = decode(input, |name, image| {
            let bytes = match image {
                Image::Bytes(bytes) => bytes,
                Image::Alias(i) => photos[i].1.clone(),
            };
            photos.push((name, bytes));
            Ok(())
        })?;
        Ok(Bundle { database, photos })
    }
}

#[cfg(test)]
fn pack(bundle: &Bundle) -> Result<Vec<u8>, BackupError> {
    let (names, photos) = bundle.parts();
    let mut out = Vec::new();
    encode(
        &bundle.database,
        &names,
        |n| Ok(photos[n].clone()),
        |bytes| {
            out.extend_from_slice(bytes);
            Ok(())
        },
    )?;
    Ok(out)
}

#[cfg(test)]
fn unpack(bytes: &[u8]) -> Result<Bundle, BackupError> {
    Bundle::read(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle() -> Bundle {
        Bundle {
            database: b"SQLite format 3\0rows".to_vec(),
            photos: vec![
                ("m1.jpg".into(), vec![0xff, 0xd8, 1, 2]),
                ("d42.jpg".into(), vec![0xff, 0xd8]),
            ],
        }
    }

    #[test]
    fn a_bundle_round_trips() {
        assert_eq!(unpack(&pack(&bundle()).unwrap()), Ok(bundle()));
        let empty = Bundle {
            database: b"db".to_vec(),
            photos: Vec::new(),
        };
        assert_eq!(unpack(&pack(&empty).unwrap()), Ok(empty));
    }

    #[test]
    fn foreign_names_and_damaged_bytes_are_refused() {
        let mut odd = bundle();
        odd.photos.push(("../escape.jpg".into(), vec![1]));
        assert_eq!(pack(&odd), Err(BackupError::NotABackup));
        let packed = pack(&bundle()).unwrap();
        assert_eq!(
            unpack(&packed[..packed.len() - 1]),
            Err(BackupError::NotABackup)
        );
        let mut longer = packed.clone();
        longer.push(0);
        assert_eq!(unpack(&longer), Err(BackupError::NotABackup));
        assert_eq!(unpack(b"NWBK"), Err(BackupError::NotABackup));
        // A name smuggled past `pack` is refused on the way in.
        let mut forged = packed;
        let at = forged.windows(6).position(|w| w == b"m1.jpg").unwrap();
        forged[at..at + 2].copy_from_slice(b"..");
        assert_eq!(unpack(&forged), Err(BackupError::NotABackup));
        assert!(!is_photo_name(".hidden") && !is_photo_name("a/b.jpg"));
    }
}
