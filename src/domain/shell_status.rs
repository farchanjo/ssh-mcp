//! Lifecycle states of an interactive shell session.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Lifecycle states of an interactive shell session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellStatus {
    /// Shell is open and accepting input.
    Open,
    /// Shell has been closed (either by the operator or by the inactivity TTL).
    Closed,
}

impl fmt::Display for ShellStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => f.write_str("open"),
            Self::Closed => f.write_str("closed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::adapters::ssh::internal::shell_status::ShellStatus;

    #[test]
    fn shell_status_display_matches_serde() {
        assert_eq!(ShellStatus::Open.to_string(), "open");
        assert_eq!(ShellStatus::Closed.to_string(), "closed");
    }
}
