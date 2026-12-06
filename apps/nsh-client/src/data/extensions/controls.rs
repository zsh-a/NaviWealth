//! A host-owned setting edit, bound to the exact accepted view and mounted
//! package. Scripts never provide a callback or a namespace selector.
use navi_extensions::{Control, ControlBinding, ControlValue, MAX_STORAGE, Scope, Slot};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};

use super::{append_audit, db, get, runtime};
use crate::{
    i18n::catalog::copy,
    nav::{self, Route},
};

#[derive(Clone)]
pub struct ControlTarget {
    id: String,
    slot: Slot,
    scope: Scope,
    ticket: u64,
    control: Control,
}

impl ControlTarget {
    pub(crate) fn new(id: String, slot: Slot, scope: Scope, ticket: u64, control: Control) -> Self {
        Self {
            id,
            slot,
            scope,
            ticket,
            control,
        }
    }
}

fn stale() -> String {
    copy(
        "This extension setting has changed. Open its current view and try again.",
        "扩展设置已变更，请打开当前页面后重试。",
    )
    .into()
}

fn mounted(target: &ControlTarget) -> bool {
    if super::model_tasks::busy() || crate::pages::record_actions::overlay_open() {
        return false;
    }
    match (&target.slot, &target.scope, nav::open().last()) {
        (Slot::Settings, Scope::Settings, Some(Route::ExtensionDetail(active)))
        | (Slot::ExtensionPage, Scope::Page, Some(Route::ExtensionPage(active))) => {
            active == &target.id
        }
        (
            Slot::ExtensionPage,
            Scope::Feature { route, params },
            Some(Route::ExtensionFeature {
                extension,
                route: active,
                params: active_params,
            }),
        ) => extension == &target.id && active == route && active_params == params,
        (Slot::ExtensionPage, Scope::Tab { tab }, _) => {
            super::tab_provider::active(*tab, &target.id)
        }
        _ => false,
    }
}

pub fn set_control(target: &ControlTarget, value: ControlValue) -> Result<(), String> {
    if !untracked(|| mounted(target))
        || !untracked(|| get(&target.id)).is_some_and(|ext| ext.enabled && ext.ready)
        || untracked(|| runtime::accepted_ticket(&target.id, target.slot, &target.scope))
            != Some(target.ticket)
        || !untracked(|| runtime::scoped_views(target.slot, &target.scope, Some(&target.id)))
            .iter()
            .any(|(id, _, view)| {
                id == &target.id && view.control_descriptors().contains(&&target.control)
            })
    {
        return Err(stale());
    }
    if value == target.control.value {
        return Ok(());
    }
    if target.control.binding == ControlBinding::State {
        return untracked(|| {
            runtime::set_state_control(
                &target.id,
                target.slot,
                &target.scope,
                target.ticket,
                &target.control,
                &value,
            )
        });
    }
    // The exact stored key must still agree with what the owner saw. An
    // absent key means the descriptor is offering its declared initial value.
    let storage_error = || {
        copy(
            "Could not keep this extension setting on the device.",
            "未能在本机保存扩展设置。",
        )
        .to_owned()
    };
    db::with(|c| -> Result<(), String> {
        let tx = c.unchecked_transaction().map_err(|_| storage_error())?;
        let body: Option<String> = tx.query_row("SELECT body FROM ext_storage WHERE ext=?1", [&target.id], |r|r.get(0)).optional().map_err(|_| storage_error())?;
        let storage = body.map(|body| serde_json::from_str::<Map<String, Value>>(&body)).transpose().map_err(|_| storage_error())?.unwrap_or_default();
        let next = patch(storage, &target.control, &value).map_err(PatchError::message)?;
        tx.execute("INSERT INTO ext_storage VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body", params![target.id, next]).map_err(|_| storage_error())?;
        append_audit(&tx, &target.id, "control-changed").map_err(|_| storage_error())?;
        tx.commit().map_err(|_| storage_error())
    }).ok_or_else(storage_error)??;
    // Invalidate every accepted result and queued snapshot of this owner,
    // including Today and Review. Even an in-flight old script result cannot
    // overwrite the owner's just-committed setting.
    runtime::storage_changed(&target.id);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PatchError {
    Stale,
    Invalid,
    Full,
}
impl PatchError {
    pub(super) fn message(self) -> String {
        match self {
            Self::Stale => stale(),
            Self::Invalid => copy(
                "This value is outside the setting's allowed range.",
                "数值超出扩展设置允许范围。",
            )
            .into(),
            Self::Full => copy(
                "This extension data limit has been reached.",
                "已达到扩展数据容量上限。",
            )
            .into(),
        }
    }
}
fn patch(
    storage: Map<String, Value>,
    control: &Control,
    value: &ControlValue,
) -> Result<String, PatchError> {
    serde_json::to_string(&patch_map(storage, control, value, MAX_STORAGE)?)
        .map_err(|_| PatchError::Invalid)
}

pub(super) fn patch_map(
    mut storage: Map<String, Value>,
    control: &Control,
    value: &ControlValue,
    limit: usize,
) -> Result<Map<String, Value>, PatchError> {
    if storage
        .get(&control.key)
        .is_some_and(|stored| stored != &control.value.json())
    {
        return Err(PatchError::Stale);
    }
    if !control.accepts(value) {
        return Err(PatchError::Invalid);
    }
    storage.insert(control.key.clone(), value.json());
    let body = serde_json::to_string(&storage).map_err(|_| PatchError::Invalid)?;
    if body.len() > limit {
        return Err(PatchError::Full);
    }
    Ok(storage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_extensions::ControlSpec;
    use serde_json::json;

    fn limit() -> Control {
        Control {
            binding: ControlBinding::Storage,
            key: "limitMg".into(),
            label: "Daily limit".into(),
            value: ControlValue::Integer(250),
            spec: ControlSpec::Stepper {
                min: 50,
                max: 1000,
                step: 25,
                unit: Some("mg".into()),
            },
        }
    }

    #[test]
    fn setting_patch_is_exact_and_leaves_other_keys_unchanged() {
        let storage: Map<String, Value> =
            serde_json::from_value(json!({"limitMg":250,"mgPerCup":95,"other":{"kept":true}}))
                .unwrap();
        let next: Value = serde_json::from_str(
            &patch(storage.clone(), &limit(), &ControlValue::Integer(275)).unwrap(),
        )
        .unwrap();
        assert_eq!(
            next,
            json!({"limitMg":275,"mgPerCup":95,"other":{"kept":true}})
        );
        assert!(patch(storage.clone(), &limit(), &ControlValue::Integer(251)).is_err());
        assert!(patch(storage.clone(), &limit(), &ControlValue::Text("275".into())).is_err());
        let changed: Map<String, Value> = serde_json::from_value(next).unwrap();
        assert!(
            patch(changed, &limit(), &ControlValue::Integer(300)).is_err(),
            "old descriptor cannot overwrite a new value"
        );
        let absent: Value = serde_json::from_str(
            &patch(Map::new(), &limit(), &ControlValue::Integer(275)).unwrap(),
        )
        .unwrap();
        assert_eq!(absent, json!({"limitMg":275}));
        let almost_full: Map<String, Value> =
            serde_json::from_value(json!({"blob":"x".repeat(MAX_STORAGE - 12)})).unwrap();
        assert_eq!(
            patch(almost_full, &limit(), &ControlValue::Integer(275)),
            Err(PatchError::Full)
        );
    }
}
