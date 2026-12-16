//! The official, independently published extension catalog. The compiled
//! listing is metadata only: executable bytes must come from a verified
//! signed catalog and enter the ordinary owner-reviewed installer lifecycle.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use futures::future::{Either, select};
use navi_extensions::{API_VERSION, MAX_PACKAGE_BYTES, Package, valid_extension_id};
use nsh_core::{
    platform::{HttpCache, HttpRequest},
    prelude::*,
    storage::Storage,
};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::extension_host::Prepared;

const BASE: &str = "https://github.com/zsh-a/NaviWealth/releases/download/extension-store/";
const CACHE: &str = "extension.store.catalog.v2";
const MAX_CATALOG_BYTES: usize = 64 * 1024;
const MAX_ENVELOPE_BYTES: usize = 96 * 1024;
const DEADLINE: Duration = Duration::from_secs(30);
const OFFLINE: &str = include_str!("../../../../../extensions/store-offline.json");

/// Public Store metadata, independent of installed package state.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description_en: String,
    pub description_zh: String,
    pub version: String,
    pub api: String,
    pub min_app_version: String,
    pub dependencies: Vec<String>,
    package: String,
    bytes: usize,
    sha256: String,
    root: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    format: u8,
    issued_at: u64,
    entries: Vec<StoreEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    payload: String,
    signature: String,
}

fn valid_text(value: &str, limit: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= limit
        && !value.chars().any(char::is_control)
}

fn is_core(id: &str) -> bool {
    crate::extension_host::registry::providers::is_core_package(id)
}

fn filename(id: &str, version: &str, sha256: &str) -> String {
    format!("{id}-{}-{sha256}.nshpkg", version.replace('+', "_"))
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn validate_entry(entry: &StoreEntry) -> Result<(), String> {
    if !valid_extension_id(&entry.id)
        || is_core(&entry.id)
        || !valid_text(&entry.name, 40)
        || !matches!(
            entry.category.as_str(),
            "finance" | "health" | "life" | "import"
        )
        || !valid_text(&entry.description_en, 240)
        || !valid_text(&entry.description_zh, 240)
        || entry.version.len() > 40
        || Version::parse(&entry.version).is_err()
        || entry.min_app_version.len() > 40
        || Version::parse(&entry.min_app_version).is_err()
        || entry.api.is_empty()
        || entry.api.len() > 5
        || !entry.api.bytes().all(|b| b.is_ascii_digit())
        || entry.dependencies.len() > 8
        || entry.dependencies.windows(2).any(|pair| pair[0] >= pair[1])
        || entry
            .dependencies
            .iter()
            .any(|id| id == &entry.id || !valid_extension_id(id))
        || STANDARD
            .decode(&entry.root)
            .ok()
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .and_then(|bytes| VerifyingKey::from_bytes(&bytes).ok())
            .is_none_or(|key| key.is_weak())
        || entry.bytes == 0
        || entry.bytes > MAX_PACKAGE_BYTES
        || entry.sha256.len() != 64
        || !entry
            .sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || entry.package != filename(&entry.id, &entry.version, &entry.sha256)
    {
        return Err("Invalid extension Store entry".into());
    }
    Ok(())
}

fn parse_catalog(raw: &[u8]) -> Result<Catalog, String> {
    if raw.len() > MAX_CATALOG_BYTES {
        return Err("Store catalog exceeds its size limit".into());
    }
    let catalog: Catalog =
        serde_json::from_slice(raw).map_err(|_| "Invalid extension Store catalog")?;
    if catalog.format != 2 || catalog.entries.is_empty() || catalog.entries.len() > 64 {
        return Err("Unsupported extension Store catalog".into());
    }
    let mut ids = BTreeSet::new();
    for entry in &catalog.entries {
        validate_entry(entry)?;
        if !ids.insert(entry.id.as_str()) {
            return Err("Duplicate extension Store identity".into());
        }
    }
    // Independently reject cycles or missing dependencies before showing a plan.
    for entry in &catalog.entries {
        plan(&catalog.entries, &entry.id, &BTreeMap::new(), false)?;
    }
    Ok(catalog)
}

fn pinned_key() -> Result<VerifyingKey, String> {
    let raw = option_env!("NW_EXTENSION_STORE_PUBLIC_KEY")
        .filter(|value| !value.is_empty())
        .ok_or("This build has no official Store signing key configured")?;
    let bytes = STANDARD
        .decode(raw)
        .map_err(|_| "Invalid official Store public key")?;
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "Invalid official Store public key")?;
    let key = VerifyingKey::from_bytes(&bytes).map_err(|_| "Invalid official Store public key")?;
    if key.is_weak() {
        return Err("Invalid official Store public key".into());
    }
    Ok(key)
}

