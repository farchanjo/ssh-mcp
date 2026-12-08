//! Lifetime knob applied to a lane.

use serde::{Deserialize, Serialize};

/// Lifetime knob applied to a lane.
///
/// [`Self::Manual`] mirrors v4 behaviour: the lane lives until the
/// consumer explicitly unsubscribes. [`Self::AutoClose`] ties the
/// lane lifetime to a grace window measured from the last consumer
/// interaction. [`Self::Lease`] caps the absolute lifetime regardless
/// of activity (Phase 3 wiring).
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum SubscriptionLifetime {
    /// Default: lane stays open until explicit unsubscribe.
    #[default]
    Manual,
    /// Auto-close after `grace_ms` of consumer inactivity.
    AutoClose {
        /// Grace window in milliseconds.
        grace_ms: u32,
    },
    /// Hard cap on lane lifetime regardless of activity.
    Lease {
        /// TTL in seconds.
        ttl_secs: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::SubscriptionLifetime;

    #[test]
    fn subscription_lifetime_default_is_manual() {
        assert_eq!(
            SubscriptionLifetime::default(),
            SubscriptionLifetime::Manual
        );
    }

    #[test]
    fn subscription_lifetime_manual_serde() {
        let lt = SubscriptionLifetime::Manual;
        let json = serde_json::to_string(&lt).expect("ser");
        let back: SubscriptionLifetime = serde_json::from_str(&json).expect("de");
        assert_eq!(back, lt);
    }

    #[test]
    fn subscription_lifetime_auto_close_serde() {
        let lt = SubscriptionLifetime::AutoClose { grace_ms: 5_000 };
        let json = serde_json::to_string(&lt).expect("ser");
        let back: SubscriptionLifetime = serde_json::from_str(&json).expect("de");
        assert_eq!(back, lt);
    }

    #[test]
    fn subscription_lifetime_lease_serde() {
        let lt = SubscriptionLifetime::Lease { ttl_secs: 60 };
        let json = serde_json::to_string(&lt).expect("ser");
        let back: SubscriptionLifetime = serde_json::from_str(&json).expect("de");
        assert_eq!(back, lt);
    }

    #[test]
    fn subscription_lifetime_carries_grace_ms_field_in_json() {
        let lt = SubscriptionLifetime::AutoClose { grace_ms: 1_500 };
        let json = serde_json::to_string(&lt).expect("ser");
        assert!(
            json.contains("\"grace_ms\":1500"),
            "missing grace_ms field: {json}"
        );
    }

    #[test]
    fn subscription_lifetime_is_copy_and_hashable() {
        let lt = SubscriptionLifetime::AutoClose { grace_ms: 1_000 };
        let twin = lt;
        assert_eq!(lt, twin);
        let mut set = std::collections::HashSet::new();
        set.insert(SubscriptionLifetime::Manual);
        set.insert(SubscriptionLifetime::Manual);
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn subscription_lifetime_advertises_schema() {
        let schema = schemars::schema_for!(SubscriptionLifetime);
        let s = serde_json::to_string(&schema).expect("ser");
        assert!(s.contains("manual"));
    }
}
