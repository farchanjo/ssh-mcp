//! Policy enums consumed by use cases.
//!
//! Pure value objects with no dependencies on the runtime so they can be
//! tested in isolation.

use serde::{Deserialize, Serialize};

/// Reuse strategy applied by `connect_session` when an existing session
/// already matches the requested identity triple `(host, port, username)`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReusePolicy {
    /// Surface candidate matches to the caller without taking action.
    #[default]
    Suggest,
    /// Reuse the first matching session automatically.
    Auto,
    /// Always open a fresh session regardless of matches.
    ForceNew,
}

#[cfg(test)]
mod tests {
    use super::ReusePolicy;

    #[test]
    fn default_reuse_policy_is_suggest() {
        assert_eq!(ReusePolicy::default(), ReusePolicy::Suggest);
    }

    #[test]
    fn reuse_policy_serde_uses_snake_case() {
        let json = serde_json::to_string(&ReusePolicy::ForceNew).expect("serialise");
        assert_eq!(json, "\"force_new\"");
        let parsed: ReusePolicy = serde_json::from_str("\"auto\"").expect("deserialise");
        assert_eq!(parsed, ReusePolicy::Auto);
    }
}