pub fn is_configured() -> bool {
    pinned_key().is_ok()
}

fn verify_catalog(raw: &[u8], key: &VerifyingKey) -> Result<Catalog, String> {
    if raw.len() > MAX_ENVELOPE_BYTES {
        return Err("Signed Store catalog exceeds its size limit".into());
    }
    let envelope: Envelope =
        serde_json::from_slice(raw).map_err(|_| "Invalid signed Store catalog")?;
    let payload = STANDARD
        .decode(envelope.payload)
        .map_err(|_| "Invalid signed Store payload")?;
    let signature = STANDARD
        .decode(envelope.signature)
        .map_err(|_| "Invalid Store signature")?;
    let signature = Signature::from_slice(&signature).map_err(|_| "Invalid Store signature")?;
    if payload.len() > MAX_CATALOG_BYTES || key.verify_strict(&payload, &signature).is_err() {
        return Err("Store catalog signature could not be verified".into());
    }
    let catalog = parse_catalog(&payload)?;
    if catalog.issued_at == 0 {
        return Err("Store catalog has no publication revision".into());
    }
    Ok(catalog)
}

fn newer(offered: &str, installed: &str) -> Result<bool, String> {
    let offered = Version::parse(offered).map_err(|_| "Invalid Store version")?;
    let installed = Version::parse(installed)
        .map_err(|_| "Installed version is not semantic; use a reviewed file import")?;
    Ok(offered.cmp_precedence(&installed).is_gt())
}

fn accept_catalog(current: Option<&Catalog>, offered: &Catalog) -> Result<(), String> {
    let Some(current) = current else {
        return Ok(());
    };
    if offered.issued_at < current.issued_at
        || (offered.issued_at == current.issued_at && offered != current)
    {
        return Err("Store catalog publication is stale or conflicting".into());
    }
    for old in &current.entries {
        if let Some(next) = offered.entries.iter().find(|entry| entry.id == old.id)
            && ((next.version != old.version && !newer(&next.version, &old.version)?)
                || (next.version == old.version
                    && (next.sha256 != old.sha256 || next.root != old.root)))
        {
            return Err("Store package version regressed or its immutable content changed".into());
        }
    }
    Ok(())
}

