//! Per-`SubId` lane port (v5 Phase 2 — Channel Mux + `SubId`).
//!
//! Use cases consume this surface to register, mutate, and inspect a
//! lane that fans events to a single MCP subscriber. The port is
//! split into a sync, dyn-safe slice ([`SubscriberLanePort`]) for
//! read-only stat / cursor / list calls and an async slice
//! ([`crate::ports::local_subscriber_lane_async::LocalSubscriberLaneAsync`])
//! for mutations that may interact with the runtime (lane creation,
//! regex compile, replay).
//!
//! See [ADR 0004](../docs/adr/0004-channel-mux-fairness.md) for the
//! full design.

use crate::domain::subscriber_stats::SubscriberStats;
use crate::domain::subscription::SubId;
use crate::ports::sub_summary::SubSummary;

/// Sync slice of the per-`SubId` lane registry.
pub trait SubscriberLanePort: Send + Sync + 'static {
    /// Read-only stats snapshot for `sub_id`. `None` when the lane
    /// does not exist.
    fn stats_snapshot(&self, sub_id: &SubId) -> Option<SubscriberStats>;

    /// Current byte cursor for the lane. Returns `0` when the lane
    /// does not exist.
    fn current_cursor(&self, sub_id: &SubId, uri: &str) -> u64;

    /// Advance the per-lane byte cursor to at least `target` (atomic
    /// max). Returns the cursor value AFTER the bump.
    fn advance_cursor(&self, sub_id: &SubId, uri: &str, target: u64) -> u64;

    /// List every active lane.
    fn list_subs(&self) -> Vec<SubSummary>;
}

#[cfg(test)]
mod tests {
    use super::SubscriberLanePort;
    use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;

    fn _assert_sync_dyn_safe(_p: &dyn SubscriberLanePort) {}

    fn _assert_async_port<T: SubscriberLaneAsync>() {}
}
