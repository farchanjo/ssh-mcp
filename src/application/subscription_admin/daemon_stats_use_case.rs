//! `sub_stats_all` use case.

use crate::application::subscription_admin::daemon_stats_outcome::DaemonStatsOutcome;
use crate::domain::error::DomainError;
use crate::ports::lane_admin::LaneAdmin;
use std::sync::Arc;

/// `sub_stats_all` use case.
#[derive(Debug, Clone)]
pub struct DaemonStatsUseCase {
    lane: Arc<dyn LaneAdmin>,
}

impl DaemonStatsUseCase {
    /// Build the use case.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self { lane }
    }

    /// Aggregate per-lane stats.
    ///
    /// # Errors
    ///
    /// Currently never fails.
    pub fn execute(&self) -> Result<DaemonStatsOutcome, DomainError> {
        let summaries = self.lane.list();
        let lanes_total = summaries.len();
        let mut out = DaemonStatsOutcome {
            lanes_total,
            ..DaemonStatsOutcome::default()
        };
        for summary in summaries {
            out.events_sent_total = out
                .events_sent_total
                .saturating_add(summary.stats.events_sent);
            out.bytes_sent_total = out
                .bytes_sent_total
                .saturating_add(summary.stats.bytes_sent);
            out.lagged_drops_total = out
                .lagged_drops_total
                .saturating_add(summary.stats.lagged_drops);
            out.lagged_recoveries_total = out
                .lagged_recoveries_total
                .saturating_add(summary.stats.lagged_recoveries);
            out.queue_high_watermark_max = out
                .queue_high_watermark_max
                .max(summary.stats.queue_high_watermark);
        }
        Ok(out)
    }
}
