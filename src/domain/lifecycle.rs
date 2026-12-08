//! Resource lifecycle entities (v5 Phase 1 — Lifecycle Binding).
//!
//! The lifecycle layer wraps every long-lived resource (shells, commands,
//! transfers, forwards) with a small state machine that tracks the number
//! of MCP subscribers currently observing it. When the last subscriber
//! detaches and the policy opts in to refcount-driven release, the
//! adapter arms a configurable grace timer and ultimately closes the
//! resource if no subscriber re-attaches in time.
//!
//! ```text
//!                  on_subscribe                  on_unsubscribe
//!    Owned ────────────────────►  Observed ────────────────────► Releasing
//!      ▲                            │                                │
//!      │ on_subscribe (cancel grace)│                                │
//!      └────────────────────────────┘                                │
//!                                                                    │
//!                                       grace_until elapsed          ▼
//!                                       OR force_close            Closed
//! ```
//!
//! This module is **pure data**: no `Atomic*`, no `Arc`, no `Notify`. The
//! atomic state machine that drives concurrent transitions lives in the
//! adapter (`crate::adapters::lifecycle::refcount`). Use cases consume the
//! port surface (`crate::ports::lifecycle_policy::LifecyclePolicyPort`).
//!
//! The `ResourceKind` discriminator is re-exported from the subscriber
//! registry port so the domain layer does not duplicate the enum that the
//! v4 hexagonal core has already coalesced on.

use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::ports::resource_kind::ResourceKind;

/// Default grace window in milliseconds the adapter waits between the
/// last unsubscribe and the actual close.
///
/// Five seconds matches the v3 `MaxSessions` pacing buffer documented on
/// the `cancel_command` use case.
pub const DEFAULT_GRACE_MS: u32 = 5_000;

/// State of a tracked resource at a single point in time.
///
/// Transitions are observable via
/// [`crate::ports::lifecycle_policy::LifecyclePolicyPort::snapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum LifecycleState {
    /// The resource exists and has zero subscribers (or a positive
    /// `release_when_no_subs == false` policy keeps it pinned). Manual
    /// close paths transition directly from `Owned` to `Closed`.
    Owned = 0,
    /// At least one subscriber is currently observing the resource.
    Observed = 1,
    /// Subscribers dropped to zero, the policy requested release, and the
    /// adapter has armed a grace timer. A new subscribe before the timer
    /// fires cancels the timer and transitions back to [`Self::Observed`].
    Releasing = 2,
    /// The resource has been torn down and any cascade hook has fired.
    /// Terminal state; further `on_subscribe` calls return
    /// [`crate::domain::error::DomainError::ResourceGone`].
    Closed = 3,
}

/// Decode table indexed by the stable byte tag, in discriminant order.
const STATES: [LifecycleState; 4] = [
    LifecycleState::Owned,
    LifecycleState::Observed,
    LifecycleState::Releasing,
    LifecycleState::Closed,
];

