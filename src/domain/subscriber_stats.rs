//! Read-only snapshot of per-lane delivery statistics.

use serde::{Deserialize, Serialize};

/// Read-only snapshot of per-lane delivery statistics.
///
/// Each field corresponds to an atomic counter living in the adapter
/// — see [ADR 0006](../docs/adr/0006-backpressure-policies.md) for the
/// increment semantics. The snapshot itself is plain data so it can be
/// serialised straight onto the wire surface.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
pub struct SubscriberStats {
    /// Total push events delivered on the lane.
    pub events_sent: u64,
    /// Total payload bytes delivered.
    pub bytes_sent: u64,
    /// Events dropped under [`crate::domain::lag_policy::LagPolicy::DropOldest`] /
    /// [`crate::domain::lag_policy::LagPolicy::DropNewest`].
    pub lagged_drops: u64,
    /// [`crate::domain::lag_policy::LagPolicy::Snapshot`] rebuilds completed.
    pub lagged_recoveries: u64,
    /// Current depth of the lane mpsc (sampled).
    pub queue_depth: usize,
    /// Maximum observed depth.
    pub queue_high_watermark: usize,
    /// Cumulative time spent blocked in [`crate::domain::lag_policy::LagPolicy::BlockSlow`].
    pub block_total_ms: u64,
    /// ADR 0006 Amendment 1 — number of broadcasts triggered by the
    /// per-resource byte-threshold (`SSH_NOTIFY_FLUSH_BYTES`)
    /// crossing instead of by the time-based debouncer wakeup.
    /// Aggregated across the resource fan-out: every active lane on a
    /// URI sees the increment for each byte-triggered broadcast on
    /// that URI.
    #[serde(default)]
    pub byte_triggered_flushes: u64,
}

#[cfg(test)]
mod tests {
    use super::SubscriberStats;

    #[test]
    fn subscriber_stats_default_is_all_zero() {
        let s = SubscriberStats::default();
        assert_eq!(s.events_sent, 0);
        assert_eq!(s.bytes_sent, 0);
        assert_eq!(s.lagged_drops, 0);
        assert_eq!(s.lagged_recoveries, 0);
        assert_eq!(s.queue_depth, 0);
        assert_eq!(s.queue_high_watermark, 0);
        assert_eq!(s.block_total_ms, 0);
    }

    #[test]
    fn subscriber_stats_round_trips_via_serde() {
        let s = SubscriberStats {
            events_sent: 100,
            bytes_sent: 4_096,
            lagged_drops: 3,
            lagged_recoveries: 1,
            queue_depth: 7,
            queue_high_watermark: 12,
            block_total_ms: 250,
            byte_triggered_flushes: 9,
        };
        let json = serde_json::to_string(&s).expect("ser");
        let back: SubscriberStats = serde_json::from_str(&json).expect("de");
        assert_eq!(back, s);
    }

    #[test]
    fn subscriber_stats_is_copy_and_hashable() {
        let s = SubscriberStats::default();
        let twin = s;
        assert_eq!(s, twin);
    }
}
