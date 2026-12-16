//! Declarative extension-owned record kinds. The host validates every owner
//! action against the kind; scripts receive only snapshots, never write handles.

use serde::{Deserialize, Serialize};

use crate::valid_extension_id;

/// One owner-invoked, host-mediated model review from a declared event kind.
/// A primary record may include earlier same-day companions and recent sleep.
/// Other records can include only the seven-day count of their own kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventReviewSpec {
    pub kind_id: String,
    /// Other kinds can use their own recent history, never the primary kind's companions.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other_kinds: bool,
    #[serde(default)]
    pub same_day_kinds: Vec<String>,
    #[serde(default)]
    pub sleep_days: Option<u16>,
}

impl EventReviewSpec {
    pub fn check(
        &self,
        kinds: &[RecordKind],
        permissions: &[crate::Permission],
    ) -> Result<(), String> {
        use crate::Permission;
        if !permissions.contains(&Permission::ModelCalls)
            || !kinds.iter().any(|kind| kind.id == self.kind_id)
            || self.same_day_kinds.len() > 4
            || self.same_day_kinds.iter().enumerate().any(|(i, id)| {
                id == &self.kind_id
                    || !kinds.iter().any(|kind| kind.id == *id)
                    || self.same_day_kinds[..i].contains(id)
            })
            || self.sleep_days.is_some_and(|days| {
                !(1..=30).contains(&days) || !permissions.contains(&Permission::ReadHealth)
            })
        {
            return Err(
                "invalid event review or missing model-calls/read-health permission".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordKind {
    pub id: String,
    pub name: String,
    pub value: ValueSpec,
    #[serde(default)]
    pub pinned: bool,
}

/// A definition managed by the owner, separate from immutable package code
/// and inaccessible to a package's writable private storage. Base kinds may
/// be pinned or archived; owner-created kinds also have their own identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerKind {
    pub kind: RecordKind,
    pub archived: bool,
    pub custom: bool,
}

impl OwnerKind {
    pub fn check(&self) -> Result<(), String> {
        self.kind.check()?;
        if self.archived && self.kind.pinned {
            return Err("an archived kind cannot be pinned".into());
        }
        if self.custom != is_owner_kind_id(&self.kind.id) {
            return Err("invalid owner kind identity".into());
        }
        Ok(())
    }
}

pub fn is_owner_kind_id(id: &str) -> bool {
    id.strip_prefix("owner-").is_some_and(|suffix| {
        suffix.len() == 24
            && suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ValueSpec {
    Occurrence,
    Quantity { unit: String, step: u32 },
    Scale,
    Duration { step_minutes: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum EventValue {
    Occurrence,
    Quantity(u32),
    Scale(u8),
    Duration(u32),
}

impl RecordKind {
    pub fn check(&self) -> Result<(), String> {
        // The remaining eight characters are reserved for the host's fact prefix.
        if !valid_extension_id(&self.id)
            || self.id.len() > 32
            || self.name.trim().is_empty()
            || self.name.chars().count() > 40
            || self.name.chars().any(char::is_control)
        {
            return Err("invalid record kind identity".into());
        }
        match &self.value {
            ValueSpec::Quantity { unit, step }
                if unit.trim().is_empty()
                    || unit.chars().count() > 12
                    || unit.chars().any(char::is_control)
                    || !(1..=10_000).contains(step) =>
            {
                Err("invalid quantity unit or step".into())
            }
            ValueSpec::Duration { step_minutes } if !(1..=1440).contains(step_minutes) => {
                Err("invalid duration step".into())
            }
            _ => Ok(()),
        }
    }
}

impl ValueSpec {
    /// The shortcut step is a preference, not a divisibility constraint on manual entries.
    pub fn accepts(&self, value: EventValue) -> bool {
        match (self, value) {
            (Self::Occurrence, EventValue::Occurrence) => true,
            (Self::Quantity { step, .. }, EventValue::Quantity(n)) => {
                (1..=1_000_000).contains(&n) && *step != 0
            }
            (Self::Scale, EventValue::Scale(n)) => (1..=5).contains(&n),
            (Self::Duration { step_minutes }, EventValue::Duration(n)) => {
                (1..=1440).contains(&n) && *step_minutes != 0
            }
            _ => false,
        }
    }

    /// The amount used by the host's aggregate, not an arbitrary script number.
    pub fn count(&self, value: EventValue) -> i64 {
        match value {
            EventValue::Quantity(n) | EventValue::Duration(n) => i64::from(n),
            EventValue::Occurrence | EventValue::Scale(_) => 1,
        }
    }
}

/// Backups keep the recorded kind and unit with the event, even when the
/// extension is uninstalled. An old measurement never acquires a new meaning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredEvent {
    pub id: String,
    pub extension_id: String,
    pub extension_name: String,
    pub kind: RecordKind,
    pub day: String,
    pub at_ms: i64,
    pub value: EventValue,
}

impl StoredEvent {
    pub fn check(&self) -> Result<(), String> {
        self.kind.check()?;
        if self.id.len() != 32
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || !valid_extension_id(&self.extension_id)
            || self.extension_name.trim().is_empty()
            || self.extension_name.chars().count() > 40
            || self.extension_name.chars().any(char::is_control)
            || self.at_ms < 0
            || !self.kind.value.accepts(self.value)
        {
            return Err("invalid extension event".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_values_never_accept_different_shapes_or_invalid_ranges() {
        let q = ValueSpec::Quantity {
            unit: "cups".into(),
            step: 2,
        };
        assert!(q.accepts(EventValue::Quantity(2)));
        assert!(q.accepts(EventValue::Quantity(1)));
        assert!(!q.accepts(EventValue::Quantity(0)));
        assert!(ValueSpec::Duration { step_minutes: 15 }.accepts(EventValue::Duration(23)));
        assert!(!q.accepts(EventValue::Occurrence));
        assert!(ValueSpec::Scale.accepts(EventValue::Scale(5)));
        assert!(!ValueSpec::Scale.accepts(EventValue::Scale(6)));
        assert!(!ValueSpec::Duration { step_minutes: 15 }.accepts(EventValue::Duration(1441)));
    }

    #[test]
    fn owner_kinds_use_reserved_identity_and_never_pin_archived_kinds() {
        let mut definition = OwnerKind {
            kind: RecordKind {
                id: "owner-1234567890abcdef12345678".into(),
                name: "Water".into(),
                value: ValueSpec::Quantity {
                    unit: "ml".into(),
                    step: 250,
                },
                pinned: true,
            },
            custom: true,
            archived: false,
        };
        assert!(definition.check().is_ok());
        definition.archived = true;
        assert!(definition.check().is_err());
        definition.kind.pinned = false;
        assert!(definition.check().is_ok());
        definition.custom = false;
        assert!(definition.check().is_err());
    }
}
