//! Owner-selected model profiles. Public metadata identifies exactly one
//! active profile; the secret revision points at a separate local KV entry.
//!
//! Credentials are written to a new immutable slot before publishing the
//! matching metadata. A failed write or interrupted process never associates
//! a newly entered credential with an older endpoint.

use super::{KEY, Settings, settings};
use crate::{
    extension_host as extensions,
    features::{assistant, models::profile::ModelAccount, review::review_reading},
    i18n::catalog::copy,
};
use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};

const LEGACY_ID: &str = "legacy";
const LEGACY_SECRET: &str = "secret.model-key.v1";
const SECRET_PREFIX: &str = "secret.model-key.v2.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelProfile {
    pub id: String,
    pub name: String,
    pub account: ModelAccount,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    credential_revision: Option<String>,
}

impl ModelProfile {
    fn secret_key(&self) -> Option<String> {
        let revision = self.credential_revision.as_deref()?;
        if self.id == LEGACY_ID && revision == LEGACY_ID {
            Some(LEGACY_SECRET.into())
        } else if valid_id(&self.id) && hex_id(revision) {
            Some(format!("{SECRET_PREFIX}{}.{}", self.id, revision))
        } else {
            None
        }
    }

    /// A formerly keyed provider cannot silently become keyless on load if
    /// its credential slot is missing or malformed.
    pub fn is_ready(&self) -> bool {
        valid_id(&self.id)
            && self.account.is_ready()
            && (self.credential_revision.is_none()
                || self.secret_key().is_some() && !self.account.api_key.trim().is_empty())
    }
}

fn hex_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_id(id: &str) -> bool {
    id == LEGACY_ID || hex_id(id)
}

fn new_id() -> Result<String, String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| storage_error())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn storage_error() -> String {
    copy(
        "Could not save model settings on this device",
        "无法在本机保存模型设置",
    )
    .into()
}

fn missing_model() -> String {
    copy("Model profile no longer exists", "模型配置已不存在").into()
}

fn incomplete_model() -> String {
    copy("Complete the model account first", "请先完善模型账户").into()
}

fn blocked_error() -> String {
    copy(
        "Wait for the current model task to finish or cancel it first.",
        "请先等待当前模型任务完成或取消任务。",
    )
    .into()
}

fn write_metadata(value: &Settings) -> Result<(), String> {
    let json = serde_json::to_string(value).map_err(|_| storage_error())?;
    Storage::set_item(KEY, json).map_err(|_| storage_error())
}

pub(super) fn load(loaded: &mut Settings, readable: bool) {
    // If the old account can be decoded, migrate the metadata without moving
    // the already-kept secret. The reserved legacy ID owns that one slot.
    let mut changed = false;
    if let Some(mut account) = loaded.legacy_account.take()
        && loaded.models.is_empty()
    {
        account.api_key = Storage::get_item(LEGACY_SECRET).unwrap_or_default();
        let credential_revision = (!account.api_key.trim().is_empty()).then(|| LEGACY_ID.into());
        loaded.models.push(ModelProfile {
            id: LEGACY_ID.into(),
            name: account.model.clone(),
            account,
            credential_revision,
        });
        loaded.active_model = Some(LEGACY_ID.into());
        changed = true;
    }
    for profile in &mut loaded.models {
        profile.account.api_key = profile
            .secret_key()
            .and_then(|key| Storage::get_item(&key))
            .unwrap_or_default();
    }
    if loaded
        .active_model
        .as_ref()
        .is_none_or(|id| !loaded.models.iter().any(|profile| &profile.id == id))
    {
        let active = loaded
            .models
            .iter()
            .find(|profile| profile.is_ready())
            .map(|p| p.id.clone());
        changed |= loaded.active_model != active;
        loaded.active_model = active;
    }
    // Never sweep if the metadata could not be read or migration failed: in
    // that case a later load may still need a persisted credential reference.
    if !readable || (changed && write_metadata(loaded).is_err()) {
        if changed {
            log::error!("settings: could not keep model profile migration");
        }
        return;
    }
    // A structurally invalid pointer is not evidence that another slot is
    // obsolete. Preserve credentials for recovery if metadata is damaged.
    let mut ids = std::collections::HashSet::new();
    if loaded.models.iter().any(|p| {
        !valid_id(&p.id)
            || !ids.insert(&p.id)
            || p.credential_revision.is_some() && p.secret_key().is_none()
    }) {
        return;
    }
    let live: std::collections::HashSet<_> = loaded
        .models
        .iter()
        .filter_map(ModelProfile::secret_key)
        .collect();
    for key in Storage::get_all_keys() {
        if (key == LEGACY_SECRET || key.starts_with(SECRET_PREFIX)) && !live.contains(&key) {
            Storage::remove_item(&key);
        }
    }
}

