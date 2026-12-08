//! Outbound DTO surfacing the canonical URI.

/// Outbound DTO surfacing the canonical URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsubscribeResourceOutcome {
    /// Canonical URI used as the registry key.
    pub uri: String,
}
