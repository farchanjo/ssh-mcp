//! Lifecycle states of a port forwarder.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Lifecycle states of a port forwarder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForwardStatus {
    /// Forwarder is accepting connections.
    Running,
    /// Forwarder was stopped (either by the operator or by session shutdown).
    Stopped,
    /// Forwarder failed to start or terminated due to an error.
    Failed,
}

impl fmt::Display for ForwardStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Running => f.write_str("running"),
            Self::Stopped => f.write_str("stopped"),
            Self::Failed => f.write_str("failed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ForwardStatus;

    #[test]
    fn forward_status_display() {
        assert_eq!(ForwardStatus::Running.to_string(), "running");
        assert_eq!(ForwardStatus::Stopped.to_string(), "stopped");
        assert_eq!(ForwardStatus::Failed.to_string(), "failed");
    }
}
