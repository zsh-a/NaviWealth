//! Grant- and revision-scoped access to the host-owned reviewed measurements.
use navi_extensions::{Permission, Scope};
use navi_health::{bodycomp::Algorithm, measurement::UserProfile};
use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    extension_host::{bridge::native_pages, revision},
    features::{health::measurements as data, settings::preferences as settings},
    i18n::catalog::copy,
};

#[derive(Clone)]
struct Lease {
    token: String,
    source: data::Source,
    scope: Scope,
    revision: (u64, u64),
}

#[derive(Clone, Default)]
struct ActiveLease(Option<Lease>);
impl PartialEq for ActiveLease {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ref().map(|lease| &lease.token) == other.0.as_ref().map(|lease| &lease.token)
    }
}

#[derive(Clone, Default, PartialEq)]
struct Confirming(Option<String>);

fn confirming(token: &str) -> bool {
    global::<Confirming>().with(|value| value.0.as_deref() == Some(token))
}

/// Hold the normal modal exclusion gate throughout the actual owner decision.
struct ConfirmationGuard {
    signal: Signal<Confirming>,
    modal: Box<dyn Fn(bool)>,
}

impl ConfirmationGuard {
    fn new(token: &str) -> Result<Self, String> {
        let signal = global::<Confirming>();
        if signal.get_untracked().0.is_some() {
            return Err("measurement_confirmation_pending".into());
        }
        let modal =
            crate::shell::presentation::modal_lease(crate::shell::presentation::ModalRole::Consent);
        signal.set(Confirming(Some(token.into())));
        modal(true);
        Ok(Self {
            signal,
            modal: Box::new(modal),
        })
    }
}
impl Drop for ConfirmationGuard {
    fn drop(&mut self) {
        (self.modal)(false);
        self.signal.try_set(Confirming::default());
    }
}

fn authorized(lease: &Lease) -> bool {
    let id = &lease.source.extension;
    lifecycle() == nsh_core::platform::Lifecycle::Active
        && revision(id) == lease.revision
        && native_pages::active(id, &lease.scope)
        && !(if confirming(&lease.token) {
            crate::shell::record_actions::unrelated_overlay_open()
        } else {
            crate::shell::record_actions::overlay_open()
        })
        && native_pages::visual_extension(id, &lease.scope)
            .is_ok_and(|owner| owner.granted.contains(&Permission::WriteMeasurementDrafts))
}

fn retire(token: &str) {
    let lease = global::<ActiveLease>();
    if lease
        .get_untracked()
        .0
        .is_some_and(|lease| lease.token == token)
    {
        data::clear_live();
        lease.set(ActiveLease::default());
    }
}

pub(in crate::extension_host) fn invalidate_owner(id: &str) {
    if let Some(lease) = global::<ActiveLease>().get_untracked().0
        && lease.source.extension == id
    {
        retire(&lease.token);
    }
}

fn current(token: &str) -> Result<Lease, String> {
    let lease = global::<ActiveLease>()
        .get_untracked()
        .0
        .filter(|lease| lease.token == token)
        .ok_or("measurement page is no longer active")?;
    if !authorized(&lease) {
        retire(token);
        return Err("measurement page revision changed".into());
    }
    Ok(lease)
}

/// Observe navigation, lifecycle, and registry changes even without an incoming
/// callback. A stopped publisher can keep its completed draft, never its lease.
pub(crate) fn watch() {
    effect(move || {
        if let Some(lease) = global::<ActiveLease>().get().0
            && !authorized(&lease)
        {
            untracked(|| retire(&lease.token));
        }
    });
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Algorithms,
    SetAlgorithm {
        id: String,
    },
    Profile,
    OpenProfile,
    Begin {
        device: data::Device,
    },
    Publish {
        session_id: String,
        evidence: Option<data::Evidence>,
    },
    Pending,
    Latest,
    Reestimate {
        session_id: String,
        token: String,
        id: String,
    },
    Confirm {
        session_id: String,
        token: String,
        replace_existing: bool,
    },
    Pause {
        session_id: String,
    },
    Cancel {
        session_id: String,
    },
    Invalidate {
        session_id: String,
    },
}

