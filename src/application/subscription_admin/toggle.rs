//! `sub_pause` / `sub_resume` use cases: toggle lane delivery.

use std::sync::Arc;

use crate::domain::error::DomainError;
use crate::domain::subscription::SubId;
use crate::ports::notifier::LaneNotifierBridge;
use crate::ports::subscriber_lane::LaneAdmin;

/// Inbound DTO for `sub_pause` / `sub_resume`.
#[derive(Debug, Clone)]
pub struct SubToggleRequest {
    /// Lane id to mutate.
    pub sub_id: SubId,
}

/// Outbound DTO for pause/resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubToggleOutcome {
    /// Affected lane id.
    pub sub_id: SubId,
    /// New paused flag.
    pub paused: bool,
}

/// `sub_pause` use case.
#[derive(Debug, Clone)]
pub struct PauseSubUseCase {
    lane: Arc<dyn LaneAdmin>,
}

impl PauseSubUseCase {
    /// Build the use case.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self { lane }
    }

    /// Pause the lane.
    ///
    /// # Errors
    ///
    /// [`DomainError::SubNotFound`] for unknown lanes.
    pub async fn execute(&self, req: SubToggleRequest) -> Result<SubToggleOutcome, DomainError> {
        self.lane.pause(&req.sub_id).await?;
        Ok(SubToggleOutcome {
            sub_id: req.sub_id,
            paused: true,
        })
    }
}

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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::{PauseSubUseCase, ResumeSubUseCase, SubToggleRequest};
    use crate::application::subscription_admin::query::tests::{lane_admin, lane_admin_concrete};
    use crate::domain::error::DomainError;
    use crate::domain::subscription::SubId;
    use crate::ports::notifier::LaneNotifierBridge;
    use crate::ports::subscriber_lane::{LaneAdmin, LanePolicy, SubscriberLaneAsync};
    use crate::ports::subscriber_registry::ResourceKind;
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    struct RecordingLaneBridge {
        calls: Mutex<Vec<SubId>>,
    }

    impl RecordingLaneBridge {
        fn calls(&self) -> Vec<SubId> {
            self.calls.lock().map_or_else(
                |poisoned| poisoned.into_inner().clone(),
                |guard| guard.clone(),
            )
        }
    }

    impl LaneNotifierBridge for RecordingLaneBridge {
        fn notify_lanes<'a>(
            &'a self,
            _uri: &'a str,
            _bytes_added: usize,
        ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
            Box::pin(async {})
        }

        fn notify_lane<'a>(
            &'a self,
            sub_id: &'a SubId,
        ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
            Box::pin(async move {
                self.calls
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(sub_id.clone());
            })
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn pause_resume_round_trip() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://sh-y/output".to_string(),
                ResourceKind::Shell,
                "sh-y".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let pause = PauseSubUseCase::new(Arc::clone(&lane));
        let resume = ResumeSubUseCase::new(lane, Arc::new(RecordingLaneBridge::default()));
        let p = pause
            .execute(SubToggleRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        assert!(p.paused);
        let r = resume
            .execute(SubToggleRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        assert!(!r.paused);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn pause_unknown_returns_sub_not_found() {
        let uc = PauseSubUseCase::new(lane_admin());
        let err = uc
            .execute(SubToggleRequest {
                sub_id: SubId::new("ghost".to_string()),
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_unknown_returns_sub_not_found() {
        let uc = ResumeSubUseCase::new(lane_admin(), Arc::new(RecordingLaneBridge::default()));
        let err = uc
            .execute(SubToggleRequest {
                sub_id: SubId::new("ghost".to_string()),
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_of_a_paused_lane_notifies_once_with_its_sub_id() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let recording = Arc::new(RecordingLaneBridge::default());
        let notifier: Arc<dyn LaneNotifierBridge> = Arc::<RecordingLaneBridge>::clone(&recording);
        let sub_id = adapter
            .open_lane(
                "shell://sh-n/output".to_string(),
                ResourceKind::Shell,
                "sh-n".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        PauseSubUseCase::new(Arc::clone(&lane))
            .execute(SubToggleRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        ResumeSubUseCase::new(lane, notifier)
            .execute(SubToggleRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        assert_eq!(recording.calls(), vec![sub_id]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_of_a_running_lane_does_not_notify() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let recording = Arc::new(RecordingLaneBridge::default());
        let notifier: Arc<dyn LaneNotifierBridge> = Arc::<RecordingLaneBridge>::clone(&recording);
        let sub_id = adapter
            .open_lane(
                "shell://sh-r/output".to_string(),
                ResourceKind::Shell,
                "sh-r".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        ResumeSubUseCase::new(lane, notifier)
            .execute(SubToggleRequest { sub_id })
            .await
            .unwrap();
        assert!(recording.calls().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_unknown_does_not_notify() {
        let recording = Arc::new(RecordingLaneBridge::default());
        let notifier: Arc<dyn LaneNotifierBridge> = Arc::<RecordingLaneBridge>::clone(&recording);
        let err = ResumeSubUseCase::new(lane_admin(), notifier)
            .execute(SubToggleRequest {
                sub_id: SubId::new("ghost".to_string()),
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
        assert!(recording.calls().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn pause_idempotent_when_called_twice() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://2x/output".to_string(),
                ResourceKind::Shell,
                "2x".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = PauseSubUseCase::new(Arc::clone(&lane));
        let r1 = uc
            .execute(SubToggleRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        let r2 = uc
            .execute(SubToggleRequest {
                sub_id: sub_id.clone(),
            })
            .await
            .unwrap();
        assert!(r1.paused && r2.paused);
    }
}
