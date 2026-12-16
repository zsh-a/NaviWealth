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

impl Package {
    /// Verify a package using the roots shipped with this build. The Store and
    /// external file picker supply their independently authorized roots.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let roots: BTreeMap<String, String> =
            serde_json::from_str(include_str!("../examples/roots.json"))
                .expect("generated extension roots");
        for root in roots.values() {
            if let Ok(package) = Self::parse_with_root(bytes, root) {
                return Ok(package);
            }
        }
        Err("package is not signed by a bundled extension root".into())
    }

    pub fn parse_with_root(bytes: &[u8], root: &str) -> Result<Self, String> {
        let (root, manifest_bytes, script) = verify_module(bytes, root)?;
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

    /// Build tooling compares the authenticated identity and bytes of a prior
    /// revision, even when its old capability declarations are no longer
    /// loadable. This does not construct a runnable or installable Package.
    pub fn inspect_signed_revision(
        bytes: &[u8],
        root: &str,
    ) -> Result<(serde_json::Value, String), String> {
        let (_, manifest, script) = verify_module(bytes, root)?;
        let manifest = serde_json::from_slice(&manifest).map_err(|error| error.to_string())?;
        Ok((manifest, script))
    }

    pub fn decode(body: &str) -> Result<Self, String> {
        serde_json::from_str(body).map_err(|error| error.to_string())
    }

    /// Verify persisted signed bytes and the identity of their active/archive row.
    pub fn parse_revision(bytes: &[u8], id: &str, version: Option<&str>) -> Result<Self, String> {
        let body = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let package = Self::decode(body)?;
        if package.manifest.id != id
            || version.is_some_and(|version| package.manifest.version != version)
        {
            return Err("package identity does not match revision".into());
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

/// Verify the signed envelope and raw business-manifest identity separately
/// from the active host's capability contract.
fn verify_module(bytes: &[u8], root: &str) -> Result<(String, Vec<u8>, String), String> {
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err("package over 256 KB".into());
    }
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
    #[derive(Deserialize)]
    struct Identity {
        id: String,
        name: String,
        version: String,
    }
    let identity: Identity = serde_json::from_slice(manifest).map_err(|error| error.to_string())?;
    if !crate::valid_extension_id(&identity.id)
        || verified.app.id != format!("{APP_PREFIX}{}", identity.id)
        || verified.app.name != identity.name
        || verified.app.version != identity.version
    {
        return Err("signed NSH identity does not match the extension manifest".into());
    }
    Ok((root.to_base64(), manifest.to_vec(), verified.source))
}

/// Build a native named module using the official NSH signed package encoder.
/// Build numbers follow the numeric release components (the registry retains
/// its explicit owner-reviewed semantic-version policy and archived rollback).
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
    let mut build = 0u64;
    let core = manifest
        .version
        .split(['-', '+'])
        .next()
        .unwrap_or_default();
    let mut parts = core.split('.');
    for _ in 0..3 {
        let part = parts
            .next()
            .unwrap_or("0")
            .parse::<u64>()
            .map_err(|_| "version needs numeric release components")?;
        if part >= 1 << 20 {
            return Err("version component exceeds NSH build numbering range".into());
        }
        build = (build << 20) | part;
    }
    if parts.next().is_some() {
        return Err("version has too many numeric release components".into());
    }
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
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err("package over 256 KB".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> ModuleSource {
        serde_json::from_str(r#"{"manifest":{"id":"probe","name":"Probe","version":"1.2.3","api":"3","slots":["extension-page"]},"script":"export function Page(){return null;}"}"#).unwrap()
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
        assert!(
            Package::parse_revision(package.encode().unwrap().as_bytes(), "other", None).is_err()
        );
        assert!(
            Package::parse_revision(package.encode().unwrap().as_bytes(), "probe", Some("1.2.4"))
                .is_err()
        );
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
    fn obsolete_signed_revision_is_inspectable_but_never_installable() {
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
        assert_eq!(
            Package::inspect_signed_revision(&bytes, &public).unwrap(),
            (obsolete, source.script)
        );
        let unrelated = SecretKey::generate().unwrap().public().to_base64();
        assert!(Package::inspect_signed_revision(&bytes, &unrelated).is_err());
    }

    #[test]
    fn unsigned_json_is_authoring_input_only() {
        let source = serde_json::to_vec(&source()).unwrap();
        assert!(Package::parse(&source).is_err());
        assert!(Package::decode(std::str::from_utf8(&source).unwrap()).is_err());
        assert!(Package::from_source_json(&source).is_ok());
    }
}
