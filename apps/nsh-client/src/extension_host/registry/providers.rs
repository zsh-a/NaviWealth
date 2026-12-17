//! Owner-selected feature providers. Tabs and independent feature families
//! share one registry; their semantic subroutes resolve the same selection.
use navi_extensions::{EntryPointKind, PageTab, Permission, Scope};
use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::shell::{nav, nav::Tab};

const KEY: &str = crate::infrastructure::kv_key!("extensions.providers");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKey {
    Today,
    Records,
    Assets,
    Review,
    ValuationMaintenance,
    GarminHealth,
}

impl ProviderKey {
    pub const ALL: [Self; 6] = [
        Self::Today,
        Self::Records,
        Self::Assets,
        Self::Review,
        Self::ValuationMaintenance,
        Self::GarminHealth,
    ];

    /// Core features have an offline built-in recovery package. Optional
    /// feature families retain their canonical Store target without seeding it.
    pub const fn is_core(self) -> bool {
        !matches!(self, Self::GarminHealth)
    }

    pub const fn default_id(self) -> &'static str {
        match self {
            Self::Today => "today-overview",
            Self::Records => "records-overview",
            Self::Assets => "asset-overview",
            Self::Review => "review-overview",
            Self::ValuationMaintenance => "valuation-maintenance",
            Self::GarminHealth => "garmin-health",
        }
    }

    /// Required by the canonical provider; inherent only for exact core bundles.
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
                ReadAssetHistory,
                ReadValuationSnapshots,
            ],
            Self::Review => &[ReadReview],
            Self::ValuationMaintenance => &[ReadValuationRecords],
            Self::GarminHealth => &[ReadHealthSeries],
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
            Self::GarminHealth => Declaration::Entry(EntryPointKind::GarminDay),
        }
    }
}

/// The baseline includes non-page capabilities as well as semantic pages.
pub const STATEMENT_IMPORTERS: &str = "statement-importers";

pub fn core_default_grants(id: &str) -> Option<&'static [Permission]> {
    if id == STATEMENT_IMPORTERS {
        return Some(&[Permission::ImportFile]);
    }
    ProviderKey::ALL
        .into_iter()
        .find(|key| key.is_core() && key.default_id() == id)
        .map(ProviderKey::default_grants)
}

