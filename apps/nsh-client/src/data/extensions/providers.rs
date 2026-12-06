//! Owner-selected feature providers. Tabs and independent feature families
//! share one registry; their semantic subroutes resolve the same selection.
use navi_extensions::{EntryPointKind, PageTab, Permission, Scope};
use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::nav::{self, Tab};

const KEY: &str = "extension.providers.v3";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKey {
    Today,
    Records,
    Assets,
    Review,
    ValuationMaintenance,
    NetWorthSnapshots,
    AssetHistory,
}

impl ProviderKey {
    pub fn tab(tab: PageTab) -> Self {
        match tab {
            PageTab::Today => Self::Today,
            PageTab::Records => Self::Records,
            PageTab::Assets => Self::Assets,
            PageTab::Review => Self::Review,
        }
    }

    fn declaration(self) -> Declaration {
        match self {
            Self::Today => Declaration::Tab(PageTab::Today),
            Self::Records => Declaration::Tab(PageTab::Records),
            Self::Assets => Declaration::Tab(PageTab::Assets),
            Self::Review => Declaration::Tab(PageTab::Review),
            Self::ValuationMaintenance => Declaration::Entry(EntryPointKind::ValuationMaintenance),
            Self::NetWorthSnapshots => Declaration::Entry(EntryPointKind::NetWorthSnapshots),
            Self::AssetHistory => Declaration::Entry(EntryPointKind::AssetHistory),
        }
    }
}

#[derive(Clone, Copy)]
enum Declaration {
    Tab(PageTab),
    Entry(EntryPointKind),
}

/// Entry identity determines the owner preference and all required grants.
fn entry(kind: EntryPointKind) -> (ProviderKey, &'static [Permission]) {
    use EntryPointKind::*;
    use Permission::*;
    match kind {
        RecordsDay => (ProviderKey::Records, &[ReadRecords]),
        AccountDetail => (ProviderKey::Assets, &[ReadPortfolio, ReadAccountDetails]),
        HoldingDetail => (ProviderKey::Assets, &[ReadPortfolio, ReadHoldingDetails]),
        ArchivedAccounts | ClosedHoldings => (ProviderKey::Assets, &[ReadPortfolio]),
        ValuationMaintenance | HistoricalRate => {
            (ProviderKey::ValuationMaintenance, &[ReadValuationRecords])
        }
        NetWorthSnapshots => (ProviderKey::NetWorthSnapshots, &[ReadValuationSnapshots]),
        AssetHistory => (ProviderKey::AssetHistory, &[ReadAssetHistory]),
    }
}

#[derive(Clone, PartialEq)]
struct Selection(BTreeMap<ProviderKey, String>);
impl Default for Selection {
    fn default() -> Self {
        Self(
            Storage::get_item(KEY)
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default(),
        )
    }
}

pub fn from_tab(tab: Tab) -> PageTab {
    match tab {
        Tab::Today => PageTab::Today,
        Tab::Records => PageTab::Records,
        Tab::Assets => PageTab::Assets,
        Tab::Review => PageTab::Review,
    }
}

pub fn selectable_entry(kind: EntryPointKind) -> Option<ProviderKey> {
    let (key, _) = entry(kind);
    matches!(key.declaration(), Declaration::Entry(primary) if primary == kind).then_some(key)
}

pub fn selected(key: ProviderKey) -> Option<String> {
    global::<Selection>().with(|choices| choices.0.get(&key).cloned())
}

fn ready(key: ProviderKey, id: &str) -> Option<super::Extension> {
    super::get(id).filter(|extension| {
        extension.enabled
            && extension.ready
            && super::dependencies_available(id)
            && match key.declaration() {
                Declaration::Tab(tab) => extension.manifest().page_tab == Some(tab),
                Declaration::Entry(kind) => extension.manifest().entry_point(kind).is_some(),
            }
    })
}

fn has_entry(extension: &super::Extension, kind: EntryPointKind) -> bool {
    let (_, grants) = entry(kind);
    extension.manifest().entry_point(kind).is_some()
        && grants.iter().all(|grant| extension.granted.contains(grant))
}

pub fn available(key: ProviderKey) -> Option<String> {
    selected(key).filter(|id| {
        ready(key, id).is_some_and(|extension| match key.declaration() {
            Declaration::Tab(_) => true,
            Declaration::Entry(kind) => has_entry(&extension, kind),
        })
    })
}

pub(crate) fn available_entry(kind: EntryPointKind) -> Option<String> {
    let (key, _) = entry(kind);
    selected(key).filter(|id| ready(key, id).is_some_and(|extension| has_entry(&extension, kind)))
}

pub fn choose(key: ProviderKey, id: Option<&str>) -> Result<(), String> {
    if id.is_some_and(|id| ready(key, id).is_none()) {
        return Err("extension is not available for this feature".into());
    }
    let mut choices = global::<Selection>().get_untracked();
    if let Some(id) = id {
        choices.0.insert(key, id.to_owned());
    } else {
        choices.0.remove(&key);
    }
    let body = serde_json::to_string(&choices.0).map_err(|error| error.to_string())?;
    Storage::set_item(KEY, body).map_err(|_| "could not save feature provider")?;
    global::<Selection>().set(choices);
    Ok(())
}

pub fn active(tab: PageTab, id: &str) -> bool {
    from_tab(nav::tab()) == tab
        && nav::open().is_empty()
        && available(ProviderKey::tab(tab)).as_deref() == Some(id)
}

pub(super) fn granted_scope(
    extension: &super::Extension,
    scope: &Scope,
    kind: EntryPointKind,
) -> bool {
    has_entry(extension, kind)
        && matches!(scope,Scope::Feature{route,params} if extension.manifest().entry_point(kind)==Some(route.as_str()) && extension.manifest().route(route,params).is_ok())
}