fn offline() -> &'static Catalog {
    static OFFLINE_CATALOG: OnceLock<Catalog> = OnceLock::new();
    OFFLINE_CATALOG
        .get_or_init(|| parse_catalog(OFFLINE.as_bytes()).expect("generated offline Store catalog"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    verified: Option<Catalog>,
    generation: u64,
}

impl Default for State {
    fn default() -> Self {
        // The cached envelope is never trusted just because it lives in local
        // preferences. Verify again on load with this build's actual pin.
        let verified = pinned_key().ok().and_then(|key| {
            Storage::get_item(CACHE).and_then(|raw| verify_catalog(raw.as_bytes(), &key).ok())
        });
        Self {
            verified,
            generation: 0,
        }
    }
}

fn state() -> Signal<State> {
    global::<State>()
}

// Retired official listings must not reappear from an older signed directory.
fn curated(catalog: &Catalog) -> Vec<StoreEntry> {
    let mut unavailable = BTreeSet::from(["budget-spending", "caffeine", "supplement-tracker"]);
    loop {
        let before = unavailable.len();
        for entry in &catalog.entries {
            if entry
                .dependencies
                .iter()
                .any(|id| unavailable.contains(id.as_str()))
            {
                unavailable.insert(&entry.id);
            }
        }
        if unavailable.len() == before {
            break;
        }
    }
    catalog
        .entries
        .iter()
        .filter(|entry| !unavailable.contains(entry.id.as_str()))
        .cloned()
        .collect()
}

pub fn entries() -> Vec<StoreEntry> {
    state().with(|state| curated(state.verified.as_ref().unwrap_or_else(|| offline())))
}

pub fn entry(id: &str) -> Option<StoreEntry> {
    entries().into_iter().find(|entry| entry.id == id)
}

async fn download(asset: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    // Asset names come only from the fixed catalog or validated content-addressed
    // entries. GitHub redirects to its public asset CDN; requests carry no data
    // from the ledger, extension storage, model accounts, or credentials.
    let request = HttpRequest::get(format!("{BASE}{asset}")).cache(HttpCache::NoStore);
    let response = match select(Box::pin(fetch(request)), Box::pin(timer(DEADLINE))).await {
        Either::Left((response, _)) => {
            response.map_err(|_| "Cannot reach the official extension Store")?
        }
        Either::Right(_) => return Err("Extension Store download timed out".into()),
    };
    if response.status() != 200 {
        return Err(format!(
            "{} (HTTP {})",
            crate::i18n::catalog::copy("Extension Store download failed", "扩展商店下载失败"),
            response.status()
        ));
    }
    if response.body.is_empty() || response.body.len() > max_bytes {
        return Err("Extension Store response exceeds its size limit or is empty".into());
    }
    Ok(response.body)
}

/// Owner-initiated refresh only; failure leaves the last verified catalog (or
/// bundled metadata) readable and does not change installed packages.
pub async fn refresh() -> Result<(), String> {
    let key = pinned_key().map_err(|reason| {
        use crate::i18n::catalog::copy;
        if option_env!("NW_EXTENSION_STORE_PUBLIC_KEY").is_none_or(str::is_empty) {
            copy(
                "This build has no official Store signing key configured",
                "当前版本尚未配置官方扩展商店签名公钥",
            )
            .into()
        } else {
            reason
        }
    })?;
    let generation = state().with_untracked(|s| s.generation.wrapping_add(1));
    state().update(|s| s.generation = generation);
    let raw = download("catalog.json", MAX_ENVELOPE_BYTES).await?;
    let catalog = verify_catalog(&raw, &key)?;
    if state().with_untracked(|s| s.generation != generation) {
        return Err("A newer Store refresh superseded this one".into());
    }
    state().with_untracked(|s| accept_catalog(s.verified.as_ref(), &catalog))?;
    let signed = String::from_utf8(raw).map_err(|_| "Invalid Store catalog encoding")?;
    // Persist the signed high-water revision before accepting it in memory.
    Storage::set_item(CACHE, signed).map_err(|_| "Could not cache the verified Store catalog")?;
    state().update(|s| s.verified = Some(catalog));
    Ok(())
}

pub fn compatible(entry: &StoreEntry) -> bool {
    entry.api == API_VERSION
        && Version::parse(env!("CARGO_PKG_VERSION"))
            .ok()
            .zip(Version::parse(&entry.min_app_version).ok())
            .is_some_and(|(app, required)| !app.cmp_precedence(&required).is_lt())
}

fn ensure_compatible(entry: &StoreEntry) -> Result<(), String> {
    if !compatible(entry) {
        return Err(format!(
            "{} requires NaviWealth {} and host API {}",
            entry.name, entry.min_app_version, entry.api
        ));
    }
    Ok(())
}

fn installed_versions() -> BTreeMap<String, String> {
    crate::extension_host::installed()
        .into_iter()
        .map(|extension| {
            (
                extension.manifest().id.clone(),
                extension.manifest().version.clone(),
            )
        })
        .collect()
}

// `check_install` is false when validating the raw catalog graph; this keeps
// future API/minimum-app entries visible even if this build cannot install them.
fn plan(
    entries: &[StoreEntry],
    root: &str,
    installed: &BTreeMap<String, String>,
    check_install: bool,
) -> Result<Vec<StoreEntry>, String> {
    struct Planner<'a> {
        entries: &'a [StoreEntry],
        installed: &'a BTreeMap<String, String>,
        visiting: BTreeSet<String>,
        done: BTreeSet<String>,
        result: Vec<StoreEntry>,
        check_install: bool,
    }
    impl Planner<'_> {
        fn visit(&mut self, id: &str, target: bool) -> Result<(), String> {
            if self.done.contains(id) || (!target && self.installed.contains_key(id)) {
                return Ok(());
            }
            if !target && is_core(id) {
                return if self.check_install {
                    Err(format!("Required core extension is missing: {id}"))
                } else {
                    Ok(())
                };
            }
            if !self.visiting.insert(id.to_owned()) {
                return Err("Extension Store dependency cycle".into());
            }
            let entry = self
                .entries
                .iter()
                .find(|entry| entry.id == id)
                .cloned()
                .ok_or_else(|| format!("Required extension is not available in the Store: {id}"))?;
            if self.check_install {
                ensure_compatible(&entry)?;
                if let Some(current) = self.installed.get(id)
                    && !newer(&entry.version, current)?
                {
                    return Err("This extension is already at this version or newer".into());
                }
            }
            for dependency in &entry.dependencies {
                self.visit(dependency, false)?;
            }
            self.visiting.remove(id);
            self.done.insert(id.into());
            self.result.push(entry);
            Ok(())
        }
    }
    let mut planner = Planner {
        entries,
        installed,
        visiting: BTreeSet::new(),
        done: BTreeSet::new(),
        result: Vec::new(),
        check_install,
    };
    planner.visit(root, true)?;
    Ok(planner.result)
}

