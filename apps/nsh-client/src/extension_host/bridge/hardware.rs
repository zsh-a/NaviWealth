//! Foreground Bluetooth transport. Only reviewed profiles can reach the
//! platform; protocol decoding belongs to the installed extension.
use base64::{Engine, engine::general_purpose::STANDARD};
use navi_extensions::{BleProfile, MAX_BLE_PAYLOAD_BYTES, Permission, Scope, valid_ble_uuid};
use nsh_core::{platform::Lifecycle, prelude::*};
use serde_json::{Value, json};

use crate::{extension_host::bridge::native_pages, infrastructure::diagnostics::Operation};

#[module]
pub struct Hardware;

#[derive(Clone)]
struct Transport {
    token: String,
    callback: Callback<Value, Value>,
}
#[derive(Clone, Default)]
struct TransportState(Option<Transport>);

#[derive(Clone)]
struct Session {
    id: String,
    diagnostic: Operation,
    owner: String,
    revision: (u64, u64),
    scope: Scope,
    profile: BleProfile,
    listener: Callback<Value, ()>,
}
#[derive(Clone, Default)]
struct Active(Option<Session>);
impl PartialEq for Active {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ref().map(|s| &s.id) == other.0.as_ref().map(|s| &s.id)
    }
}

fn random_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Bluetooth session unavailable")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn authorize(owner: &str, scope: &Scope) -> Result<crate::extension_host::Extension, String> {
    if lifecycle() == Lifecycle::Background
        || !native_pages::active(owner, scope)
        || crate::shell::record_actions::overlay_open()
        || !crate::extension_host::registry::pairs::dependencies_available(owner)
    {
        return Err("Bluetooth page is no longer active".into());
    }
    let extension = native_pages::visual_extension(owner, scope)?;
    if !extension.granted.contains(&Permission::UseBle) {
        return Err("Bluetooth permission is not granted".into());
    }
    Ok(extension)
}
fn current(session: &Session) -> bool {
    crate::extension_host::revision(&session.owner) == session.revision
        && authorize(&session.owner, &session.scope).is_ok()
}
fn transport() -> Result<Transport, String> {
    global::<TransportState>()
        .with_untracked(|state| state.0.clone())
        .ok_or_else(|| "Bluetooth is unavailable".into())
}
fn checked(owner: &str, id: &str) -> Result<Session, String> {
    let session = global::<Active>()
        .get_untracked()
        .0
        .filter(|session| session.owner == owner && session.id == id)
        .ok_or("Bluetooth session is no longer active")?;
    if !current(&session) {
        close(&session, "session_invalidated");
        return Err("Bluetooth session is no longer active".into());
    }
    Ok(session)
}
fn close(session: &Session, reason: &str) {
    let active = global::<Active>();
    if !active.with_untracked(|state| state.0.as_ref().is_some_and(|s| s.id == session.id)) {
        return;
    }
    active.set(Active(None));
    if reason == "session_closed" {
        session
            .diagnostic
            .clone()
            .finish_as("success", "ble.session_closed");
    } else {
        session
            .diagnostic
            .clone()
            .finish_as("cancelled", "ble.session_invalidated");
    }
    session.listener.post(json!({
        "type":"error", "sessionId":session.id, "code":reason, "message":reason
    }));
    if let Ok(transport) = transport() {
        let mut input = json!({"sessionId": session.id});
        if let Some(trace) = session.diagnostic.trace_id() {
            input["diagnosticTraceId"] = json!(trace);
        }
        crate::infrastructure::tasks::spawn_app(async move {
            let _ = transport
                .callback
                .call_async(json!({
                    "operation":"disconnect", "input":input
                }))
                .await;
        });
    }
}
pub(in crate::extension_host) fn invalidate_owner(owner: &str) {
    if let Some(session) = global::<Active>()
        .get_untracked()
        .0
        .filter(|s| s.owner == owner)
    {
        close(&session, "session_invalidated");
    }
}
pub(in crate::extension_host) fn discard() {
    if let Some(session) = global::<Active>().get_untracked().0 {
        close(&session, "session_invalidated");
    }
}
pub(in crate::extension_host) fn watch() {
    effect(|| {
        if let Some(session) = global::<Active>().get().0
            && !current(&session)
        {
            untracked(|| close(&session, "session_invalidated"));
        }
    });
}
fn valid_address(address: &str) -> bool {
    address.len() == 17
        && address
            .split(':')
            .all(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn valid_payload(encoded: &str) -> bool {
    encoded.len() <= MAX_BLE_PAYLOAD_BYTES.div_ceil(3) * 4
        && STANDARD
            .decode(encoded)
            .is_ok_and(|bytes| (1..=MAX_BLE_PAYLOAD_BYTES).contains(&bytes.len()))
}
fn operation_input(
    id: &str,
    profile: &BleProfile,
    operation: &str,
    request: Value,
) -> Result<Value, String> {
    let data = request.as_object().ok_or("invalid Bluetooth request")?;
    let mut input = json!({"sessionId":id});
    match operation {
        "status" | "scan.stop" | "disconnect" if data.is_empty() => {}
        "scan.start" if data.len() == 1 => {
            let timeout = data
                .get("timeoutMs")
                .and_then(Value::as_u64)
                .filter(|time| (1000..=30000).contains(time))
                .ok_or("invalid Bluetooth scan duration")?;
            input["timeoutMs"] = json!(timeout);
        }
        "connect" if data.len() == 1 => {
            let address = data
                .get("address")
                .and_then(Value::as_str)
                .filter(|address| valid_address(address))
                .ok_or("invalid Bluetooth address")?;
            input["address"] = json!(address.to_ascii_uppercase());
        }
        "write" if data.len() == 1 => {
            let bytes = data
                .get("dataBase64")
                .and_then(Value::as_str)
                .filter(|payload| valid_payload(payload))
                .ok_or("invalid Bluetooth payload")?;
            input["dataBase64"] = json!(bytes);
        }
        _ => return Err("invalid Bluetooth operation".into()),
    }
    if matches!(operation, "scan.start" | "connect") {
        input["serviceUuid"] = json!(profile.service);
        input["writeUuid"] = json!(profile.write);
        input["notifyUuid"] = json!(profile.notify);
        input["namePrefixes"] = json!(profile.name_prefixes);
    }
    Ok(input)
}

fn bounded_string(value: Option<&Value>, max: usize) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|s| s.len() <= max)
}
fn valid_advertisement(value: &Value) -> bool {
    let payload_map = |value: &Value| {
        value.as_object().is_some_and(|map| {
            map.len() <= 32
                && map.iter().all(|(key, value)| {
                    key.len() <= 36
                        && value
                            .as_str()
                            .is_some_and(|payload| payload.is_empty() || valid_payload(payload))
                })
        })
    };
    value["address"].as_str().is_some_and(valid_address)
        && bounded_string(value.get("name"), 320)
        && value["rssi"]
            .as_i64()
            .is_some_and(|rssi| (-127..=127).contains(&rssi))
        && payload_map(&value["manufacturerData"])
        && value["serviceUuids"].as_array().is_some_and(|uuids| {
            uuids.len() <= 32
                && uuids
                    .iter()
                    .all(|uuid| uuid.as_str().is_some_and(valid_ble_uuid))
        })
        && value.get("serviceData").is_none_or(payload_map)
}
fn validated_event(profile: &BleProfile, mut value: Value) -> Option<Value> {
    if value.to_string().len() > 24 * 1024 {
        return None;
    }
    match value["type"].as_str()? {
        "device" if valid_advertisement(&value) => {}
        "connection"
            if matches!(
                value["state"].as_str(),
                Some("connecting" | "ready" | "disconnected" | "scan_stopped")
            ) && value
                .get("reason")
                .is_none_or(|v| bounded_string(Some(v), 96)) => {}
        "notification" => {
            if value
                .get("serviceUuid")
                .is_some_and(|v| v.as_str() != Some(profile.service.as_str()))
                || value
                    .get("characteristicUuid")
                    .is_some_and(|v| v.as_str() != Some(profile.notify.as_str()))
            {
                return None;
            }
            if !value["dataBase64"].as_str().is_some_and(valid_payload) {
                value["dataBase64"] = Value::Null;
            }
        }
        "error"
            if bounded_string(value.get("code"), 96)
                && bounded_string(value.get("message"), 256) => {}
        _ => return None,
    }
    Some(value)
}

