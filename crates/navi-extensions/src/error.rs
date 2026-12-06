//! Why an extension run did not produce outputs.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExtError {
    #[error("the extension ran past its time budget")]
    Timeout,
    #[error("the extension ran out of memory")]
    OutOfMemory,
    #[error("the extension overflowed its stack")]
    StackOverflow,
    #[error("the extension threw: {0}")]
    Script(String),
    #[error("the extension returned an invalid result: {0}")]
    InvalidOutput(String),
    #[error("invalid extension input: {0}")]
    InvalidInput(String),
    #[error("extension capability is not granted or declared")]
    CapabilityUnavailable,
    #[error("the extension is not installed")]
    NotInstalled,
    #[error("an extension dependency is unavailable")]
    DependencyUnavailable,
    #[error("the extension was disabled after repeated failures")]
    Disabled,
    #[error("the extension host has stopped")]
    HostStopped,
}

impl ExtError {
    /// Maps an engine exception message to its kind.
    pub(crate) fn from_exception(message: String) -> Self {
        let lower = message.to_lowercase();
        if lower.contains("interrupted") {
            ExtError::Timeout
        } else if lower.contains("out of memory") {
            ExtError::OutOfMemory
        } else if lower.contains("stack")
            && (lower.contains("exceeded") || lower.contains("overflow"))
        {
            ExtError::StackOverflow
        } else {
            ExtError::Script(message)
        }
    }
}