#[derive(Serialize)]
struct AlgorithmOption {
    id: String,
    name: String,
    description: String,
    experimental: bool,
}
fn algorithm_option(algorithm: Algorithm) -> AlgorithmOption {
    AlgorithmOption {
        id: algorithm.id().into(),
        name: data::algorithm_name(algorithm).into(),
        description: data::algorithm_description(algorithm).into(),
        experimental: algorithm.experimental(),
    }
}
fn profile() -> Option<UserProfile> {
    let profile = UserProfile {
        height_cm: settings::height_cm()?,
        age_years: settings::age_years()?,
        sex: settings::sex()?,
    };
    profile.valid().then_some(profile)
}
fn preview(value: &data::Preview) -> Value {
    let algorithm = value
        .measurement
        .algorithm()
        .expect("validated measurement");
    json!({
        "source": value.source,
        "session_id": value.session_id,
        "token": value.token,
        "day": value.day,
        "measured_at_ms": value.measured_at_ms,
        "device": value.device,
        "measurement": value.measurement,
        "existing_kg": value.existing_kg,
        "summary": value.measurement.summary(),
        "algorithm": algorithm_option(algorithm),
        "algorithm_unavailable": value.measurement.resistance_ohm.is_some() && value.measurement.metrics.is_none(),
    })
}

fn confirmation_description(value: &data::Preview) -> String {
    let measurement = &value.measurement;
    let kg = measurement.weight_kg();
    let mut lines = vec![
        value.day.to_string(),
        format!(
            "{kg:.3} kg · {} {:.1} kg",
            copy("saved weight", "保存体重"),
            navi_health::weight::records::rounded(kg)
        ),
        value.device.name.clone(),
    ];
    if let Some(existing) = value.existing_kg {
        lines.push(format!(
            "{} {existing:.1} kg",
            copy("Replace existing weight", "替换已有体重")
        ));
    }
    if let Some(metrics) = &measurement.metrics {
        lines.push(format!(
            "{} {:.1}% · {} {:.1}% · {} {:.1}%",
            copy("Body fat", "体脂"),
            metrics.body_fat_percent,
            copy("Muscle", "肌肉"),
            metrics.muscle_percent,
            copy("Water", "水分"),
            metrics.water_percent,
        ));
        if let Some(algorithm) = measurement.algorithm() {
            lines.push(data::algorithm_name(algorithm).into());
        }
    } else {
        lines.push(
            copy(
                "Weight only · no composition estimate",
                "仅体重 · 无体成分估计",
            )
            .into(),
        );
    }
    lines.join("\n")
}

fn confirmation_error(error: String) -> String {
    match error.as_str() {
        "Local data unavailable"
        | "Could not save the measurement. Check device storage and try again." => {
            "storage_unavailable".into()
        }
        _ => "stale_measurement".into(),
    }
}

async fn confirm(
    lease: &Lease,
    session_id: &str,
    token: &str,
    replace_existing: bool,
) -> Result<Value, String> {
    let source = &lease.source;
    let review = match data::confirmation_review(source, session_id, token, replace_existing)
        .map_err(confirmation_error)?
    {
        data::ConfirmationReview::AlreadySaved(result) => return Ok(json!(result)),
        data::ConfirmationReview::Pending(review) => review,
    };
    let guard = ConfirmationGuard::new(&lease.token)?;
    let action = if review.existing_kg.is_some() {
        copy("Replace measurement", "替换测量")
    } else {
        copy("Save measurement", "保存测量")
    };
    let answer = nsh_base::alert_dialog()
        .title(copy("Confirm measurement", "确认测量"))
        .description(confirmation_description(&review))
        .cancel("cancel", crate::i18n::s().cancel)
        .action("confirm", action)
        .show()
        .await;
    drop(guard);
    if !answer.is_ok_and(|value| value.action.as_deref() == Some("confirm")) {
        return Err("measurement_cancelled".into());
    }
    // Navigation, grant changes, body edits and refreshed evidence may all have
    // invalidated the review while the system confirmation was displayed.
    current(&lease.token)?;
    let result =
        data::confirm(source, session_id, token, replace_existing).map_err(confirmation_error)?;
    Ok(json!(result))
}

#[module]
pub struct Measurements;

