//! Read-only lifecycle snapshot returned for diagnostics.

use crate::domain::lifecycle::LifecycleState;
use crate::domain::lifecycle_policy::LifecyclePolicy;
use serde::{Deserialize, Serialize};

/// Read-only snapshot returned by
/// [`crate::ports::lifecycle_policy::LifecyclePolicyPort::snapshot`] for
/// diagnostics, MCP `sub_stats` rendering and integration tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LifecycleSnapshot {
    /// Current state of the resource.
    pub state: LifecycleState,
    /// Number of subscribers currently attached.
    pub sub_count: usize,
    /// Milliseconds remaining on the grace timer when the state is
    /// [`LifecycleState::Releasing`]. `None` for any other state.
    pub grace_remaining_ms: Option<u32>,
    /// Policy in effect at the moment of the snapshot.
    pub policy: LifecyclePolicy,
}

#[cfg(test)]
mod tests {
    use super::LifecycleSnapshot;
    use crate::domain::lifecycle_policy::LifecyclePolicy;
    use crate::domain::lifecycle_snapshot::LifecycleState;

    #[test]
    fn snapshot_round_trips_via_serde() {
        let snap = LifecycleSnapshot {
            state: LifecycleState::Observed,
            sub_count: 3,
            grace_remaining_ms: None,
            policy: LifecyclePolicy::release_default_grace(),
        };
        let json = serde_json::to_string(&snap).expect("ser");
        let back: LifecycleSnapshot = serde_json::from_str(&json).expect("de");
        assert_eq!(back, snap);
    }

    #[test]
    fn snapshot_grace_remaining_only_set_in_releasing_state_in_practice() {
        // The struct itself does not enforce the invariant — the adapter
        // promises to populate `grace_remaining_ms` only when the state
        // is `Releasing`. We verify that callers can construct both
        // shapes so smaller LLMs are not blocked by a runtime guard.
        let owned = LifecycleSnapshot {
            state: LifecycleState::Owned,
            sub_count: 0,
            grace_remaining_ms: None,
            policy: LifecyclePolicy::default(),
        };
        let releasing = LifecycleSnapshot {
            state: LifecycleState::Releasing,
            sub_count: 0,
            grace_remaining_ms: Some(2_500),
            policy: LifecyclePolicy::release_default_grace(),
        };
        assert_eq!(owned.state, LifecycleState::Owned);
        assert_eq!(releasing.grace_remaining_ms, Some(2_500));
    }

    #[test]
    fn snapshot_sub_count_zero_in_owned_state_is_legal() {
        let snap = LifecycleSnapshot {
            state: LifecycleState::Owned,
            sub_count: 0,
            grace_remaining_ms: None,
            policy: LifecyclePolicy::default(),
        };
        assert_eq!(snap.sub_count, 0);
    }

    #[test]
    fn snapshot_sub_count_supports_high_subscriber_counts() {
        let snap = LifecycleSnapshot {
            state: LifecycleState::Observed,
            sub_count: 1_024,
            grace_remaining_ms: None,
            policy: LifecyclePolicy::default(),
        };
        assert_eq!(snap.sub_count, 1_024);
    }

    #[test]
    fn snapshot_with_all_fields_deserialises_strictly() {
        let raw = "{\"state\":\"releasing\",\"sub_count\":2,\"grace_remaining_ms\":1500,\"policy\":{\"release_when_no_subs\":true,\"grace_ms\":5000,\"cascade_session\":false}}";
        let parsed: LifecycleSnapshot = serde_json::from_str(raw).expect("parse");
        assert_eq!(parsed.state, LifecycleState::Releasing);
        assert_eq!(parsed.sub_count, 2);
        assert_eq!(parsed.grace_remaining_ms, Some(1_500));
        assert!(parsed.policy.release_when_no_subs);
    }

    #[test]
    fn lifecycle_snapshot_implements_debug_for_logging() {
        let snap = LifecycleSnapshot {
            state: LifecycleState::Owned,
            sub_count: 0,
            grace_remaining_ms: None,
            policy: LifecyclePolicy::default(),
        };
        let dbg = format!("{snap:?}");
        assert!(dbg.contains("LifecycleSnapshot"));
    }

    #[test]
    fn snapshot_clone_creates_independent_copy() {
        let original = LifecycleSnapshot {
            state: LifecycleState::Releasing,
            sub_count: 1,
            grace_remaining_ms: Some(500),
            policy: LifecyclePolicy::default(),
        };
        let twin = original;
        assert_eq!(original, twin);
    }

    #[test]
    fn snapshot_grace_remaining_ms_is_optional_u32() {
        // The tunable grace window fits in u32 (max ~49 days), enough
        // for any realistic lifecycle TTL while keeping the snapshot
        // compact when serialised over JSON.
        let snap = LifecycleSnapshot {
            state: LifecycleState::Releasing,
            sub_count: 0,
            grace_remaining_ms: Some(u32::MAX),
            policy: LifecyclePolicy::release_default_grace(),
        };
        assert_eq!(snap.grace_remaining_ms, Some(u32::MAX));
    }
}