impl LifecycleState {
    /// Stable byte tag used by the adapter's `AtomicU8` state encoding.
    /// Kept here so the adapter and domain layer agree on a single
    /// canonical encoding.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Owned => 0,
            Self::Observed => 1,
            Self::Releasing => 2,
            Self::Closed => 3,
        }
    }

    /// Decode a byte tag previously produced by [`Self::as_u8`]. Returns
    /// `None` for any other value so callers can flag the bug rather than
    /// silently coerce to a default state.
    #[must_use]
    pub fn from_u8(tag: u8) -> Option<Self> {
        STATES.get(usize::from(tag)).copied()
    }

    /// True when the state is terminal (no further transitions allowed).
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Closed)
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_GRACE_MS, LifecycleState, ResourceKind, STATES};

    // --- Encoding / decoding ----------------------------------------

    #[test]
    fn discriminants_match_as_u8() {
        // The table is the variant count: a missing entry fails here.
        assert_eq!(STATES.len(), 4);
        for (index, state) in STATES.iter().enumerate() {
            assert_eq!(usize::from(state.as_u8()), index);
            assert_eq!(usize::from(*state as u8), index);
            assert_eq!(LifecycleState::from_u8(*state as u8), Some(*state));
        }
    }

    #[test]
    fn state_encodes_to_distinct_u8_tags() {
        assert_eq!(LifecycleState::Owned.as_u8(), 0);
        assert_eq!(LifecycleState::Observed.as_u8(), 1);
        assert_eq!(LifecycleState::Releasing.as_u8(), 2);
        assert_eq!(LifecycleState::Closed.as_u8(), 3);
    }

    #[test]
    fn state_from_u8_round_trips() {
        for state in [
            LifecycleState::Owned,
            LifecycleState::Observed,
            LifecycleState::Releasing,
            LifecycleState::Closed,
        ] {
            assert_eq!(LifecycleState::from_u8(state.as_u8()), Some(state));
        }
    }

    #[test]
    fn state_from_u8_rejects_unknown_tag() {
        assert!(LifecycleState::from_u8(4).is_none());
        assert!(LifecycleState::from_u8(255).is_none());
    }

    #[test]
    fn closed_is_the_only_terminal_state() {
        assert!(LifecycleState::Closed.is_terminal());
        assert!(!LifecycleState::Owned.is_terminal());
        assert!(!LifecycleState::Observed.is_terminal());
        assert!(!LifecycleState::Releasing.is_terminal());
    }

    // --- Equality, hashability, copy --------------------------------

    #[test]
    fn state_is_copy_and_hashable() {
        let mut set = std::collections::HashSet::new();
        set.insert(LifecycleState::Owned);
        set.insert(LifecycleState::Owned);
        set.insert(LifecycleState::Observed);
        assert_eq!(set.len(), 2);
        // Copy: a literal value can be passed twice without moving.
        let a = LifecycleState::Owned;
        let b = a;
        assert_eq!(a, b);
    }

    #[test]
    fn state_serde_uses_snake_case_strings() {
        let json = serde_json::to_string(&LifecycleState::Releasing).expect("serialize");
        assert_eq!(json, "\"releasing\"");
        let back: LifecycleState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, LifecycleState::Releasing);
    }

    #[test]
    fn state_serde_round_trips_every_variant() {
        for state in [
            LifecycleState::Owned,
            LifecycleState::Observed,
            LifecycleState::Releasing,
            LifecycleState::Closed,
        ] {
            let json = serde_json::to_string(&state).expect("ser");
            let back: LifecycleState = serde_json::from_str(&json).expect("de");
            assert_eq!(back, state);
        }
    }

    #[test]
    fn resource_kind_can_be_paired_with_lifecycle_state() {
        // Sanity-check that the re-exported `ResourceKind` is hashable
        // alongside `LifecycleState` so the adapter can key its
        // `DashMap<(ResourceKind, String), _>` storage off both.
        let mut set = std::collections::HashSet::new();
        set.insert((ResourceKind::Shell, LifecycleState::Owned));
        set.insert((ResourceKind::Shell, LifecycleState::Owned));
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn default_grace_ms_constant_matches_five_seconds() {
        assert_eq!(DEFAULT_GRACE_MS, 5_000);
    }

    #[test]
    fn state_pretty_serialises_distinct_variants() {
        let owned = serde_json::to_string(&LifecycleState::Owned).expect("ser");
        let observed = serde_json::to_string(&LifecycleState::Observed).expect("ser");
        let releasing = serde_json::to_string(&LifecycleState::Releasing).expect("ser");
        let closed = serde_json::to_string(&LifecycleState::Closed).expect("ser");
        let mut sorted = vec![owned, observed, releasing, closed];
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            sorted.len(),
            4,
            "every variant must serialise to a distinct token"
        );
    }

    #[test]
    fn lifecycle_state_implements_debug_for_logging() {
        // Touching Debug satisfies the `missing_debug_implementations`
        // expectation and lets the adapter emit informative tracing
        // output during transitions.
        let s = LifecycleState::Observed;
        let dbg = format!("{s:?}");
        assert!(dbg.contains("Observed"));
    }

    #[test]
    fn state_ordering_via_as_u8_is_strictly_monotonic() {
        // Used by tracing assertions: `state_old.as_u8() <= state_new.as_u8()`
        // is NOT a guaranteed monotonic transition (Releasing -> Observed
        // moves backwards), but the byte tags themselves must be a totally
        // ordered set so the AtomicU8 storage can use compare_exchange
        // without ambiguity.
        let mut tags = vec![
            LifecycleState::Owned.as_u8(),
            LifecycleState::Observed.as_u8(),
            LifecycleState::Releasing.as_u8(),
            LifecycleState::Closed.as_u8(),
        ];
        tags.sort_unstable();
        tags.dedup();
        assert_eq!(tags.len(), 4);
    }

    #[test]
    fn resource_kind_re_export_matches_subscriber_registry_enum() {
        // Documents the architectural decision: the lifecycle layer
        // reuses `ResourceKind` from the subscription port surface
        // instead of declaring a parallel enum. Compile-time check only.
        let _shell: ResourceKind = ResourceKind::Shell;
        let _command: ResourceKind = ResourceKind::Command;
        let _transfer: ResourceKind = ResourceKind::Transfer;
        let _forward: ResourceKind = ResourceKind::Forward;
        let _session: ResourceKind = ResourceKind::Session;
    }
}
