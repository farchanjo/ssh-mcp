//! Backpressure strategy applied to a per-lane mpsc buffer.

use serde::{Deserialize, Serialize};

/// Backpressure strategy applied to a per-[`crate::domain::subscription::SubId`] lane when its
/// mpsc buffer fills.
///
/// Default is [`Self::Snapshot`] — drop the backlog and rebuild the
/// next push from the resource ring buffer.
///
/// See ADR 0006 for the full decision matrix.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LagPolicy {
    /// Producer awaits `mpsc::Sender::send` until the consumer drains.
    /// Zero loss; latency cost grows with lag. Use for audit-class
    /// workloads where every event matters.
    BlockSlow,
    /// Intended to pop the oldest buffered event and push the new one,
    /// emitting a `lagged` marker. Use for monitoring with gap tolerance.
    ///
    /// KNOWN LIMITATION (BUG #19): the lane hands its mpsc `Receiver` to
    /// the channel-mux drain task at open time, so the producer side can
    /// only `try_send` — it cannot pop the head of a full queue. When the
    /// buffer is full this therefore degrades to newest-drop (the same
    /// observable effect as [`Self::DropNewest`]) plus a `lagged` marker.
    /// True head-eviction requires a lane-owned ring buffer and is
    /// tracked as a follow-up.
    DropOldest,
    /// Ignore the new event when the lane is full. Emit a `lagged`
    /// marker. Use when historical context is more valuable than
    /// keeping up with current production.
    DropNewest,
    /// (Default.) Drop the lane backlog and rebuild from the ring
    /// buffer on the next event. Zero loss as long as the ring buffer
    /// covers the gap; otherwise emits a `LAG_DETECTED` warning.
    #[default]
    Snapshot,
}

impl LagPolicy {
    /// Stable wire string for the policy. Mirrors the serde
    /// representation but is callable from `const` contexts so the
    /// adapter can render markdown body lines without an allocation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BlockSlow => "block_slow",
            Self::DropOldest => "drop_oldest",
            Self::DropNewest => "drop_newest",
            Self::Snapshot => "snapshot",
        }
    }

    /// Parse the wire string back into a [`LagPolicy`]. Returns
    /// `None` for any value not in the enum.
    #[must_use]
    pub fn from_str_opt(value: &str) -> Option<Self> {
        match value {
            "block_slow" => Some(Self::BlockSlow),
            "drop_oldest" => Some(Self::DropOldest),
            "drop_newest" => Some(Self::DropNewest),
            "snapshot" => Some(Self::Snapshot),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LagPolicy;

    #[test]
    fn lag_policy_default_is_snapshot() {
        assert_eq!(LagPolicy::default(), LagPolicy::Snapshot);
    }

    #[test]
    fn lag_policy_serde_uses_snake_case_strings() {
        for (variant, wire) in [
            (LagPolicy::BlockSlow, "\"block_slow\""),
            (LagPolicy::DropOldest, "\"drop_oldest\""),
            (LagPolicy::DropNewest, "\"drop_newest\""),
            (LagPolicy::Snapshot, "\"snapshot\""),
        ] {
            let json = serde_json::to_string(&variant).expect("ser");
            assert_eq!(json, wire, "variant {variant:?}");
        }
    }

    #[test]
    fn lag_policy_round_trips_via_serde() {
        for variant in [
            LagPolicy::BlockSlow,
            LagPolicy::DropOldest,
            LagPolicy::DropNewest,
            LagPolicy::Snapshot,
        ] {
            let json = serde_json::to_string(&variant).expect("ser");
            let back: LagPolicy = serde_json::from_str(&json).expect("de");
            assert_eq!(back, variant);
        }
    }

    #[test]
    fn lag_policy_as_str_matches_wire_form() {
        assert_eq!(LagPolicy::BlockSlow.as_str(), "block_slow");
        assert_eq!(LagPolicy::DropOldest.as_str(), "drop_oldest");
        assert_eq!(LagPolicy::DropNewest.as_str(), "drop_newest");
        assert_eq!(LagPolicy::Snapshot.as_str(), "snapshot");
    }

    #[test]
    fn lag_policy_from_str_opt_round_trips_every_variant() {
        for variant in [
            LagPolicy::BlockSlow,
            LagPolicy::DropOldest,
            LagPolicy::DropNewest,
            LagPolicy::Snapshot,
        ] {
            let parsed = LagPolicy::from_str_opt(variant.as_str()).expect("parse");
            assert_eq!(parsed, variant);
        }
    }

    #[test]
    fn lag_policy_from_str_opt_rejects_unknown_strings() {
        assert!(LagPolicy::from_str_opt("nope").is_none());
        assert!(LagPolicy::from_str_opt("BlockSlow").is_none());
        assert!(LagPolicy::from_str_opt("").is_none());
    }

    #[test]
    fn lag_policy_is_copy_and_hashable() {
        let p = LagPolicy::DropOldest;
        let q = p;
        assert_eq!(p, q);
        let mut set = std::collections::HashSet::new();
        set.insert(LagPolicy::Snapshot);
        set.insert(LagPolicy::Snapshot);
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn lag_policy_advertises_schema() {
        let schema = schemars::schema_for!(LagPolicy);
        let s = serde_json::to_string(&schema).expect("ser");
        assert!(
            s.contains("snapshot"),
            "schema must include snapshot variant"
        );
    }
}
