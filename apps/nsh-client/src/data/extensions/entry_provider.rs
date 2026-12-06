//! Independently selectable semantic feature providers. Unlike a whole-tab
//! provider, each entry has its own owner preference and native recovery.
use navi_extensions::{EntryPointKind, Permission};
use nsh_core::{prelude::*, storage::Storage};

const KEY: &str = "extension.entry-providers.v2";

#[derive(Clone, PartialEq)]
struct Selection(Vec<(EntryPointKind, String)>);

impl Default for Selection {
    fn default() -> Self {
        Self(
            Storage::get_item(KEY)
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default(),
        )
    }
}

/// Object and day entries still belong to their selected tab. Standalone
/// feature entries have independent owner selection and an additional grant.
pub(crate) fn permission(kind: EntryPointKind) -> Option<Permission> {
    match kind {
        EntryPointKind::ValuationMaintenance => Some(Permission::ReadValuationRecords),
        EntryPointKind::NetWorthSnapshots => Some(Permission::ReadValuationSnapshots),
        _ => None,
    }
}

pub fn selected(kind: EntryPointKind) -> Option<String> {
    global::<Selection>().with(|choices| {
        choices
            .0
            .iter()
            .find(|(entry, _)| *entry == kind)
            .map(|(_, id)| id.clone())
    })
}

fn ready(kind: EntryPointKind, id: &str) -> bool {
    permission(kind).is_some()
        && super::get(id).is_some_and(|extension| {
            extension.enabled
                && extension.ready
                && extension.manifest().entry_point(kind).is_some()
                && super::dependencies_available(id)
        })
}

/// Grant revocation, disable or removal leaves native recovery available.
pub(crate) fn available(kind: EntryPointKind) -> Option<String> {
    let grant = permission(kind)?;
    selected(kind).filter(|id| {
        ready(kind, id)
            && super::get(id).is_some_and(|extension| extension.granted.contains(&grant))
    })
}

pub(crate) fn choose(kind: EntryPointKind, id: Option<&str>) -> Result<(), String> {
    if permission(kind).is_none() || id.is_some_and(|id| !ready(kind, id)) {
        return Err("extension is not available for this feature".into());
    }
    let mut choices = global::<Selection>().get_untracked();
    choices.0.retain(|(entry, _)| *entry != kind);
    if let Some(id) = id {
        choices.0.push((kind, id.to_owned()));
    }
    let body = serde_json::to_string(&choices.0).map_err(|error| error.to_string())?;
    Storage::set_item(KEY, body).map_err(|_| "could not save feature provider")?;
    global::<Selection>().set(choices);
    Ok(())
}
