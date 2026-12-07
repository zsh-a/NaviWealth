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
    pub const ALL: [Self; 7] = [
        Self::Today,
        Self::Records,
        Self::Assets,
        Self::Review,
        Self::ValuationMaintenance,
        Self::NetWorthSnapshots,
        Self::AssetHistory,
    ];

    pub const fn default_id(self) -> &'static str {
        match self {
            Self::Today => "today-overview",
            Self::Records => "records-overview",
            Self::Assets => "asset-overview",
            Self::Review => "review-overview",
            Self::ValuationMaintenance => "valuation-maintenance",
            Self::NetWorthSnapshots => "recorded-net-worth",
            Self::AssetHistory => "asset-history",
        }
    }

    /// Fresh app-bundled providers replace native local reads. No imported
    /// package receives these grants, and a later manifest cannot expand this
    /// allowlist merely by declaring another permission.
    pub const fn default_grants(self) -> &'static [Permission] {
        use Permission::*;
        match self {
            Self::Today => &[ReadToday, ReadRecords],
            Self::Records => &[ReadRecords],
            Self::Assets => &[
                ReadPortfolio,
                ReadAccountDetails,
                ReadHoldingDetails,
                ReadPortfolioHistory,
            ],
            Self::Review => &[ReadReview],
            Self::ValuationMaintenance => &[ReadValuationRecords],
            Self::NetWorthSnapshots => &[ReadValuationSnapshots],
            Self::AssetHistory => &[ReadAssetHistory],
        }
    }

    pub fn tab(tab: PageTab) -> Self {
        match tab {
            PageTab::Today => Self::Today,
            PageTab::Records => Self::Records,
            PageTab::Assets => Self::Assets,
            PageTab::Review => Self::Review,
        }
    }

    pub fn for_entry(kind: EntryPointKind) -> Self {
        entry(kind).0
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
    Some(global::<Selection>().with(|choices| {
        choices
            .0
            .get(&key)
            .cloned()
            .unwrap_or_else(|| key.default_id().into())
    }))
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
    resolve(key, |id| {
        ready(key, id).is_some_and(|extension| match key.declaration() {
            Declaration::Tab(_) => true,
            Declaration::Entry(kind) => has_entry(&extension, kind),
        })
    })
}

pub(crate) fn available_entry(kind: EntryPointKind) -> Option<String> {
    let (key, _) = entry(kind);
    resolve(key, |id| {
        ready(key, id).is_some_and(|extension| has_entry(&extension, kind))
    })
}

/// Losing an optional provider never selects a native implementation.
/// Keep the configured choice for recovery, but use its bundled replacement
/// when ready. If both are unavailable the shell owns the recovery surface.
fn resolve(key: ProviderKey, usable: impl Fn(&str) -> bool) -> Option<String> {
    let id = selected(key)?;
    if usable(&id) {
        return Some(id);
    }
    let default = key.default_id();
    (id != default && usable(default)).then(|| default.into())
}

