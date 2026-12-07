//! Native NSH extension installer.
use crate::Manifest;
use serde::{Deserialize, Serialize};
pub const MAX_PACKAGE_BYTES: usize = 256 * 1024;
pub const PACKAGE_FORMAT: u8 = 2;
pub const NATIVE_PACKAGE_FORMAT: u8 = PACKAGE_FORMAT;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub format: u8,
    pub manifest: Manifest,
    pub script: String,
    #[serde(default)]
    pub contracts: Vec<serde_json::Value>,
}

impl Package {
    pub fn is_native_module(&self) -> bool {
        self.format == PACKAGE_FORMAT
    }
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_PACKAGE_BYTES {
            return Err("package over 256 KB".into());
        }
        let package: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        package.validate()?;
        Ok(package)
    }

    /// Check the package against the identity of its active or archived revision.
    pub fn parse_revision(bytes: &[u8], id: &str, version: Option<&str>) -> Result<Self, String> {
        let package = Self::parse(bytes)?;
        if package.manifest.id != id
            || version.is_some_and(|version| package.manifest.version != version)
        {
            return Err("package identity does not match revision".into());
        }
        Ok(package)
    }

    pub fn encode(&self) -> Result<String, String> {
        self.validate()?;
        let encoded = serde_json::to_string(self).map_err(|e| e.to_string())?;
        if encoded.len() > MAX_PACKAGE_BYTES {
            return Err("package over 256 KB".into());
        }
        Ok(encoded)
    }

    fn validate(&self) -> Result<(), String> {
        if !self.is_native_module() {
            return Err(format!("unsupported NWX format {}", self.format));
        }
        self.manifest.check().map_err(|error| error.to_string())?;
        if !self.contracts.is_empty() {
            return Err("native packages cannot contain legacy contracts".into());
        }
        let manifest = &self.manifest;
        let executable = !manifest.slots.is_empty()
            || manifest.importer.is_some()
            || manifest.statement_enricher
            || manifest.import_committed
            || !manifest.tools.is_empty()
            || !manifest.subscriptions.is_empty()
            || !manifest.services.is_empty();
        if executable == self.script.trim().is_empty() || self.script.len() > 128 * 1024 {
            return Err(
                "compiled module is required for executable declarations only (max 128 KB)".into(),
            );
        }
        Ok(())
    }
}
