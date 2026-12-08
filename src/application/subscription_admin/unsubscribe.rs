//! `sub_close` use case: close a subscription lane.

use crate::application::subscription_admin::unsubscribe_outcome::UnsubscribeOutcome;
use crate::application::subscription_admin::unsubscribe_request::UnsubscribeRequest;
use crate::domain::error::DomainError;
use crate::ports::lane_admin::LaneAdmin;
use std::sync::Arc;

/// `sub_close` use case.
#[derive(Debug, Clone)]
pub struct UnsubscribeUseCase {
    lane: Arc<dyn LaneAdmin>,
}

impl UnsubscribeUseCase {
    /// Build the use case with the supplied lane handle.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self { lane }
    }

    /// Drive the orchestration. Returns [`DomainError::SubNotFound`] for
    /// unknown lanes — callers may map that to a soft success if desired.
    ///
    /// # Errors
    ///
    /// - [`DomainError::SubNotFound`] when the lane has already closed
    ///   (e.g. lifetime auto-close fired first).
    pub async fn execute(
        &self,
        req: UnsubscribeRequest,
    ) -> Result<UnsubscribeOutcome, DomainError> {
        // Capture the URI before close so the outcome stays informative
        // for closed lanes too. Falls back to `None` when the lane is
        // already gone.
        let uri = self
            .lane
            .list()
            .into_iter()
            .find(|s| s.sub_id == req.sub_id)
            .map(|s| s.uri);
        self.lane.close(&req.sub_id).await?;
        Ok(UnsubscribeOutcome {
            sub_id: req.sub_id,
            uri,
            lifecycle_state: "closed",
            grace_remaining_ms: None,
        })
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::UnsubscribeUseCase;
    use crate::application::subscription_admin::query::tests::{lane_admin, lane_admin_concrete};
    use crate::application::subscription_admin::unsubscribe_request::UnsubscribeRequest;
    use crate::domain::error::DomainError;
    use crate::domain::subscription::SubId;
    use crate::ports::lane_admin::LaneAdmin;
    use crate::ports::lane_policy::LanePolicy;
    use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
    use crate::ports::resource_kind::ResourceKind;
    use std::sync::Arc;

    #[tokio::test(flavor = "multi_thread")]
    async fn unsubscribe_closes_lane_and_returns_uri() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://sh-x/output".to_string(),
                ResourceKind::Shell,
                "sh-x".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = UnsubscribeUseCase::new(lane);
        let outcome = uc
            .execute(UnsubscribeRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        assert_eq!(outcome.sub_id, sub_id);
        assert_eq!(outcome.uri.as_deref(), Some("shell://sh-x/output"));
        assert_eq!(outcome.lifecycle_state, "closed");
        // Closing again returns SubNotFound.
        let err = uc
            .execute(UnsubscribeRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unsubscribe_unknown_returns_sub_not_found() {
        let uc = UnsubscribeUseCase::new(lane_admin());
        let err = uc
            .execute(UnsubscribeRequest {
                sub_id: SubId::new("ghost".to_string()),
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unsubscribe_outcome_carries_uri_when_lane_known() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://uri/output".to_string(),
                ResourceKind::Shell,
                "uri".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = UnsubscribeUseCase::new(lane);
        let outcome = uc
            .execute(UnsubscribeRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        assert_eq!(outcome.uri.as_deref(), Some("shell://uri/output"));
        assert_eq!(outcome.lifecycle_state, "closed");
    }
}