pub fn model_profiles() -> Vec<ModelProfile> {
    settings().with(|value| value.models.clone())
}

pub fn active_model_id() -> Option<String> {
    settings().with(|value| value.active_model.clone())
}

pub fn model_profile(id: &str) -> Option<ModelProfile> {
    settings().with(|value| {
        value
            .models
            .iter()
            .find(|profile| profile.id == id)
            .cloned()
    })
}

/// The one runtime seam: assistants, Review, and extension model calls all
/// capture the same owner-selected account at request time.
pub fn ready_account() -> Option<ModelAccount> {
    settings().with(|value| {
        let id = value.active_model.as_deref()?;
        value
            .models
            .iter()
            .find(|profile| profile.id == id && profile.is_ready())
            .map(|profile| profile.account.clone())
    })
}

/// Changing the active target during an owner model task would invalidate
/// its approval or request snapshot. Inactive profiles can still be edited.
pub fn model_switch_blocked() -> bool {
    assistant::busy()
        || extensions::capabilities::model_tasks::busy()
        || review_reading::busy()
        || extensions::event_review_busy()
}

/// Add a configuration or explicitly replace one saved profile. The first
/// profile is selected automatically; additional profiles wait for selection.
pub fn save_model_profile(
    id: Option<&str>,
    name: &str,
    mut account: ModelAccount,
) -> Result<String, String> {
    account.base_url = account.normalized_base_url();
    account.model = account.model.trim().to_owned();
    account.api_key = account.api_key.trim().to_owned();
    if !account.is_ready() {
        return Err(incomplete_model());
    }
    let name = name.trim();
    if name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(copy(
            "Model name must be at most 120 characters without control characters",
            "模型名称最多 120 个字符，且不能包含控制字符",
        )
        .into());
    }
    let name = if name.is_empty() {
        account.model.clone()
    } else {
        name.to_owned()
    };
    let mut next = settings().get_untracked();
    let previous = match id {
        Some(id) => Some(
            next.models
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .ok_or_else(missing_model)?,
        ),
        None => None,
    };
    let target = account.fingerprint();
    if next
        .models
        .iter()
        .any(|p| Some(p.id.as_str()) != id && p.account.fingerprint() == target)
    {
        return Err(copy(
            "This model destination is already configured",
            "此模型地址与标识已有配置",
        )
        .into());
    }
    let active_edit = previous
        .as_ref()
        .is_some_and(|p| next.active_model.as_ref() == Some(&p.id));
    let will_select = next.active_model.is_none();
    let active_account_changed = active_edit
        && previous
            .as_ref()
            .is_some_and(|p| p.account != account || !p.is_ready());
    if previous
        .as_ref()
        .is_some_and(|p| p.account == account && p.name == name && p.is_ready())
    {
        return Ok(previous.unwrap().id);
    }
    if (active_edit || will_select) && untracked(model_switch_blocked) {
        return Err(blocked_error());
    }
    let id = previous
        .as_ref()
        .map(|p| p.id.clone())
        .map_or_else(new_id, Ok)?;
    if !valid_id(&id) {
        return Err(missing_model());
    }
    let target_changed = previous
        .as_ref()
        .is_none_or(|p| p.account.fingerprint() != target);
    let keep_credential = previous
        .as_ref()
        .is_some_and(|p| p.is_ready() && !target_changed && p.account.api_key == account.api_key);
    let credential_revision = if keep_credential {
        previous
            .as_ref()
            .and_then(|p| p.credential_revision.clone())
    } else if account.api_key.is_empty() {
        None
    } else {
        Some(new_id()?)
    };
    let profile = ModelProfile {
        id: id.clone(),
        name,
        account,
        credential_revision,
    };
    let previous_key = previous.as_ref().and_then(ModelProfile::secret_key);
    let candidate_key = profile
        .secret_key()
        .filter(|key| Some(key) != previous_key.as_ref());
    if let Some(key) = candidate_key.as_ref() {
        Storage::set_item(key, &profile.account.api_key).map_err(|_| storage_error())?;
    }
    // The old and new targets must not inherit stale grants after a profile
    // is replaced. Switching already-saved destinations does not revoke them.
    let mut obsolete = Vec::new();
    if target_changed {
        if let Some(previous) = previous.as_ref() {
            obsolete.push(previous.account.fingerprint());
        }
        obsolete.push(target);
        for target in &obsolete {
            next.capture_options.remove(target);
        }
    }
    if active_account_changed || will_select {
        next.send_check_off.clear();
    }
    if will_select {
        next.active_model = Some(id.clone());
    }
    let key_changed = previous_key != profile.secret_key();
    if let Some(index) = next.models.iter().position(|p| p.id == id) {
        next.models[index] = profile;
    } else {
        next.models.push(profile);
    }
    // Revoke before publication; if metadata fails the old target remains
    // configured but will ask consent again. Never publish a changed target
    // with stale authorization.
    if let Err(error) =
        assistant::forget_model_consents(&obsolete).and_then(|()| write_metadata(&next))
    {
        if let Some(key) = candidate_key {
            Storage::remove_item(&key);
        }
        return Err(error);
    }
    settings().set(next);
    if key_changed && let Some(key) = previous_key {
        Storage::remove_item(&key);
    }
    Ok(id)
}