pub fn is_core_package(id: &str) -> bool {
    core_default_grants(id).is_some()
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
        ValuationMaintenance | ValuationRecords | CloseVersions | HistoricalRate => {
            (ProviderKey::ValuationMaintenance, &[ReadValuationRecords])
        }
        NetWorthSnapshots | SnapshotDetail => (ProviderKey::Assets, &[ReadValuationSnapshots]),
        AssetHistory | AssetHistoryAt | AssetChanges => (ProviderKey::Assets, &[ReadAssetHistory]),
        GarminDay => (ProviderKey::GarminHealth, &[ReadHealthSeries]),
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

fn ready(key: ProviderKey, id: &str) -> Option<crate::extension_host::Extension> {
    crate::extension_host::get(id).filter(|extension| {
        extension.enabled
            && crate::extension_host::dependencies_available(id)
            && match key.declaration() {
                Declaration::Tab(tab) => extension.manifest().page_tab == Some(tab),
                Declaration::Entry(kind) => extension.manifest().entry_point(kind).is_some(),
            }
    })
}

fn has_entry(extension: &crate::extension_host::Extension, kind: EntryPointKind) -> bool {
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
/// Keep the configured choice for recovery, but use its canonical replacement
/// when installed and ready. The shell owns recovery: offline for core,
/// Store installation for optional feature families.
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

pub(in crate::extension_host) fn granted_scope(
    extension: &crate::extension_host::Extension,
    scope: &Scope,
    kind: EntryPointKind,
) -> bool {
    has_entry(extension, kind)
        && matches!(scope,Scope::Feature{route,params} if extension.manifest().entry_point(kind)==Some(route.as_str()) && extension.manifest().route(route,params).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::{database as db, tasks};
    use navi_extensions::Package;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::{Headless, MemoryStorage};
    use std::rc::Rc;

    #[component]
    fn ProviderPolicyProbe() -> impl IntoElement {
        db::open().unwrap();
        tasks::mark_root();
        let extensions = crate::extension_host::stored().unwrap();
        assert_eq!(extensions.len(), 6);
        let importer = extensions
            .iter()
            .find(|extension| extension.manifest().id == STATEMENT_IMPORTERS)
            .unwrap();
        assert!(importer.enabled);
        assert_eq!(
            importer.granted,
            core_default_grants(STATEMENT_IMPORTERS).unwrap()
        );
        for key in ProviderKey::ALL.into_iter().filter(|key| key.is_core()) {
            let extension = extensions
                .iter()
                .find(|extension| extension.manifest().id == key.default_id())
                .unwrap();
            assert!(extension.enabled);
            assert_eq!(extension.granted, key.default_grants());
            let mut declarations = key.default_grants().to_vec();
            if key == ProviderKey::Today {
                declarations.extend([Permission::AssistantTools, Permission::ModelTasks]);
            }
            if key == ProviderKey::Assets {
                declarations.push(Permission::AssistantTools);
            }
            assert_eq!(extension.manifest().permissions, declarations);
        }
        assert_eq!(
            crate::extension_host::with_db(|c| c.query_row(
                "SELECT count(*) FROM ext_packages",
                [],
                |r| r.get::<_, i64>(0)
            ))
            .unwrap(),
            0
        );
        assert!(!crate::extension_host::default_install_grant(
            Permission::ReadToday
        ));
        crate::extension_host::registry().set(crate::extension_host::Registry(extensions));
        for key in ProviderKey::ALL {
            assert_eq!(selected(key).as_deref(), Some(key.default_id()));
            assert_eq!(
                available(key).as_deref(),
                key.is_core().then_some(key.default_id())
            );
        }
        assert_eq!(
            available_entry(EntryPointKind::AccountDetail).as_deref(),
            Some(ProviderKey::Assets.default_id())
        );

        let package = Package::from_source_json(
            br#"{"manifest":{"id":"alternative-assets","name":"Alternative Assets","version":"1.0.0","api":"4","slots":["extension-page"],"page_tab":"assets"},"script":"export function Page() {}"}"#,
        )
        .unwrap();
        crate::extension_host::registry().update(|r| {
            r.0.push(crate::extension_host::Extension {
                package: Rc::new(package),
                enabled: true,

                granted: vec![],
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
        crate::extension_host::registry().update(|r| r.0.last_mut().unwrap().enabled = false);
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

        // Baseline access follows the shipped code, not a revocable user choice.
        let id = ProviderKey::Assets.default_id();
        let asset = crate::extension_host::get(id).unwrap();
        assert!(
            crate::extension_host::set_grants(&asset, &[Permission::ReadAccountDetails], false)
                .is_err()
        );
        assert_eq!(
            available_entry(EntryPointKind::AccountDetail).as_deref(),
            Some(id)
        );
        db::with(|c| {
            c.execute("UPDATE ext_grants SET granted=0 WHERE ext=?1", [id])
                .unwrap()
        });
        assert!(
            crate::extension_host::stored()
                .unwrap()
                .iter()
                .find(|ext| ext.manifest().id == id)
                .unwrap()
                .granted
                .contains(&Permission::ReadAccountDetails)
        );

        let id = ProviderKey::Today.default_id();
        let status = signal("Checking providers");
        tasks::spawn_app(async move {
            crate::extension_host::set_enabled(id, false).await.unwrap();
            assert_eq!(available(ProviderKey::Today), None);
            assert!(
                !crate::extension_host::stored()
                    .unwrap()
                    .iter()
                    .find(|ext| ext.manifest().id == id)
                    .unwrap()
                    .enabled
            );
            crate::extension_host::set_enabled(id, true).await.unwrap();
            assert_eq!(available(ProviderKey::Today).as_deref(), Some(id));
            // A different signer cannot inherit APK status through a core ID.
            let original = Package::parse(navi_extensions::examples::TODAY_OVERVIEW).unwrap();
            let mut manifest = original.manifest;
            let installed = manifest.version.clone();
            for version in ["0.9.0".to_owned(), format!("{installed}+local")] {
                manifest.version = version;
                let candidate =
                    Package::from_source(manifest.clone(), original.script.clone()).unwrap();
                assert!(
                    crate::extension_host::prepare_package(candidate)
                        .await
                        .is_err()
                );
            }
            manifest.version = "99.0.0".into();
            let candidate = Package::from_source(manifest, original.script).unwrap();
            let prepared = crate::extension_host::prepare_package(candidate)
                .await
                .unwrap();
            assert!(
                prepared
                    .added_permissions()
                    .contains(&Permission::ReadToday)
            );
            crate::extension_host::commit_pairs(prepared, vec![], vec![])
                .await
                .unwrap();
            let replacement = crate::extension_host::get(id).unwrap();
            assert!(!replacement.bundled());
            assert!(!replacement.granted.contains(&Permission::ReadToday));
            // The tab can render its own UI. Its data access is independently gated.
            assert_eq!(available(ProviderKey::Today).as_deref(), Some(id));
            crate::extension_host::uninstall(id, true).unwrap();
            let fallback = crate::extension_host::get(id).unwrap();
            assert!(fallback.bundled());
            assert!(!fallback.enabled);
            crate::extension_host::set_enabled(id, true).await.unwrap();
            assert_eq!(available(ProviderKey::Today).as_deref(), Some(id));

            // Optional packages enter through reviewed installation only.
            let optional = ProviderKey::GarminHealth;
            let id = optional.default_id();
            let package = Package::parse(navi_extensions::examples::GARMIN_HEALTH).unwrap();
            let prepared = crate::extension_host::prepare_package(package)
                .await
                .unwrap();
            crate::extension_host::commit_pairs(
                prepared,
                vec![Permission::ReadHealthSeries],
                Vec::new(),
            )
            .await
            .unwrap();
            assert_eq!(available(optional).as_deref(), Some(id));
            crate::extension_host::set_grants(
                &crate::extension_host::get(id).unwrap(),
                &[Permission::ReadHealthSeries],
                false,
            )
            .unwrap();
            db::with(|connection| {
                connection
                    .execute("INSERT INTO ext_storage VALUES(?1,'{\"owner\":42}')", [id])
                    .unwrap();
            });
            let stored = crate::extension_host::stored().unwrap();
            let installed = stored
                .iter()
                .find(|extension| extension.manifest().id == id)
                .unwrap();
            assert!(installed.enabled);
            assert!(installed.granted.is_empty());
            assert_eq!(available(optional), None);
            assert!(
                db::with(|connection| connection
                    .query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |row| row
                        .get::<_, String>(0),)
                    .unwrap())
                .is_some_and(|body| body == "{\"owner\":42}")
            );
            crate::extension_host::uninstall(id, true).unwrap();
            assert!(
                !crate::extension_host::stored()
                    .unwrap()
                    .iter()
                    .any(|extension| extension.manifest().id == id)
            );
            status.set("Default provider policy checked");
        });
        text(move || status.get())
    }

    #[test]
    fn apk_defaults_overrides_revocation_and_disabling() {
        let mut config = EngineConfig::new(Root::of::<ProviderPolicyProbe>());
        let storage = MemoryStorage::new(Vec::new());
        config.storage = Some(storage.clone());
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Default provider policy checked").unwrap();
        assert_eq!(storage.entries().get(KEY).map(String::as_str), Some("{}"));
    }
}
