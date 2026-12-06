//! Independently selectable semantic feature providers. Related entries share
//! a feature-family preference, grant and native recovery path.
use navi_extensions::{EntryPointKind, Permission, Scope};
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

/// The family is the selection key, not necessarily the route being opened.
/// Object and day entries still belong to their selected tab.
fn family(kind: EntryPointKind) -> Option<(EntryPointKind, Permission)> {
    match kind {
        EntryPointKind::ValuationMaintenance | EntryPointKind::HistoricalRate => Some((
            EntryPointKind::ValuationMaintenance,
            Permission::ReadValuationRecords,
        )),
        EntryPointKind::NetWorthSnapshots => Some((
            EntryPointKind::NetWorthSnapshots,
            Permission::ReadValuationSnapshots,
        )),
        _ => None,
    }
}

pub(crate) fn selectable(kind: EntryPointKind) -> bool {
    family(kind).is_some_and(|(selection, _)| selection == kind)
}

pub fn selected(kind: EntryPointKind) -> Option<String> {
    let (kind, _) = family(kind)?;
    global::<Selection>().with(|choices| {
        choices
            .0
            .iter()
            .find(|(entry, _)| *entry == kind)
            .map(|(_, id)| id.clone())
    })
}

fn ready(kind: EntryPointKind, id: &str) -> bool {
    family(kind).is_some()
        && super::get(id).is_some_and(|extension| {
            extension.enabled
                && extension.ready
                && extension.manifest().entry_point(kind).is_some()
                && super::dependencies_available(id)
        })
}

/// Grant revocation, disable or removal leaves native recovery available.
pub(crate) fn available(kind: EntryPointKind) -> Option<String> {
    let (_, grant) = family(kind)?;
    selected(kind).filter(|id| {
        ready(kind, id)
            && super::get(id).is_some_and(|extension| extension.granted.contains(&grant))
    })
}

pub(crate) fn choose(kind: EntryPointKind, id: Option<&str>) -> Result<(), String> {
    if !selectable(kind) || id.is_some_and(|id| !ready(kind, id)) {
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

/// Native dependency tracking follows the same declared entry and family
/// grant, including routes opened directly from an authorized package page.
pub(super) fn granted_scope(
    extension: &super::Extension,
    scope: &Scope,
    kind: EntryPointKind,
) -> bool {
    family(kind).is_some_and(|(_, grant)| extension.granted.contains(&grant))
        && matches!(scope, Scope::Feature { route, params }
            if extension.manifest().entry_point(kind) == Some(route.as_str())
                && extension.manifest().route(route, params).is_ok())
}