pub fn select_model(id: &str) -> Result<(), String> {
    let mut next = settings().get_untracked();
    let profile = next
        .models
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(missing_model)?;
    if !profile.is_ready() {
        return Err(incomplete_model());
    }
    if next.active_model.as_deref() == Some(id) {
        return Ok(());
    }
    if untracked(model_switch_blocked) {
        return Err(blocked_error());
    }
    next.active_model = Some(id.into());
    next.send_check_off.clear();
    write_metadata(&next)?;
    settings().set(next);
    Ok(())
}

pub fn remove_model(id: &str) -> Result<(), String> {
    let mut next = settings().get_untracked();
    let index = next
        .models
        .iter()
        .position(|p| p.id == id)
        .ok_or_else(missing_model)?;
    let active = next.active_model.as_deref() == Some(id);
    if active && untracked(model_switch_blocked) {
        return Err(blocked_error());
    }
    let removed = next.models.remove(index);
    if active {
        next.active_model = next
            .models
            .iter()
            .find(|p| p.is_ready())
            .map(|p| p.id.clone());
        next.send_check_off.clear();
    }
    let target = removed.account.fingerprint();
    next.capture_options.remove(&target);
    assistant::forget_model_consents(&[target])?;
    write_metadata(&next)?;
    settings().set(next);
    if let Some(key) = removed.secret_key() {
        Storage::remove_item(&key);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::models::profile::Provider;
    use nsh_core::storage::{StorageBackend, StorageChange};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::{Headless, MemoryStorage};
    use serde_json::{Value, json};
    use std::{collections::BTreeMap, sync::Arc};

    const SECOND_ID: &str = "1234567890abcdef1234567890abcdef";
    const ORPHAN_KEY: &str =
        "secret.model-key.v2.1234567890abcdef1234567890abcdef.abcdef1234567890abcdef1234567890";

    fn account(url: &str, model: &str, key: &str) -> ModelAccount {
        ModelAccount {
            provider: Provider::OpenAiCompatible,
            base_url: url.into(),
            model: model.into(),
            context_window: None,
            api_key: key.into(),
        }
    }

    fn raw_metadata() -> Value {
        serde_json::from_str(&Storage::get_item(KEY).unwrap()).unwrap()
    }

    #[component]
    fn MigrationProbe() -> impl IntoElement {
        super::super::load();
        let before = ready_account().unwrap();
        assert_eq!(before.api_key, "first-synthetic-key");
        assert_eq!(active_model_id().as_deref(), Some(LEGACY_ID));
        assert_eq!(
            model_profile(LEGACY_ID).unwrap().secret_key().as_deref(),
            Some(LEGACY_SECRET)
        );
        assert!(raw_metadata().get("account").is_none());
        assert_eq!(
            raw_metadata()["models"][0]["credential_revision"],
            LEGACY_ID
        );
        assert!(Storage::get_item(ORPHAN_KEY).is_none());
        assert_eq!(super::super::height_cm(), Some(170));
        super::super::stop_asking_in("thread");
        save_model_profile(Some(LEGACY_ID), "Renamed", before.clone()).unwrap();
        assert_eq!(raw_metadata()["send_check_off"], json!(["thread"]));
        assert_eq!(
            model_profile(LEGACY_ID).unwrap().secret_key().as_deref(),
            Some(LEGACY_SECRET)
        );

        // Retargeting the migrated profile publishes a new credential slot;
        // the old slot is no longer referenced after publication.
        let next = account(
            "https://new.example.test/v1/",
            "new-model",
            "replacement-synthetic-key",
        );
        assert_eq!(
            save_model_profile(Some(LEGACY_ID), "New", next.clone()).unwrap(),
            LEGACY_ID
        );
        let migrated = model_profile(LEGACY_ID).unwrap();
        assert!(Storage::get_item(LEGACY_SECRET).is_none());
        let new_key = migrated.secret_key().unwrap();
        assert!(new_key.starts_with(SECRET_PREFIX));
        assert_eq!(
            Storage::get_item(&new_key).as_deref(),
            Some("replacement-synthetic-key")
        );
        assert_eq!(migrated.account.base_url, "https://new.example.test/v1");
        assert!(raw_metadata().get("send_check_off").is_none());

        // Keyless profiles and keyed profiles remain independent, even when
        // edited or selected after restart.
        let local = account("http://localhost:8080/v1", "local-model", "");
        let second = save_model_profile(None, "Local", local.clone()).unwrap();
        assert!(model_profile(&second).unwrap().secret_key().is_none());
        assert_eq!(active_model_id().as_deref(), Some(LEGACY_ID));
        assert!(
            save_model_profile(
                None,
                "Duplicate",
                account("HTTPS://NEW.example.test/v1", "new-model", "different-key")
            )
            .is_err()
        );
        // Valid URL syntax with equivalent authority and trailing slash.
        assert!(
            save_model_profile(
                None,
                "Duplicate",
                account("https://NEW.example.test/v1/", "new-model", "different-key")
            )
            .is_err()
        );
        select_model(&second).unwrap();
        assert_eq!(ready_account().unwrap(), local);
        super::super::save_capture_options(&migrated.account, |o| o.recent_context = true);
        assert!(super::super::capture_options(&migrated.account).recent_context);
        assert!(!super::super::capture_options(&local).recent_context);
        super::super::load();
        assert_eq!(active_model_id().as_deref(), Some(second.as_str()));
        assert_eq!(ready_account().unwrap().api_key, "");
        assert_eq!(
            model_profile(LEGACY_ID).unwrap().account.api_key,
            "replacement-synthetic-key"
        );
        let raw = Storage::get_item(KEY).unwrap();
        assert!(!raw.contains("first-synthetic-key") && !raw.contains("replacement-synthetic-key"));
        remove_model(&second).unwrap();
        assert_eq!(active_model_id().as_deref(), Some(LEGACY_ID));
        assert_eq!(
            ready_account().unwrap().api_key,
            "replacement-synthetic-key"
        );
        remove_model(LEGACY_ID).unwrap();
        assert!(active_model_id().is_none() && ready_account().is_none());
        assert!(Storage::get_item(&new_key).is_none());
        assert!(!super::super::capture_options(&migrated.account).recent_context);
        text("Model migration and secret slots verified")
    }

    #[test]
    fn migrates_existing_profile_and_recovers_interrupted_secret_publication() {
        let old = account("https://first.example.test/v1", "first-model", "");
        let storage = MemoryStorage::new([
            (
                KEY.into(),
                json!({"account":old,"height_cm":170}).to_string(),
            ),
            (LEGACY_SECRET.into(), "first-synthetic-key".into()),
            (ORPHAN_KEY.into(), "uncommitted-candidate".into()),
        ]);
        let mut config = EngineConfig::new(Root::of::<MigrationProbe>());
        config.storage = Some(storage);
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Model migration and secret slots verified")
            .unwrap();
    }

    struct RejectMetadata(Arc<MemoryStorage>);

    impl StorageBackend for RejectMetadata {
        fn load(&self) -> Result<BTreeMap<String, String>, String> {
            self.0.load()
        }

        fn write(&self, change: StorageChange) -> Result<(), String> {
            if matches!(&change, StorageChange::Set(key, _) if key == KEY) {
                Err("metadata write rejected".into())
            } else {
                self.0.write(change)
            }
        }
    }

    #[component]
    fn RefusalProbe() -> impl IntoElement {
        super::super::load();
        let original = ready_account().unwrap();
        assert_eq!(original.api_key, "first-synthetic-key");
        let bytes = Storage::get_item(KEY).unwrap();
        let original_keys = Storage::get_all_keys();
        let candidate = account(
            "https://changed.example.test/v1",
            "changed-model",
            "changed-key",
        );
        assert!(save_model_profile(Some(LEGACY_ID), "Changed", candidate.clone()).is_err());
        assert!(save_model_profile(None, "Additional", candidate).is_err());
        assert!(select_model(SECOND_ID).is_err());
        assert!(remove_model(LEGACY_ID).is_err());
        assert_eq!(active_model_id().as_deref(), Some(LEGACY_ID));
        assert_eq!(ready_account().unwrap(), original);
        assert_eq!(Storage::get_item(KEY).unwrap(), bytes);
        assert_eq!(Storage::get_all_keys(), original_keys);
        assert_eq!(
            Storage::get_item(LEGACY_SECRET).as_deref(),
            Some("first-synthetic-key")
        );
        text("Failed model metadata writes leave active profile intact")
    }

    #[test]
    fn refused_metadata_write_keeps_previous_credentials_and_selection() {
        let first = account("https://first.example.test/v1", "first-model", "");
        let second = account("http://localhost:8080/v1", "second-model", "");
        let storage = MemoryStorage::new([
            (KEY.into(), json!({
                "models":[
                    {"id":LEGACY_ID,"name":"First","account":first,"credential_revision":LEGACY_ID},
                    {"id":SECOND_ID,"name":"Second","account":second},
                ],
                "active_model":LEGACY_ID,
            }).to_string()),
            (LEGACY_SECRET.into(), "first-synthetic-key".into()),
        ]);
        let mut config = EngineConfig::new(Root::of::<RefusalProbe>());
        config.storage = Some(Arc::new(RejectMetadata(storage)));
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Failed model metadata writes leave active profile intact")
            .unwrap();
    }
}
