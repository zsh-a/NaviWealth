//! Model failures shared by conversation, connection tests and review.
mod recognition_failure;
pub use recognition_failure::ResponseFailure;

/// Why a provider gave no usable reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// 401: the key is wrong or revoked.
    Unauthorized,
    /// 403: the key may not use this model or feature.
    Forbidden,
    /// Explicit provider errors can also arrive in a successful HTTP stream.
    PermissionDenied,
    ModelNotFound,
    ToolsUnsupported,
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
