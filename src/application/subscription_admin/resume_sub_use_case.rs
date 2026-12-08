//! `sub_resume` use case.

use crate::application::subscription_admin::sub_toggle_outcome::SubToggleOutcome;
use crate::application::subscription_admin::sub_toggle_request::SubToggleRequest;
use crate::domain::error::DomainError;
use crate::ports::lane_admin::LaneAdmin;
use crate::ports::notifier::LaneNotifierBridge;
use std::sync::Arc;

/// `sub_resume` use case.
#[derive(Debug, Clone)]
pub struct ResumeSubUseCase {
    lane: Arc<dyn LaneAdmin>,
    notifier: Arc<dyn LaneNotifierBridge>,
}

impl ResumeSubUseCase {
    /// Build the use case.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>, notifier: Arc<dyn LaneNotifierBridge>) -> Self {
        Self { lane, notifier }
    }

    /// Resume the lane.
    ///
    /// # Errors
    ///
    /// [`DomainError::SubNotFound`] for unknown lanes.
    pub async fn execute(&self, req: SubToggleRequest) -> Result<SubToggleOutcome, DomainError> {
        if self.lane.resume(&req.sub_id).await? {
            self.notifier.notify_lane(&req.sub_id).await;
        }
        Ok(SubToggleOutcome {
            sub_id: req.sub_id,
            paused: false,
        })
    }
}
