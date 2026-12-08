//! `sub_stats` use case.

use crate::application::subscription_admin::sub_stats_outcome::SubStatsOutcome;
use crate::application::subscription_admin::sub_stats_request::SubStatsRequest;
use crate::domain::error::DomainError;
use crate::ports::lane_admin::LaneAdmin;
use std::sync::Arc;

/// `sub_stats` use case.
#[derive(Debug, Clone)]
pub struct SubStatsUseCase {
    lane: Arc<dyn LaneAdmin>,
}

impl SubStatsUseCase {
    /// Build the use case.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self { lane }
    }

    /// Snapshot the stats.
    ///
    /// # Errors
    ///
    /// [`DomainError::SubNotFound`] for unknown lanes.
    pub fn execute(&self, req: &SubStatsRequest) -> Result<SubStatsOutcome, DomainError> {
        self.lane.stats(&req.sub_id).map_or_else(
            || Err(DomainError::SubNotFound(req.sub_id.clone())),
            |stats| {
                let inline = self.lane.inline_stats(&req.sub_id);
                Ok(SubStatsOutcome {
                    sub_id: req.sub_id.clone(),
                    stats,
                    inline,
                })
            },
        )
    }
}
