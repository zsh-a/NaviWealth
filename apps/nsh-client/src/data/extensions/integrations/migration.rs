//! Retire the historical connection namespace; never authorizes transport.
use super::*;

/// One-time data migration only. The old key is parked under its original
/// declared origins; new package/grants are reviewed before any transport.
pub(super) fn migrate_legacy_connection() {
    let id = "garmin-health";
    let Some(key) = Storage::get_item("secret.garmin-key.v1") else {
        return;
    };
    let origins = vec![
        "https://personal.connectapi.garmin.com".into(),
        "https://personal.connectapi.garmin.cn".into(),
    ];
    if Storage::get_item(&credential_key(id)).is_none() && !key.is_empty() {
        let saved = Credential {
            secret: key,
            origins,
        };
        if let Ok(raw) = serde_json::to_string(&saved) {
            if Storage::set_item(credential_key(id), raw).is_err() {
                return;
            }
        } else {
            return;
        }
    }
    // Provider-specific historical metadata is retained only as inert state.
    if Storage::get_item(&metadata_key(id)).is_none() {
        let link = Storage::get_item("garmin.v1")
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .unwrap_or_default();
        let mut coverage = Storage::get_item("garmin.coverage.v1")
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| serde_json::from_value::<Vec<DateSpan>>(v["spans"].clone()).ok())
            .unwrap_or_default();
        let last = link["last_sync_ms"].as_i64();
        let last_day = last.map(clock::day_of);
        if link["energy_history_synced"].as_bool() == Some(true)
            && let Some(day) = last_day
            && let Some(span) = DateSpan::new(day.plus_days(-29), day)
        {
            coverage.push(span);
        }
        coverage = merge_spans(coverage);
        let state = json!({"region":link["region"],"last_sync_ms":last,"last_sync_day":last_day.map(|d|d.to_string()),"energy_history_synced":link["energy_history_synced"],"covered":coverage});
        let meta = Metadata {
            epoch: metadata_epoch(),
            state,
            coverage,
            last_success_ms: last,
        };
        if save_meta(id, &meta).is_err() {
            return;
        }
    }
    Storage::remove_item("secret.garmin-key.v1");
    Storage::remove_item("garmin.v1");
    Storage::remove_item("garmin.coverage.v1");
}
