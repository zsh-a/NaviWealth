//! NSH signed module delivery. The host owns the domain manifest; NSH owns the
//! file format, certificate chain, signature and file integrity.
use crate::Manifest;
use base64::{Engine, engine::general_purpose::STANDARD};
use nsh_package::{App, Certificate, Contents, PublicKey, SecretKey, TrustStore};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_PACKAGE_BYTES: usize = 256 * 1024;
const MANIFEST_ASSET: &str = "extension.json";
const APP_PREFIX: &str = "io.naviwealth.extension.";

/// Inert authoring input, not an installable file format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleSource {
    pub manifest: Manifest,
    pub script: String,
}

impl ModuleSource {
    fn validate(&self) -> Result<(), String> {
        self.manifest.check().map_err(|error| error.to_string())?;
        let manifest = &self.manifest;
        let executable = !manifest.slots.is_empty()
            || manifest.importer.is_some()
            || manifest.statement_enricher
            || manifest.import_committed
            || !manifest.tools.is_empty()
            || !manifest.subscriptions.is_empty()
            || !manifest.services.is_empty()
            || manifest.integration.is_some();
        if executable == self.script.trim().is_empty() {
            return Err("compiled module is required for executable declarations only".into());
        }
        // The complete signed installer is the budget, including its manifest
        // and certificates. Bound raw source before handing it to the encoder.
        if self.script.len() > MAX_PACKAGE_BYTES {
            return Err("module source over 256 KB".into());
        }
        Ok(())
    }
}

/// Exact signed NSH bytes plus the public root used to verify them. The root
/// is selected by the host (bundled, authenticated Store, or owner import).
/// SQLite and encrypted backups retain this pair, never unsigned module text.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub manifest: Manifest,
    pub script: String,
    manifest_json: serde_json::Value,
    root: String,
    bytes: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredPackage {
    root: String,
    package: String,
}

impl Serialize for Package {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.validate().map_err(serde::ser::Error::custom)?;
        StoredPackage {
            root: self.root.clone(),
            package: STANDARD.encode(&self.bytes),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Package {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let stored = StoredPackage::deserialize(deserializer)?;
        if stored.package.len() > MAX_PACKAGE_BYTES.div_ceil(3) * 4 {
            return Err(serde::de::Error::custom("package over 256 KB"));
        }
        let bytes = STANDARD
            .decode(stored.package)
            .map_err(serde::de::Error::custom)?;
        Self::parse_with_root(&bytes, &stored.root).map_err(serde::de::Error::custom)
    }
}

pub(crate) fn bundled_roots() -> &'static BTreeMap<String, String> {
    static ROOTS: std::sync::OnceLock<BTreeMap<String, String>> = std::sync::OnceLock::new();
    ROOTS.get_or_init(|| {
        serde_json::from_str(include_str!("../examples/roots.json"))
            .expect("generated extension roots")
    })
}

