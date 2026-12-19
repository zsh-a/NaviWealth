//! Device-local grants for a model service. Never stored in a session or backup.
use super::{CONSENT, Storage, state};
use crate::features::models::profile::ModelAccount;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    #[default]
    Ask,
    Reviews,
    Chat,
    Shared,
    AllTopics,
}

impl Access {
    pub fn chat(self) -> bool {
        matches!(self, Self::Chat | Self::Shared | Self::AllTopics)
    }
}

pub fn get(account: &ModelAccount) -> Access {
    state().with(|s| {
        s.consent
            .get(&account.service_key())
            .copied()
            .unwrap_or_default()
    })
}

pub fn set(account: &ModelAccount, access: Access) -> Result<(), String> {
    update(&account.service_key(), access)
}

pub fn forget(service: &str) -> Result<(), String> {
    update(service, Access::Ask)
}

fn update(service: &str, access: Access) -> Result<(), String> {
    let mut grants = state().with_untracked(|s| s.consent.clone());
    if grants.get(service).copied().unwrap_or_default() == access {
        return Ok(());
    }
    if access == Access::Ask {
        grants.remove(service);
    } else {
        grants.insert(service.into(), access);
    }
    Storage::set_item(
        CONSENT,
        serde_json::to_string(&grants).map_err(|_| "consent_storage")?,
    )
    .map_err(|_| "consent_storage")?;
    state().update(|s| s.consent = grants);
    Ok(())
}

/// Shared segments may contain derived history from other services. Revoking
/// sharing therefore starts a fresh native segment, even for the same model.
pub fn target(account: &ModelAccount) -> String {
    let id = account.fingerprint();
    match get(account) {
        Access::AllTopics => format!("topics:{id}"),
        Access::Shared => format!("shared:{id}"),
        _ => id,
    }
}

fn service(id: &str) -> Option<(String, String)> {
    serde_json::from_str::<(String, String, String)>(id)
        .ok()
        .map(|(protocol, url, _)| (protocol, url))
}

pub(super) fn all_topics(target: &str) -> bool {
    target.starts_with("topics:")
}

pub(super) fn can_read(target: &str, source: &str) -> bool {
    if target == source || all_topics(target) {
        return true;
    }
    if target.starts_with("shared:") {
        return !all_topics(source);
    }
    service(target).is_some_and(|key| Some(key) == service(source))
}