/// Dependency-first plan for an explicit review of each new package. Existing
/// dependencies are left installed as-is, including any disabled state/grants.
pub fn install_plan(id: &str) -> Result<Vec<StoreEntry>, String> {
    plan(&entries(), id, &installed_versions(), true)
}

pub fn update_available(id: &str) -> bool {
    entry(id).is_some_and(|entry| {
        compatible(&entry)
            && crate::extension_host::get(id).is_some_and(|installed| {
                newer(&entry.version, &installed.manifest().version).unwrap_or(false)
            })
    })
}

fn verify_package(entry: &StoreEntry, bytes: &[u8]) -> Result<Package, String> {
    if bytes.len() != entry.bytes || digest(bytes) != entry.sha256 {
        return Err("Store package does not match its signed size and digest".into());
    }
    let package = Package::parse_with_root(bytes, &entry.root)?;
    let manifest = &package.manifest;
    let mut dependencies: Vec<_> = manifest
        .dependencies
        .iter()
        .map(|dep| dep.provider.as_str())
        .collect();
    dependencies.sort_unstable();
    if manifest.id != entry.id
        || manifest.version != entry.version
        || manifest.api != entry.api
        || manifest.name != entry.name
        || dependencies != entry.dependencies
    {
        return Err("Store package metadata does not match the signed catalog".into());
    }
    Ok(package)
}