impl Package {
    /// Verify a package using the roots shipped with this build. The Store and
    /// external file picker supply their independently authorized roots.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        for root in bundled_roots().values() {
            if let Ok(package) = Self::parse_with_root(bytes, root) {
                return Ok(package);
            }
        }
        Err("package is not signed by a bundled extension root".into())
    }

    pub fn parse_with_root(bytes: &[u8], root: &str) -> Result<Self, String> {
        let VerifiedModule {
            root,
            manifest_bytes,
            script,
            ..
        } = verify_module(bytes, root)?;
        let source = ModuleSource {
            manifest: serde_json::from_slice(&manifest_bytes).map_err(|error| error.to_string())?,
            script,
        };
        let manifest_json =
            serde_json::from_slice(&manifest_bytes).map_err(|error| error.to_string())?;
        source.validate()?;
        Ok(Self {
            manifest: source.manifest,
            script: source.script,
            manifest_json,
            root,
            bytes: bytes.to_vec(),
        })
    }

    /// Build tools can replace a signed predecessor even when its page
    /// contract is no longer installable. This never returns executable code.
    pub fn precedes(bytes: &[u8], root: &str, id: &str, version: &str) -> Result<bool, String> {
        let installed = verify_module(bytes, root)?.identity;
        if installed.id != id {
            return Err("installer identity does not match the requested extension".into());
        }
        newer(version, &installed.version)
    }

    pub fn decode(body: &str) -> Result<Self, String> {
        serde_json::from_str(body).map_err(|error| error.to_string())
    }

    /// A stored installer must match the namespace it would control.
    pub fn decode_for(body: &str, id: &str) -> Result<Self, String> {
        let package = Self::decode(body)?;
        if package.manifest.id != id {
            return Err("package identity does not match namespace".into());
        }
        Ok(package)
    }

    pub fn encode(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| error.to_string())
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn manifest_json(&self) -> &serde_json::Value {
        &self.manifest_json
    }

    pub fn root(&self) -> &str {
        &self.root
    }

    fn validate(&self) -> Result<(), String> {
        let verified = Self::parse_with_root(&self.bytes, &self.root)?;
        if self.manifest != verified.manifest || self.script != verified.script {
            return Err("module differs from its signed contents".into());
        }
        Ok(())
    }

    /// Local, inert source authoring (including assistant proposals). Signing
    /// does not grant access or install anything; the normal owner review does.
    pub fn from_source_json(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_PACKAGE_BYTES {
            return Err("module source over 256 KB".into());
        }
        let source: ModuleSource =
            serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        Self::from_source(source.manifest, source.script)
    }

    pub fn from_source(manifest: Manifest, script: String) -> Result<Self, String> {
        let source = ModuleSource { manifest, script };
        source.validate()?;
        let root = SecretKey::generate().map_err(|error| error.to_string())?;
        let release = SecretKey::generate().map_err(|error| error.to_string())?;
        let certificate = nsh_package::certify(
            &root,
            &release.public(),
            &[format!("{APP_PREFIX}*")],
            0,
            u64::MAX,
        );
        let bytes = build_package(
            &serde_json::to_vec(&source.manifest).map_err(|error| error.to_string())?,
            &source.script,
            &release,
            &certificate,
        )?;
        Self::parse_with_root(&bytes, &root.public().to_base64())
    }
}

// NSH 0.11 compresses signed installers. Bound the complete raw envelope
// before verification allocates its payload, as well as the transported bytes.
fn check_package_size(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_PACKAGE_BYTES
        || nsh_package::raw_size(bytes).map_err(|error| error.to_string())?
            > MAX_PACKAGE_BYTES as u64
    {
        return Err("package over 256 KB".into());
    }
    Ok(())
}

#[derive(Deserialize)]
struct Identity {
    id: String,
    name: String,
    version: String,
}

struct VerifiedModule {
    root: String,
    manifest_bytes: Vec<u8>,
    identity: Identity,
    script: String,
}

/// Verify the signed envelope and raw business-manifest identity separately
/// from the active host's capability contract.
fn verify_module(bytes: &[u8], root: &str) -> Result<VerifiedModule, String> {
    check_package_size(bytes)?;
    let root = PublicKey::from_base64(root).map_err(|error| error.to_string())?;
    let mut trust = TrustStore::new();
    trust.add_root(root);
    // Native modules enter the existing application as ES module source,
    // not an independently mounted app bundle. Never consume app bytecode.
    let verified = trust.verify(bytes, "").map_err(|error| error.to_string())?;
    if verified.extension.is_some() {
        return Err("expected a named module, not an NSH launch extension".into());
    }
    nsh_package::HostProfile::new(nsh_package::RUNTIME_VERSION)
        .check(&verified.requirements)
        .map_err(|error| error.to_string())?;
    if verified.capabilities.is_some() {
        return Err("native extension capabilities belong in the domain manifest".into());
    }
    let [(path, manifest)] = verified.assets.as_slice() else {
        return Err("native extension must contain exactly extension.json".into());
    };
    if path != MANIFEST_ASSET {
        return Err("native extension is missing extension.json".into());
    }
    // Parse identity directly from the signed bytes; duplicate JSON identity
    // fields must not be silently collapsed through a Value intermediary.
    let identity: Identity = serde_json::from_slice(manifest).map_err(|error| error.to_string())?;
    if !crate::valid_extension_id(&identity.id)
        || verified.app.id != format!("{APP_PREFIX}{}", identity.id)
        || verified.app.name != identity.name
        || verified.app.version != identity.version
    {
        return Err("signed NSH identity does not match the extension manifest".into());
    }
    Ok(VerifiedModule {
        root: root.to_base64(),
        manifest_bytes: manifest.to_vec(),
        identity,
        script: verified.source,
    })
}

