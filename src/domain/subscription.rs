//! Subscription primitives for the v5 channel-mux layer (Phase 2).
//!
//! v4 keys subscriber state on `(PeerId, Uri)` pairs — at most one
//! logical subscription per peer per resource. v5 introduces a
//! per-call [`SubId`] (`UUIDv7`) so a single peer can fan out to N
//! independent consumers (different filters, lag policies,
//! lifetimes), with self-attributing stats.
//!
//! This module is **pure data**: no `tokio`, no `Arc`, no `Atomic*`.
//! The atomic counters that drive the live lane state live in the
//! adapter (`crate::adapters::subscription::subscriber_lane`); the
//! [`crate::domain::subscriber_stats::SubscriberStats`] struct here is the read-only snapshot returned
//! by the port surface.
//!
//! See [ADR 0004](../docs/adr/0004-channel-mux-fairness.md) and
//! [ADR 0006](../docs/adr/0006-backpressure-policies.md) for the spec.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Stable, dyn-safe subscriber identifier minted at subscribe time.
///
/// Wraps a `UUIDv7` so identifiers are time-ordered (helpful for
/// closest-match `SUB_NOT_FOUND` suggestions and audit logs). The
/// adapter mints the value via the [`crate::ports::id_generator::IdGeneratorPort`]
/// surface — the domain layer never imports `uuid`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct SubId(String);

impl SubId {
    /// Wrap a raw identifier string. The caller is responsible for
    /// supplying a `UUIDv7` — production wiring goes through the
    /// [`crate::ports::id_generator::IdGeneratorPort`]; tests can
    /// use any opaque string.
    #[must_use]
    pub const fn new(id: String) -> Self {
        Self(id)
    }

    /// Borrow the underlying string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consume the wrapper and return the owned [`String`].
    #[must_use]
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for SubId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::SubId;

    // --- SubId ------------------------------------------------------

    #[test]
    fn sub_id_round_trips_via_serde() {
        let id = SubId::new("019028a3-0000-7abc-8def-000000000001".to_string());
        let json = serde_json::to_string(&id).expect("ser");
        let back: SubId = serde_json::from_str(&json).expect("de");
        assert_eq!(back, id);
    }

    #[test]
    fn sub_id_serde_is_transparent_string() {
        let id = SubId::new("abc".to_string());
        let json = serde_json::to_string(&id).expect("ser");
        assert_eq!(json, "\"abc\"");
    }

    #[test]
    fn sub_id_as_str_borrows_inner() {
        let id = SubId::new("xyz".to_string());
        assert_eq!(id.as_str(), "xyz");
    }

    #[test]
    fn sub_id_into_inner_consumes() {
        let id = SubId::new("zzz".to_string());
        let owned = id.into_inner();
        assert_eq!(owned, "zzz");
    }

    #[test]
    fn sub_id_display_renders_inner_string() {
        let id = SubId::new("disp".to_string());
        assert_eq!(format!("{id}"), "disp");
    }

    #[test]
    fn sub_id_is_hashable_for_dashmap_keys() {
        let mut set = std::collections::HashSet::new();
        set.insert(SubId::new("a".to_string()));
        set.insert(SubId::new("a".to_string()));
        set.insert(SubId::new("b".to_string()));
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn sub_id_clone_preserves_value() {
        let id = SubId::new("clone".to_string());
        let twin = id.clone();
        assert_eq!(id, twin);
    }

    #[test]
    fn sub_id_debug_includes_value() {
        let id = SubId::new("dbg".to_string());
        let rendered = format!("{id:?}");
        assert!(rendered.contains("dbg"), "{rendered}");
    }

    // --- LagPolicy --------------------------------------------------

    #[test]
    fn sub_id_advertises_schema() {
        let schema = schemars::schema_for!(SubId);
        let s = serde_json::to_string(&schema).expect("ser");
        assert!(!s.is_empty());
    }
}
