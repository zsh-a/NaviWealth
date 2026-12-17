pub mod bundle;
pub mod format;

pub(crate) const PARTIAL: &str = ".nwbk-";
pub(crate) const STAGED_MEDIA: &str = "restore-media-";
pub(crate) const RANDOM_CHARS: usize = 6;

pub(crate) fn temporary(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix).is_some_and(|suffix| {
        suffix.len() == RANDOM_CHARS && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}