/// Fetch an exact verified revision and pass it to the same metadata, grant,
/// dependency, version and atomic commit workflow as a picked NSH package.
pub async fn prepare(id: &str) -> Result<Prepared, String> {
    if state().with_untracked(|s| s.verified.is_none()) {
        refresh().await?;
    }
    let verified_entry = || {
        state().with_untracked(|s| {
            s.verified
                .as_ref()
                .and_then(|catalog| curated(catalog).into_iter().find(|entry| entry.id == id))
        })
    };
    let entry = verified_entry().ok_or("The extension is not in the verified Store catalog")?;
    ensure_compatible(&entry)?;
    let install_allowed = || -> Result<(), String> {
        if let Some(installed) = crate::extension_host::get(id)
            && !newer(&entry.version, &installed.manifest().version)?
        {
            return Err("This extension is already at this version or newer".into());
        }
        if let Some(missing) = entry
            .dependencies
            .iter()
            .find(|dep| crate::extension_host::get(dep).is_none())
        {
            return Err(format!(
                "Install dependency {missing} before reviewing this extension"
            ));
        }
        Ok(())
    };
    install_allowed()?;
    let revisions: Vec<_> = std::iter::once(id)
        .chain(entry.dependencies.iter().map(String::as_str))
        .map(|id| (id, crate::extension_host::revision(id)))
        .collect();
    let bytes = download(&entry.package, entry.bytes).await?;
    if revisions
        .iter()
        .any(|(id, before)| crate::extension_host::revision(id) != *before)
    {
        return Err("Extension or dependency changed during download; review again".into());
    }
    if verified_entry().as_ref() != Some(&entry) {
        return Err("The Store revision changed; review it again".into());
    }
    let package = verify_package(&entry, &bytes)?;
    install_allowed()?;
    crate::extension_host::prepare_package(package).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::{Value, json};

    const EVENTS: &[u8] =
        include_bytes!("../../../../../crates/navi-extensions/examples/events.nshpkg");
    const SUBS: &[u8] =
        include_bytes!("../../../../../crates/navi-extensions/examples/subs.nshpkg");

    fn signed(payload: &[u8], key: &SigningKey) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "payload": STANDARD.encode(payload),
            "signature": STANDARD.encode(key.sign(payload).to_bytes()),
        }))
        .unwrap()
    }

    fn public_catalog() -> Value {
        let mut value: Value = serde_json::from_str(OFFLINE).unwrap();
        value["issued_at"] = json!(1_800_000_000_000u64);
        value
    }

    #[test]
    fn offline_inventory_contains_only_optional_metadata_and_matches_core_partition() {
        let catalog = offline();
        assert_eq!(catalog.entries.len(), 5);
        assert_eq!(catalog.issued_at, 0);
        let core: BTreeSet<_> = navi_extensions::examples::BUILT_INS
            .iter()
            .map(|bytes| Package::parse(bytes).unwrap().manifest.id)
            .collect();
        let providers: BTreeSet<_> = crate::extension_host::registry::providers::ProviderKey::ALL
            .into_iter()
            .filter(|key| key.is_core())
            .map(|key| key.default_id().to_owned())
            .chain(std::iter::once(
                crate::extension_host::registry::providers::STATEMENT_IMPORTERS.to_owned(),
            ))
            .collect();
        assert_eq!(core, providers);
        assert_eq!(core.len(), 6);
        assert!(catalog.entries.iter().all(|item| !core.contains(&item.id)));
        assert_eq!(
            catalog
                .entries
                .iter()
                .map(|entry| entry.id.as_str())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["afu-wl-scale", "ccb", "events", "garmin-health", "subs"])
        );
        let data: Value = serde_json::from_str(OFFLINE).unwrap();
        assert!(
            data["entries"]
                .as_array()
                .unwrap()
                .iter()
                .all(|entry| entry.get("script").is_none())
        );
    }

    #[test]
    fn signed_catalog_is_verified_over_exact_payload_and_rejects_malformed_metadata() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let value = public_catalog();
        let payload = serde_json::to_vec(&value).unwrap();
        let envelope = signed(&payload, &key);
        let valid = verify_catalog(&envelope, &key.verifying_key()).unwrap();
        assert_eq!(valid.entries, offline().entries);
        let mut tampered: Value = serde_json::from_slice(&envelope).unwrap();
        let mut different = payload.clone();
        different.push(b' ');
        tampered["payload"] = json!(STANDARD.encode(different));
        assert!(
            verify_catalog(
                &serde_json::to_vec(&tampered).unwrap(),
                &key.verifying_key()
            )
            .is_err()
        );
        assert!(
            verify_catalog(&envelope, &SigningKey::from_bytes(&[8; 32]).verifying_key()).is_err()
        );
        assert!(verify_catalog(&vec![b' '; MAX_ENVELOPE_BYTES + 1], &key.verifying_key()).is_err());

        let mut bad = value.clone();
        bad["entries"][0]["package"] = json!("../../unsafe.nshpkg");
        assert!(
            verify_catalog(
                &signed(&serde_json::to_vec(&bad).unwrap(), &key),
                &key.verifying_key()
            )
            .is_err()
        );
        let mut bad = value.clone();
        bad["entries"][1] = bad["entries"][0].clone();
        assert!(
            verify_catalog(
                &signed(&serde_json::to_vec(&bad).unwrap(), &key),
                &key.verifying_key()
            )
            .is_err()
        );
        let mut bad = value;
        bad["issued_at"] = json!(0);
        assert!(
            verify_catalog(
                &signed(&serde_json::to_vec(&bad).unwrap(), &key),
                &key.verifying_key()
            )
            .is_err()
        );
    }

    #[test]
    fn catalog_version_and_package_content_are_monotonic() {
        let current = parse_catalog(&serde_json::to_vec(&public_catalog()).unwrap()).unwrap();
        let mut next = current.clone();
        assert!(accept_catalog(Some(&current), &next).is_ok());
        next.issued_at -= 1;
        assert!(accept_catalog(Some(&current), &next).is_err());
        next.issued_at = current.issued_at + 1;
        next.entries[0].version = "1.0.0".into();
        assert!(accept_catalog(Some(&current), &next).is_err());
        next.entries[0].version = current.entries[0].version.clone();
        next.entries[0].sha256 = "0".repeat(64);
        assert!(accept_catalog(Some(&current), &next).is_err());
        next.entries[0].version = "3.0.0".into();
        assert!(accept_catalog(Some(&current), &next).is_ok());
    }

    #[test]
    fn dependency_plan_is_ordered_and_never_reinstalls_an_existing_dependency() {
        let mut catalog = offline().clone();
        catalog
            .entries
            .iter_mut()
            .find(|entry| entry.id == "subs")
            .unwrap()
            .dependencies = vec!["events".into()];
        let installed = BTreeMap::new();
        let tracking = catalog.entries.iter().find(|e| e.id == "events").unwrap();
        let current = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
        let required = Version::parse(&tracking.min_app_version).unwrap();
        assert_eq!(
            plan(&catalog.entries, "subs", &installed, true).is_ok(),
            current >= required,
            "the shipping catalog must enforce the tracking dependency's minimum host"
        );
        // Exercise installation order with a dependency targeting this test host.
        catalog
            .entries
            .iter_mut()
            .find(|e| e.id == "events")
            .unwrap()
            .min_app_version = current.to_string();
        let ids =
            |items: Vec<StoreEntry>| items.into_iter().map(|entry| entry.id).collect::<Vec<_>>();
        assert_eq!(
            ids(plan(&catalog.entries, "subs", &installed, true).unwrap()),
            ["events", "subs"]
        );
        let version = |id: &str| {
            catalog
                .entries
                .iter()
                .find(|entry| entry.id == id)
                .unwrap()
                .version
                .clone()
        };
        let mut installed = BTreeMap::from([("events".into(), version("events"))]);
        assert_eq!(
            ids(plan(&catalog.entries, "subs", &installed, true).unwrap()),
            ["subs"]
        );
        installed.insert("subs".into(), "1.0.0".into());
        assert_eq!(
            ids(plan(&catalog.entries, "subs", &installed, true).unwrap()),
            ["subs"]
        );
        installed.insert("subs".into(), version("subs"));
        assert!(plan(&catalog.entries, "subs", &installed, true).is_err());
        installed.insert("subs".into(), "3.0.0".into());
        assert!(plan(&catalog.entries, "subs", &installed, true).is_err());
        let mut invalid = catalog.entries.clone();
        invalid
            .iter_mut()
            .find(|entry| entry.id == "events")
            .unwrap()
            .dependencies = vec!["subs".into()];
        assert!(plan(&invalid, "subs", &BTreeMap::new(), false).is_err());
        invalid
            .iter_mut()
            .find(|entry| entry.id == "events")
            .unwrap()
            .dependencies = vec!["missing".into()];
        assert!(plan(&invalid, "subs", &BTreeMap::new(), false).is_err());
    }

    #[test]
    fn older_signed_directory_cannot_restore_retired_listings() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let mut value = public_catalog();
        let entries = value["entries"].as_array_mut().unwrap();
        let mut retired = entries[0].clone();
        retired["id"] = json!("caffeine");
        retired["package"] = json!(filename(
            "caffeine",
            retired["version"].as_str().unwrap(),
            retired["sha256"].as_str().unwrap()
        ));
        entries.push(retired);
        let mut dependent = entries[0].clone();
        dependent["id"] = json!("dependent-example");
        dependent["package"] = json!(filename(
            "dependent-example",
            dependent["version"].as_str().unwrap(),
            dependent["sha256"].as_str().unwrap()
        ));
        dependent["dependencies"] = json!(["caffeine"]);
        entries.push(dependent);
        let verified = verify_catalog(
            &signed(&serde_json::to_vec(&value).unwrap(), &key),
            &key.verifying_key(),
        )
        .unwrap();
        assert_eq!(verified.entries.len(), offline().entries.len() + 2);
        assert_eq!(curated(&verified), offline().entries);
    }

    #[test]
    fn package_bytes_bind_size_digest_identity_and_dependencies_before_review() {
        let events = offline()
            .entries
            .iter()
            .find(|entry| entry.id == "events")
            .unwrap();
        let subs = offline()
            .entries
            .iter()
            .find(|entry| entry.id == "subs")
            .unwrap();
        assert!(verify_package(events, EVENTS).is_ok());
        assert!(verify_package(subs, SUBS).is_ok());
        let mut tampered = EVENTS.to_vec();
        tampered[0] ^= 1;
        assert!(verify_package(events, &tampered).is_err());
        assert!(verify_package(events, &EVENTS[..EVENTS.len() - 1]).is_err());
        let mut wrong_id = subs.clone();
        wrong_id.bytes = EVENTS.len();
        wrong_id.sha256 = digest(EVENTS);
        assert!(verify_package(&wrong_id, EVENTS).is_err());
        let mut wrong_root = subs.clone();
        wrong_root.root = events.root.clone();
        assert!(verify_package(&wrong_root, SUBS).is_err());
        let mut wrong_dep = subs.clone();
        wrong_dep.dependencies.push("events".into());
        assert!(verify_package(&wrong_dep, SUBS).is_err());
    }
}
