//! Host-owned model profiles, capture envelopes and backup formats, plus
//! compatibility exports of health models and calculations from navi-health.
//! Everything here is plain Rust and can be tested without an NSH engine.

mod recognition_failure;
pub use recognition_failure::ResponseFailure;

pub mod account;
pub mod backup;
pub mod backup_bundle;
pub mod favorite;
pub mod format;
pub mod legacy_meal;
pub mod meal;
pub mod money_format;
pub mod record_proposal;
pub mod review;
pub mod review_reading;
pub mod weight;
pub use navi_health::{catalog, nutrition, recognition, wearable};

/// Why a provider gave no usable reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// 401: the key is wrong or revoked.
    Unauthorized,
    /// 403: the key may not use this model or feature.
    Forbidden,
    /// 404: the base URL or the model does not exist.
    NotFound,
    /// 429: too many requests, or the quota is used up.
    RateLimited,
    /// 5xx: the provider could not handle the request.
    Server(u16),
    /// The provider rejected the request; keep only its HTTP status.
    Rejected(u16),
}

/// A safe error from one Review or model connection call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VisionFailure {
    /// The request could not reach the configured service.
    Offline,
    /// No reply in time.
    Timeout,
    /// The provider answered with an error.
    Provider(ProviderError),
    /// The answer was cut off by its length limit.
    Truncated,
    /// The model declined.
    Refused,
    /// A safe, typed diagnostic from response validation or transport.
    Response(ResponseFailure),
}

pub mod capture;
pub mod capture_evidence;
pub mod event_review;
pub mod extension_model;
pub mod extension_proposal;
