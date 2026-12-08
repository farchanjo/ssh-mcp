//! `sub_filter` use case: hot-swap a lane filter.

use std::sync::Arc;

use crate::domain::error::DomainError;
use crate::domain::subscription::{FilterRule, SubId};
use crate::ports::subscriber_lane::LaneAdmin;

/// Inbound DTO for `sub_filter`.
#[derive(Debug, Clone)]
pub struct SetFilterRequest {
    /// Lane id whose filter is changing.
    pub sub_id: SubId,
    /// New filter rule.
    pub filter: FilterRule,
}

/// Outbound DTO for `sub_filter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFilterOutcome {
    /// Affected lane id.
    pub sub_id: SubId,
    /// New filter rule.
    pub filter: FilterRule,
}

/// `sub_filter` use case.
#[derive(Debug, Clone)]
pub struct SetFilterUseCase {
    lane: Arc<dyn LaneAdmin>,
}

impl SetFilterUseCase {
    /// Build the use case.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self { lane }
    }

    /// Apply the new filter.
    ///
    /// # Errors
    ///
    /// - [`DomainError::SubNotFound`] for unknown lanes.
    /// - [`DomainError::InvalidArgument`] when the regex fails to
    ///   compile.
    pub async fn execute(&self, req: SetFilterRequest) -> Result<SetFilterOutcome, DomainError> {
        self.lane
            .set_filter(&req.sub_id, req.filter.clone())
            .await?;
        Ok(SetFilterOutcome {
            sub_id: req.sub_id,
            filter: req.filter,
        })
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::{SetFilterRequest, SetFilterUseCase};
    use crate::application::subscription_admin::query::tests::{lane_admin, lane_admin_concrete};
    use crate::domain::error::DomainError;
    use crate::domain::subscription::{FilterRule, SubId, SubscriptionLifetime};
    use crate::ports::subscriber_lane::{LaneAdmin, LanePolicy, SubscriberLaneAsync};
    use crate::ports::subscriber_registry::ResourceKind;
    use std::sync::Arc;

    #[tokio::test(flavor = "multi_thread")]
    async fn set_filter_hot_reloads_regex() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://sh-f/output".to_string(),
                ResourceKind::Shell,
                "sh-f".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = SetFilterUseCase::new(lane);
        let outcome = uc
            .execute(SetFilterRequest {
                sub_id: sub_id.clone(),
                filter: FilterRule::Regex("ERR.*".to_string()),
            })
            .await
            .unwrap();
        assert_eq!(outcome.sub_id, sub_id);
        match outcome.filter {
            FilterRule::Regex(s) => assert_eq!(s, "ERR.*"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn set_filter_invalid_regex_returns_invalid_argument() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://sh-f2/output".to_string(),
                ResourceKind::Shell,
                "sh-f2".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = SetFilterUseCase::new(lane);
        let err = uc
            .execute(SetFilterRequest {
                sub_id,
                filter: FilterRule::Regex("([".to_string()),
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::InvalidArgument(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn set_filter_unknown_returns_sub_not_found() {
        let uc = SetFilterUseCase::new(lane_admin());
        let err = uc
            .execute(SetFilterRequest {
                sub_id: SubId::new("ghost".to_string()),
                filter: FilterRule::None,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn set_filter_clear_with_none_round_trips() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://clear/output".to_string(),
                ResourceKind::Shell,
                "clear".to_string(),
                LanePolicy {
                    lag_policy: crate::domain::subscription::LagPolicy::Snapshot,
                    lifetime: SubscriptionLifetime::Manual,
                    filter: FilterRule::Regex("ERR".to_string()),
                    buffer_size: 16,
                    peer: None,
                },
            )
            .await
            .unwrap();
        let uc = SetFilterUseCase::new(lane);
        let outcome = uc
            .execute(SetFilterRequest {
                sub_id,
                filter: FilterRule::None,
            })
            .await
            .unwrap();
        assert_eq!(outcome.filter, FilterRule::None);
    }
}