#[module]
impl Hardware {
    /// One trusted application transport registers before any feature mounts.
    pub fn install_transport(
        callback: Callback<Value, Value>,
        _cx: &mut ModuleCx,
    ) -> Result<String, String> {
        let state = global::<TransportState>();
        if state.with_untracked(|s| s.0.is_some()) {
            return Err("Bluetooth transport already installed".into());
        }
        let token = random_id()?;
        state.set(TransportState(Some(Transport {
            token: token.clone(),
            callback,
        })));
        Ok(token)
    }
    pub async fn status(extension: String, scope: Value) -> Result<Value, String> {
        let scope = serde_json::from_value(scope).map_err(|_| "invalid Bluetooth scope")?;
        authorize(&extension, &scope)?;
        let registered = crate::extension_host::revision(&extension);
        let value = transport()?
            .callback
            .call_async(json!({"operation":"status","input":{}}))
            .await?;
        authorize(&extension, &scope)?;
        if crate::extension_host::revision(&extension) != registered {
            return Err("Bluetooth page changed".into());
        }
        Ok(value)
    }
    pub fn begin(
        extension: String,
        scope: Value,
        profile: String,
        listener: Callback<Value, ()>,
        _cx: &mut ModuleCx,
    ) -> Result<String, String> {
        let scope = serde_json::from_value(scope).map_err(|_| "invalid Bluetooth scope")?;
        if lifecycle() != Lifecycle::Active {
            return Err("Bluetooth requires a foreground user action".into());
        }
        let owner = authorize(&extension, &scope)?;
        let profile = owner
            .manifest()
            .ble
            .as_ref()
            .and_then(|spec| spec.profile(&profile))
            .cloned()
            .ok_or("Bluetooth profile is not declared")?;
        transport()?;
        discard();
        let id = random_id()?;
        global::<Active>().set(Active(Some(Session {
            id: id.clone(),
            diagnostic: Operation::start("ble", "ble.session"),
            revision: crate::extension_host::revision(&extension),
            owner: extension,
            scope,
            profile,
            listener,
        })));
        Ok(id)
    }
    pub async fn operation(
        extension: String,
        session_id: String,
        operation: String,
        request: Value,
    ) -> Result<Value, String> {
        let session = checked(&extension, &session_id)?;
        let mut input = operation_input(&session_id, &session.profile, &operation, request)?;
        // Only the trusted host can attach the independent diagnostic ID;
        // operation_input rejects extension-supplied extra fields.
        if let Some(trace) = session.diagnostic.trace_id() {
            input["diagnosticTraceId"] = json!(trace);
        }
        let transport = transport()?;
        let reason = match operation.as_str() {
            "scan.start" => Some("ble.scan_start"),
            "scan.stop" => Some("ble.scan_stop"),
            "connect" => Some("ble.connect"),
            "disconnect" => Some("ble.disconnect"),
            _ => None,
        };
        if let Some(reason) = reason {
            session.diagnostic.stage("started", reason);
        }
        let value = transport
            .callback
            .call_async(json!({"operation":operation,"input":input}))
            .await;
        if let Err(error) = checked(&extension, &session_id) {
            if let Some(reason) = reason {
                session.diagnostic.stage("cancelled", reason);
            }
            return Err(error);
        }
        if let Some(reason) = reason {
            session
                .diagnostic
                .stage(if value.is_ok() { "success" } else { "failed" }, reason);
        } else if operation == "write" && value.is_err() {
            session.diagnostic.stage("failed", "ble.write");
        }
        value
    }
    pub fn end(extension: String, session_id: String, _cx: &mut ModuleCx) {
        if let Some(session) = global::<Active>()
            .get_untracked()
            .0
            .filter(|session| session.id == session_id && session.owner == extension)
        {
            close(&session, "session_closed");
        }
    }
    pub fn receive_event(token: String, event: Value, _cx: &mut ModuleCx) {
        if !transport().is_ok_and(|transport| transport.token == token) {
            return;
        }
        let Some(session) = global::<Active>().get_untracked().0 else {
            return;
        };
        if event["sessionId"].as_str() != Some(session.id.as_str()) {
            return;
        }
        if !current(&session) {
            close(&session, "session_invalidated");
            return;
        }
        if let Some(value) = validated_event(&session.profile, event) {
            match (value["type"].as_str(), value["state"].as_str()) {
                (Some("connection"), Some("ready")) => {
                    session.diagnostic.stage("success", "ble.connection_ready")
                }
                (Some("connection"), Some("disconnected")) => {
                    if matches!(
                        value["reason"].as_str(),
                        Some("cancelled" | "replaced" | "app_background")
                    ) {
                        session.diagnostic.stage("cancelled", "ble.disconnect");
                    } else {
                        session.diagnostic.stage("failed", "ble.connection_lost");
                    }
                }
                (Some("connection"), Some("scan_stopped")) => {
                    session.diagnostic.stage("success", "ble.scan_stop")
                }
                (Some("error"), _) => session.diagnostic.stage("failed", "ble.transport_error"),
                _ => {}
            }
            // Dispatch after the module call returns so listeners can safely
            // close the lease or enqueue another hardware operation.
            session.listener.post(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> BleProfile {
        BleProfile {
            id: "device".into(),
            service: "00001234-0000-1000-8000-00805f9b34fb".into(),
            write: "00001235-0000-1000-8000-00805f9b34fb".into(),
            notify: "00001236-0000-1000-8000-00805f9b34fb".into(),
            name_prefixes: vec!["Device-A".into()],
        }
    }

    #[test]
    fn requests_cannot_override_a_reviewed_profile() {
        let profile = profile();
        let valid = operation_input(
            "lease",
            &profile,
            "connect",
            json!({"address":"01:23:ab:cd:ef:45"}),
        )
        .unwrap();
        assert_eq!(valid["address"], "01:23:AB:CD:EF:45");
        assert_eq!(valid["serviceUuid"], profile.service);
        assert_eq!(valid["sessionId"], "lease");
        assert!(
            operation_input(
                "lease",
                &profile,
                "connect",
                json!({"address":"01:23:AB:CD:EF:45", "serviceUuid":"another"})
            )
            .is_err()
        );
        assert!(operation_input("lease", &profile, "connect", json!({"address":"01:23:AB:CD:EF:45", "diagnosticTraceId":"00000000000000000000000000000000"})).is_err());
        assert!(
            operation_input("lease", &profile, "scan.start", json!({"timeoutMs":30001})).is_err()
        );
        assert!(operation_input("lease", &profile, "read", json!({})).is_err());
        assert!(
            operation_input(
                "lease",
                &profile,
                "write",
                json!({"dataBase64":STANDARD.encode([0;513])})
            )
            .is_err()
        );
        assert!(
            operation_input(
                "lease",
                &profile,
                "write",
                json!({"dataBase64":STANDARD.encode([0;512])})
            )
            .is_ok()
        );
    }

    #[test]
    fn notification_evidence_is_profile_scoped_and_bounded() {
        let profile = profile();
        let event = json!({"type":"notification","serviceUuid":profile.service,"characteristicUuid":profile.notify,"dataBase64":"AA=="});
        assert_eq!(validated_event(&profile, event.clone()).unwrap(), event);
        let invalid = json!({"type":"notification","serviceUuid":profile.service,"characteristicUuid":profile.write,"dataBase64":"AA=="});
        assert!(validated_event(&profile, invalid).is_none());
        let mut malformed = event;
        malformed["dataBase64"] = json!("not base64");
        assert!(validated_event(&profile, malformed).unwrap()["dataBase64"].is_null());
    }
}