/// The three release components map to NSH's 60-bit build number.
/// Prerelease precedence is decided by SemVer, never by this number.
pub fn package_version(value: &str) -> Result<semver::Version, String> {
    if value.len() > 40 {
        return Err("extension version exceeds 40 bytes".into());
    }
    let v =
        semver::Version::parse(value).map_err(|_| "expected an exact SemVer extension version")?;
    if v.major.max(v.minor).max(v.patch) >= 1 << 20 {
        return Err("version component exceeds NSH build numbering range".into());
    }
    Ok(v)
}

pub fn newer(offered: &str, installed: &str) -> Result<bool, String> {
    Ok(package_version(offered)?
        .cmp_precedence(&package_version(installed)?)
        .is_gt())
}

#[test]
fn updates_require_strict_semver_precedence() {
    for invalid in ["1", "v1.0.0", "1.0", "1.0.0-01", "0.1048576.0"] {
        assert!(package_version(invalid).is_err());
    }
    assert!(newer("1.0.0-rc.10", "1.0.0-rc.2").unwrap());
    assert!(newer("1.0.0", "1.0.0-rc.10").unwrap());
    for other in ["0.99.0", "1.0.0", "1.0.0+build.1"] {
        assert!(!newer(other, "1.0.0").unwrap());
    }
}

