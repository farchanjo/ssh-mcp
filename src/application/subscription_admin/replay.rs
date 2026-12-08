//! `sub_replay` use case: replay a lane from a cursor.

use std::sync::Arc;

use crate::domain::error::DomainError;
use crate::domain::subscription::SubId;
use crate::ports::subscriber_lane::LaneAdmin;

/// Inbound DTO for `sub_replay`.
#[derive(Debug, Clone)]
pub struct ReplayRequest {
    /// Lane id to replay.
    pub sub_id: SubId,
    /// Cursor (byte offset) to replay from.
    pub from_cursor: u64,
}

/// Outbound DTO for `sub_replay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayOutcome {
    /// Affected lane id.
    pub sub_id: SubId,
    /// Cursor the replay was anchored at.
    pub from_cursor: u64,
}

/// `sub_replay` use case.
#[derive(Debug, Clone)]
pub struct ReplaySubUseCase {
    lane: Arc<dyn LaneAdmin>,
}

impl ReplaySubUseCase {
    /// Build the use case.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self { lane }
    }

    /// Trigger the replay.
    ///
    /// # Errors
    ///
    /// [`DomainError::SubNotFound`] for unknown lanes.
    pub async fn execute(&self, req: ReplayRequest) -> Result<ReplayOutcome, DomainError> {
        self.lane.replay(&req.sub_id, req.from_cursor).await?;
        Ok(ReplayOutcome {
            sub_id: req.sub_id,
            from_cursor: req.from_cursor,
        })
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::{ReplayRequest, ReplaySubUseCase};
    use crate::application::subscription_admin::query::tests::{lane_admin, lane_admin_concrete};
    use crate::domain::error::DomainError;
    use crate::domain::subscription::SubId;
    use crate::ports::subscriber_lane::{
        LaneAdmin, LanePolicy, SubscriberLaneAsync, SubscriberLanePort,
    };
    use crate::ports::subscriber_registry::ResourceKind;
    use std::sync::Arc;

    #[tokio::test(flavor = "multi_thread")]
    async fn replay_clamps_cursor_to_live_position() {
        // A client-supplied `from_cursor` beyond the lane's live byte cursor
        // is clamped to the live position instead of pinning the shared
        // inline byte-accumulator forward (ADR 0012 replay-cursor fix). On a
        // fresh lane (live cursor 0), replay(from_cursor=100) resolves to 0.
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://sh-r/output".to_string(),
                ResourceKind::Shell,
                "sh-r".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = ReplaySubUseCase::new(lane);
        let outcome = uc
            .execute(ReplayRequest {
                sub_id: sub_id.clone(),
                from_cursor: 100,
            })
            .await
            .unwrap();
        assert_eq!(outcome.sub_id, sub_id);
        // The use case echoes the requested cursor back to the caller...
        assert_eq!(outcome.from_cursor, 100);
        // ...but the live lane cursor is clamped, never advanced past production.
        assert_eq!(adapter.current_cursor(&sub_id, ""), 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn replay_unknown_returns_sub_not_found() {
        let uc = ReplaySubUseCase::new(lane_admin());
        let err = uc
            .execute(ReplayRequest {
                sub_id: SubId::new("ghost".to_string()),
                from_cursor: 0,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn replay_at_zero_cursor_is_a_noop() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://z/output".to_string(),
                ResourceKind::Shell,
                "z".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = ReplaySubUseCase::new(lane);
        let outcome = uc
            .execute(ReplayRequest {
                sub_id: sub_id.clone(),
                from_cursor: 0,
            })
            .await
            .unwrap();
        assert_eq!(outcome.from_cursor, 0);
        assert_eq!(adapter.current_cursor(&sub_id, ""), 0);
    }
}