#[module]
impl Measurements {
    /// Bind a measurement client to the active approved visual revision.
    /// A second mount cannot keep publishing through the previous client.
    pub fn open(extension: String, scope: Value, _cx: &mut ModuleCx) -> Result<String, String> {
        let scope: Scope =
            serde_json::from_value(scope).map_err(|_| "invalid measurement scope")?;
        let owner = native_pages::visual_extension(&extension, &scope)?;
        if lifecycle() != nsh_core::platform::Lifecycle::Active
            || crate::shell::record_actions::overlay_open()
            || !native_pages::active(&extension, &scope)
            || !owner.granted.contains(&Permission::WriteMeasurementDrafts)
        {
            return Err("measurement permission is not granted to the active page".into());
        }
        let token = data::random_id()?;
        let lease = Lease {
            token: token.clone(),
            source: data::Source {
                extension: extension.clone(),
                version: owner.manifest().version.clone(),
            },
            scope,
            revision: revision(&extension),
        };
        data::clear_live();
        global::<ActiveLease>().set(ActiveLease(Some(lease)));
        Ok(token)
    }

    /// Release exactly this client; asynchronous cleanup after navigation is safe.
    pub fn close(lease: String, _cx: &mut ModuleCx) {
        retire(&lease);
    }

    /// Only exact normalized evidence crosses this boundary. Draft IDs,
    /// confirmation tokens, profile snapshots, estimates and times are native.
    pub async fn request(lease: String, request: Value) -> Result<Value, String> {
        let lease = current(&lease)?;
        let source = &lease.source;
        let request: Request = match Request::deserialize(&request) {
            Ok(value) => value,
            Err(_) => {
                if request["type"] == "publish"
                    && let Some(id) = request["session_id"].as_str()
                {
                    data::invalidate(source, id)?;
                }
                return Err("invalid measurement request".into());
            }
        };
        if confirming(&lease.token)
            && !matches!(
                &request,
                Request::Publish { .. }
                    | Request::Pause { .. }
                    | Request::Cancel { .. }
                    | Request::Invalidate { .. }
            )
        {
            return Err("measurement_confirmation_pending".into());
        }
        match request {
            Request::Algorithms => Ok(json!({
                "selected": settings::scale_algorithm().id(),
                "options": Algorithm::ALL.into_iter().map(algorithm_option).collect::<Vec<_>>()
            })),
            Request::SetAlgorithm { id } => {
                let algorithm = Algorithm::from_id(&id).ok_or("unknown_algorithm")?;
                settings::edit(|s| s.scale_algorithm = algorithm)
                    .map_err(|_| "storage_unavailable")?;
                Ok(Value::Null)
            }
            Request::Profile => Ok(json!(profile())),
            Request::OpenProfile => {
                crate::shell::actions::Open::BodyProfile.present();
                Ok(Value::Null)
            }
            Request::Begin { device } => {
                if profile().is_none() {
                    return Err("incomplete_profile".into());
                }
                Ok(json!(data::begin(source, device)?))
            }
            Request::Publish {
                session_id,
                evidence,
            } => Ok(json!(
                data::publish(source, &session_id, evidence)?
                    .as_ref()
                    .map(preview)
            )),
            Request::Latest => Ok(json!(data::latest_confirmed(source).as_ref().map(preview))),
            Request::Pending => Ok(json!(data::pending(source)?.as_ref().map(preview))),
            Request::Reestimate {
                session_id,
                token,
                id,
            } => {
                let algorithm = Algorithm::from_id(&id).ok_or("unknown_algorithm")?;
                Ok(preview(&data::reestimate(
                    source,
                    &session_id,
                    &token,
                    algorithm,
                )?))
            }
            Request::Confirm {
                session_id,
                token,
                replace_existing,
            } => confirm(&lease, &session_id, &token, replace_existing).await,
            Request::Pause { session_id } => {
                data::pause(source, &session_id);
                Ok(Value::Null)
            }
            Request::Cancel { session_id } => {
                data::cancel(source, &session_id)?;
                Ok(Value::Null)
            }
            Request::Invalidate { session_id } => {
                data::invalidate(source, &session_id)?;
                Ok(Value::Null)
            }
        }
    }
}