pub fn choose(key: ProviderKey, id: Option<&str>) -> Result<(), String> {
    if id.is_some_and(|id| ready(key, id).is_none()) {
        return Err("extension is not available for this feature".into());
    }
    let mut choices = global::<Selection>().get_untracked();
    if let Some(id) = id.filter(|id| *id != key.default_id()) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{db, tasks};
    use navi_extensions::Package;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::{Headless, MemoryStorage};
    use std::rc::Rc;

    #[component]
    fn ProviderPolicyProbe() -> impl IntoElement {
        db::open().unwrap();
        tasks::mark_root();
        let extensions = super::super::stored().unwrap();
        assert_eq!(extensions.len(), 10);
        for key in ProviderKey::ALL {
            let extension = extensions
                .iter()
                .find(|extension| extension.manifest().id == key.default_id())
                .unwrap();
            assert!(extension.enabled);
            assert_eq!(extension.granted, key.default_grants());
            assert_eq!(extension.manifest().permissions, key.default_grants());
        }
        assert!(!super::super::default_install_grant(Permission::ReadToday));
        assert!(!super::super::initial_bundled_grant(
            "today-overview",
            Permission::ModelCalls
        ));

        // The registry distinguishes a stored/checked provider from a ready
        // provider. Exercise its selection policy independently of activation.
        super::super::registry().set(super::super::Registry(extensions));
        assert_eq!(available(ProviderKey::Today), None);
        super::super::registry().update(|r| {
            for extension in &mut r.0 {
                extension.ready = true;
            }
        });
        for key in ProviderKey::ALL {
            assert_eq!(selected(key).as_deref(), Some(key.default_id()));
            assert_eq!(available(key).as_deref(), Some(key.default_id()));
        }
        assert_eq!(
            available_entry(EntryPointKind::AccountDetail).as_deref(),
            Some(ProviderKey::Assets.default_id())
        );

        let package = Package::parse(
            br#"{"format":1,"manifest":{"id":"alternative-assets","name":"Alternative Assets","version":"1","api":"2","slots":["extension-page"],"page_tab":"assets"},"script":"function handle(){return {}}","contracts":[]}"#,
        )
        .unwrap();
        super::super::registry().update(|r| {
            r.0.push(super::super::Extension {
                package: Rc::new(package),
                enabled: true,
                ready: true,
                granted: vec![],
                check_failed: false,
            });
        });
        choose(ProviderKey::Assets, Some("alternative-assets")).unwrap();
        assert_eq!(
            available(ProviderKey::Assets).as_deref(),
            Some("alternative-assets")
        );
        // A tab-only override must never strand a semantic child route.
        assert_eq!(
            available_entry(EntryPointKind::AccountDetail).as_deref(),
            Some(ProviderKey::Assets.default_id())
        );
        super::super::registry().update(|r| r.0.last_mut().unwrap().enabled = false);
        assert_eq!(
            selected(ProviderKey::Assets).as_deref(),
            Some("alternative-assets")
        );
        assert_eq!(
            available(ProviderKey::Assets).as_deref(),
            Some(ProviderKey::Assets.default_id())
        );
        choose(ProviderKey::Assets, None).unwrap();
        assert_eq!(
            selected(ProviderKey::Assets).as_deref(),
            Some(ProviderKey::Assets.default_id())
        );

        // Stored authorizations are final even for trusted defaults. Loading
        // the registry a second time must not revive revoked scopes.
        let id = ProviderKey::Assets.default_id();
        super::super::set_granted(id, Permission::ReadAccountDetails, false).unwrap();
        assert_eq!(available_entry(EntryPointKind::AccountDetail), None);
        assert!(
            super::super::stored()
                .unwrap()
                .iter()
                .find(|ext| ext.manifest().id == id)
                .is_some_and(|ext| !ext.granted.contains(&Permission::ReadAccountDetails))
        );

        // Uninstall is durable, but default recovery still offers the actual
        // bundled package for explicit review. No automatic regrant on review.
        let id = ProviderKey::Today.default_id();
        super::super::uninstall(id, true).unwrap();
        assert_eq!(available(ProviderKey::Today), None);
        assert!(
            !super::super::stored()
                .unwrap()
                .iter()
                .any(|ext| ext.manifest().id == id)
        );
        assert!(
            super::super::recoverable_packages()
                .iter()
                .any(|(candidate, bundled)| candidate == id && bundled.is_some())
        );
        let status = signal("Checking recovery");
        tasks::spawn_app(async move {
            let prepared = super::super::prepare_bundled_recovery(id).await.unwrap();
            assert_eq!(prepared.package().manifest.id, id);
            assert!(prepared.retained_permissions().is_empty());
            assert_eq!(
                prepared.added_permissions(),
                [Permission::ReadToday, Permission::ReadRecords]
            );
            super::super::commit(prepared, vec![Permission::ReadToday])
                .await
                .unwrap();
            assert_eq!(
                super::super::get(id).unwrap().granted,
                [Permission::ReadToday]
            );
            assert_eq!(available(ProviderKey::Today).as_deref(), Some(id));
            assert!(
                !super::super::recoverable_packages()
                    .iter()
                    .any(|(candidate, _)| candidate == id)
            );
            status.set("Default provider policy checked");
        });
        text(move || status.get())
    }

    #[test]
    fn seeded_defaults_overrides_revocation_and_reviewed_recovery() {
        let mut config = EngineConfig::new(Root::of::<ProviderPolicyProbe>());
        let storage = MemoryStorage::new(Vec::new());
        config.storage = Some(storage.clone());
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Default provider policy checked").unwrap();
        assert_eq!(storage.entries().get(KEY).map(String::as_str), Some("{}"));
    }
}
