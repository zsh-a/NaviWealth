use super::{Day, Operation, Version};

/// Newest first. A correction inherits the effective day it corrects. The
/// recording cutoff lets the owner distinguish what was known then from what
/// is known now. Expiry and thread permissions govern recall, not inspection.
pub(crate) fn as_of(versions: &[Version], day: Day, known_at_ms: i64) -> Option<&Version> {
    versions
        .iter()
        .find(|v| v.memory.updated_at_ms <= known_at_ms && v.memory.valid_from <= day)
        .filter(|v| v.operation != Operation::Revoke)
}
