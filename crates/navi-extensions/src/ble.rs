//! Reviewed foreground Bluetooth LE profiles. Device protocol bytes are owned
//! by the feature; the platform resolves only these declared GATT identities.
use crate::valid_extension_id;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_BLE_PAYLOAD_BYTES: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BleProfile {
    pub id: String,
    pub service: String,
    pub write: String,
    pub notify: String,
    /// Alternative discovery evidence for devices that omit service UUIDs from advertisements.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub name_prefixes: Vec<String>,
}

pub fn valid_ble_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, byte)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
            }
        })
}

impl BleProfile {
    fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.id)
            || ![&self.service, &self.write, &self.notify]
                .into_iter()
                .all(|uuid| valid_ble_uuid(uuid))
        {
            return Err("Bluetooth profile requires an id and canonical full UUIDs".into());
        }
        if self.name_prefixes.len() > 8
            || self.name_prefixes.iter().any(|name| {
                name.is_empty()
                    || name.chars().count() > 32
                    || name.chars().any(char::is_control)
                    || name.trim() != name
            })
            || self
                .name_prefixes
                .iter()
                .map(|name| name.to_lowercase())
                .collect::<HashSet<_>>()
                .len()
                != self.name_prefixes.len()
        {
            return Err("Bluetooth profile requires unique bounded name prefixes".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BleSpec {
    pub profiles: Vec<BleProfile>,
}
impl BleSpec {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=8).contains(&self.profiles.len())
            || self
                .profiles
                .iter()
                .map(|profile| profile.id.as_str())
                .collect::<HashSet<_>>()
                .len()
                != self.profiles.len()
        {
            return Err("Bluetooth requires 1–8 unique profiles".into());
        }
        for profile in &self.profiles {
            profile.check()?;
        }
        Ok(())
    }
    pub fn profile(&self, id: &str) -> Option<&BleProfile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }
}

#[cfg(test)]
mod tests {
    use crate::Manifest;
    use serde_json::json;

    #[test]
    fn ble_profiles_are_reviewed_and_canonical() {
        let mut manifest = json!({
            "api":"4","id":"device","name":"Device","version":"1.0.0","slots":["extension-page"],
            "permissions":["use-ble","write-measurement-drafts"],
            "ble":{"profiles":[{"id":"device","service":"0000feed-0000-1000-8000-00805f9b34fb",
                "write":"0000feed-0000-1000-8000-00805f9b34fc","notify":"0000feed-0000-1000-8000-00805f9b34fd","name_prefixes":["My device"]}]}
        });
        let accepted = Manifest::parse(&manifest.to_string()).unwrap();
        accepted
            .ble
            .unwrap()
            .profile("device")
            .unwrap()
            .check()
            .unwrap();
        for pointer in [
            "/ble/profiles/0/service",
            "/ble/profiles/0/write",
            "/ble/profiles/0/notify",
        ] {
            let mut invalid = manifest.clone();
            *invalid.pointer_mut(pointer).unwrap() = json!("feed");
            assert!(Manifest::parse(&invalid.to_string()).is_err());
        }
        let mut invalid = manifest.clone();
        invalid["ble"]["profiles"][0]["name_prefixes"] = json!(["Device", "DEVICE"]);
        assert!(Manifest::parse(&invalid.to_string()).is_err());
        manifest["permissions"] = json!(["write-measurement-drafts"]);
        assert!(Manifest::parse(&manifest.to_string()).is_err());
        manifest["permissions"] = json!(["use-ble"]);
        assert!(Manifest::parse(&manifest.to_string()).is_ok());
        manifest["ble"] = json!(null);
        assert!(Manifest::parse(&manifest.to_string()).is_err());
    }
}
