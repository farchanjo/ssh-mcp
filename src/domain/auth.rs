//! Authentication outcome surfaced by the
//! [`crate::ports::auth_strategy::AuthStrategyPort`] chain.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Result of a single authentication attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthOutcome {
    /// Server accepted the credentials.
    Authenticated,
    /// Server rejected the credentials (continue down the strategy chain).
    Rejected,
}

impl fmt::Display for AuthOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authenticated => f.write_str("authenticated"),
            Self::Rejected => f.write_str("rejected"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AuthOutcome;

    #[test]
    fn auth_outcome_display() {
        assert_eq!(AuthOutcome::Authenticated.to_string(), "authenticated");
        assert_eq!(AuthOutcome::Rejected.to_string(), "rejected");
    }
}