/// Build a native named module using the official NSH signed package encoder.
/// Build numbers follow the numeric release components.
pub fn build_package(
    manifest_bytes: &[u8],
    script: &str,
    key: &SecretKey,
    certificate: &Certificate,
) -> Result<Vec<u8>, String> {
    let source = ModuleSource {
        manifest: serde_json::from_slice(manifest_bytes).map_err(|error| error.to_string())?,
        script: script.into(),
    };
    source.validate()?;
    let manifest = &source.manifest;
    let version = package_version(&manifest.version)?;
    let build = (version.major << 40) | (version.minor << 20) | version.patch;
    let contents = Contents::new(
        App {
            id: format!("{APP_PREFIX}{}", manifest.id),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            build: build.max(1),
        },
        source.script,
    )
    .asset(MANIFEST_ASSET, manifest_bytes.to_vec())
    .min_runtime(nsh_package::RUNTIME_VERSION);
    let bytes =
        nsh_package::build(&contents, key, certificate).map_err(|error| error.to_string())?;
    check_package_size(&bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> ModuleSource {
        serde_json::from_str(r#"{"manifest":{"id":"probe","name":"Probe","version":"1.2.3","api":"4","slots":["extension-page"]},"script":"export function Page(){return null;}"}"#).unwrap()
    }

    #[test]
    fn a_module_can_use_the_remaining_signed_package_budget() {
        let ModuleSource { manifest, script } = source();
        let script = format!("{script}//{}", "a".repeat(160 * 1024));
        let package = Package::from_source(manifest.clone(), script.clone()).unwrap();
        assert_eq!(
            Package::parse_with_root(package.bytes(), package.root())
                .unwrap()
                .script,
            script
        );
        // Even a script that fits by itself must leave room for the envelope.
        assert!(Package::from_source(manifest, "a".repeat(MAX_PACKAGE_BYTES)).is_err());
    }

    #[test]
    fn signed_module_verification_and_storage_are_exact() {
        let ModuleSource { manifest, script } = source();
        let package = Package::from_source(manifest, script).unwrap();
        assert!(package.bytes().starts_with(b"NSHP"));
        assert_eq!(
            Package::decode(&package.encode().unwrap()).unwrap(),
            package
        );
        assert_eq!(
            Package::parse_with_root(package.bytes(), package.root()).unwrap(),
            package
        );
        let mut changed = package.bytes().to_vec();
        *changed.last_mut().unwrap() ^= 1;
        assert!(Package::parse_with_root(&changed, package.root()).is_err());
        let unrelated = SecretKey::generate().unwrap().public().to_base64();
        assert!(Package::parse_with_root(package.bytes(), &unrelated).is_err());
        assert!(Package::decode_for(&package.encode().unwrap(), "other").is_err());
    }

    #[test]
    fn only_matching_named_modules_without_external_runtime_requirements_load() {
        let root = SecretKey::generate().unwrap();
        let release = SecretKey::generate().unwrap();
        let cert = nsh_package::certify(
            &root,
            &release.public(),
            &[format!("{APP_PREFIX}*")],
            0,
            u64::MAX,
        );
        let source = source();
        let contents = Contents::new(
            App {
                id: format!("{APP_PREFIX}{}", source.manifest.id),
                name: source.manifest.name.clone(),
                version: source.manifest.version.clone(),
                build: 1,
            },
            source.script,
        )
        .asset(
            MANIFEST_ASSET,
            serde_json::to_vec(&source.manifest).unwrap(),
        );
        let public = root.public().to_base64();
        let parse = |contents: &Contents| {
            let bytes = nsh_package::build(contents, &release, &cert).unwrap();
            Package::parse_with_root(&bytes, &public)
        };
        assert!(parse(&contents).is_ok());
        let mut wrong_id = contents.clone();
        wrong_id.app.id = format!("{APP_PREFIX}other");
        assert!(parse(&wrong_id).is_err());
        assert!(parse(&contents.clone().part("unavailable")).is_err());
        let launch =
            nsh_package::Extension::new("com.naviwealth.app", nsh_package::ApiVersion::new(1, 0));
        assert!(parse(&contents.extension(launch)).is_err());
    }

    #[test]
    fn obsolete_signed_revision_is_rejected() {
        let root = SecretKey::generate().unwrap();
        let release = SecretKey::generate().unwrap();
        let certificate = nsh_package::certify(
            &root,
            &release.public(),
            &[format!("{APP_PREFIX}*")],
            0,
            u64::MAX,
        );
        let source = source();
        let mut obsolete = serde_json::to_value(&source.manifest).unwrap();
        obsolete["api"] = serde_json::json!("1");
        let signed = Contents::new(
            App {
                id: format!("{APP_PREFIX}{}", source.manifest.id),
                name: source.manifest.name,
                version: source.manifest.version,
                build: 1,
            },
            source.script.clone(),
        )
        .asset(MANIFEST_ASSET, serde_json::to_vec(&obsolete).unwrap());
        let bytes = nsh_package::build(&signed, &release, &certificate).unwrap();
        let public = root.public().to_base64();
        assert!(Package::parse_with_root(&bytes, &public).is_err());
        assert!(Package::precedes(&bytes, &public, "probe", "1.2.4").unwrap());
        assert!(!Package::precedes(&bytes, &public, "probe", "1.2.3").unwrap());
        assert!(Package::precedes(&bytes, &public, "other", "1.2.4").is_err());
        assert!(Package::precedes(&bytes, "invalid", "probe", "1.2.4").is_err());
    }

    #[test]
    fn unsigned_json_is_authoring_input_only() {
        let source = serde_json::to_vec(&source()).unwrap();
        assert!(Package::parse(&source).is_err());
        assert!(Package::decode(std::str::from_utf8(&source).unwrap()).is_err());
        assert!(Package::from_source_json(&source).is_ok());
    }
}
