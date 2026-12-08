//! Outbound DTO for `sub_stats`.

use crate::domain::subscriber_stats::SubscriberStats;
use crate::domain::subscription::SubId;
use crate::ports::inline_lane_counters::InlineLaneCounters;

/// Outbound DTO for `sub_stats`.
#[derive(Debug, Clone)]
pub struct SubStatsOutcome {
    /// Affected lane id.
    pub sub_id: SubId,
    /// Stats snapshot.
    pub stats: SubscriberStats,
    /// ADR 0012 phase 5 -- inline-push counters bundle. `None` when
    /// the lane was already gone by the time we sampled the inline
    /// atomics; the primary stats path already returned `Ok`, so we
    /// surface what we have and skip the inline lines on render.
    pub inline: Option<InlineLaneCounters>,
}
