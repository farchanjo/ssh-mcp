//! `sub_list`, `sub_stats` and `sub_stats_all` read-only use cases.

use crate::application::subscription_admin::list_subs_outcome::ListSubsOutcome;
use crate::application::subscription_admin::list_subs_outcome::SubCounts;
use crate::application::subscription_admin::list_subs_request::ListSubsRequest;
use crate::domain::error::DomainError;
use crate::ports::lane_admin::LaneAdmin;
use crate::ports::resource_kind::ResourceKind;
use crate::ports::sub_summary::SubSummary;
use std::sync::Arc;

/// `sub_list` use case.
#[derive(Debug, Clone)]
pub struct ListSubsUseCase {
    lane: Arc<dyn LaneAdmin>,
}

impl ListSubsUseCase {
    /// Build the use case.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self { lane }
    }

    /// Snapshot the lane registry.
    ///
    /// # Errors
    ///
    /// Currently never fails — the `Result` shape is kept for symmetry
    /// with the other use cases.
    pub fn execute(&self, req: &ListSubsRequest) -> Result<ListSubsOutcome, DomainError> {
        let mut subs = self.lane.list();
        if let Some(prefix) = req.uri_prefix.as_deref() {
            subs.retain(|s| s.uri.starts_with(prefix));
        }
        // peer_id filter is reserved — current lanes are not peer-keyed.
        // The argument is accepted (and validated as `Option<String>`) so
        // callers can roll forward into a future peer-aware filter
        // without a wire-format break.
        let _ = &req.peer_id;
        let total = subs.len();
        let counts = req.summary.then(|| sub_counts(&subs));
        if req.summary {
            subs.clear();
        }
        Ok(ListSubsOutcome {
            subs,
            total,
            counts,
        })
    }
}

/// Count the filtered set per scheme and state.
fn sub_counts(subs: &[SubSummary]) -> SubCounts {
    let mut counts = SubCounts::default();
    for summary in subs {
        match summary.kind {
            ResourceKind::Shell => counts.by_scheme.shell += 1,
            ResourceKind::Command => counts.by_scheme.command += 1,
            ResourceKind::Transfer => counts.by_scheme.transfer += 1,
            ResourceKind::Session => counts.by_scheme.session += 1,
            ResourceKind::Forward => counts.by_scheme.forward += 1,
            ResourceKind::Serial => counts.by_scheme.serial += 1,
            ResourceKind::Rsync => counts.by_scheme.rsync += 1,
        }
        if summary.paused {
            counts.paused += 1;
        } else {
            counts.active += 1;
        }
    }
    counts
}

/// Resource-aware view useful when rendering markdown — exposes the
/// `kind` portion of a [`SubSummary`] without leaking the full struct.
#[must_use]
pub const fn summary_kind_str(summary: &SubSummary) -> &'static str {
    match summary.kind {
        ResourceKind::Shell => "shell",
        ResourceKind::Command => "command",
        ResourceKind::Transfer => "transfer",
        ResourceKind::Session => "session",
        ResourceKind::Forward => "forward",
        ResourceKind::Serial => "serial",
        ResourceKind::Rsync => "rsync",
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
pub(crate) mod tests {
    use crate::adapters::id_generator::uuid::UuidIds;
    use crate::adapters::repo::dashmap::command::DashMapCommandRepo;
    use crate::adapters::repo::dashmap::session::DashMapSessionRepo;
    use crate::adapters::repo::dashmap::shell::DashMapShellRepo;
    use crate::adapters::repo::dashmap::transfer::DashMapTransferRepo;
    use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use crate::application::subscription_admin::daemon_stats_use_case::DaemonStatsUseCase;
    use crate::application::subscription_admin::query::ListSubsRequest;
    use crate::application::subscription_admin::query::ListSubsUseCase;
    use crate::application::subscription_admin::query::ResourceKind;
    use crate::application::subscription_admin::query::summary_kind_str;
    use crate::application::subscription_admin::sub_stats_request::SubStatsRequest;
    use crate::application::subscription_admin::sub_stats_use_case::SubStatsUseCase;
    use crate::domain::error::DomainError;
    use crate::domain::lag_policy::LagPolicy;
    use crate::domain::subscription::SubId;
    use crate::domain::subscription_lifetime::SubscriptionLifetime;
    use crate::ports::lane_admin::LaneAdmin;
    use crate::ports::lane_policy::LanePolicy;
    use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
    use std::sync::Arc;

    pub(crate) fn lane_admin() -> Arc<dyn LaneAdmin> {
        let adapter = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 8, 64);
        adapter as Arc<dyn LaneAdmin>
    }

    pub(crate) fn lane_admin_concrete() -> Arc<SubscriberLaneAdapter<UuidIds>> {
        SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 8, 64)
    }

    pub(crate) fn repos() -> (
        Arc<DashMapShellRepo>,
        Arc<DashMapCommandRepo>,
        Arc<DashMapTransferRepo>,
        Arc<DashMapSessionRepo>,
    ) {
        (
            Arc::new(DashMapShellRepo::new()),
            Arc::new(DashMapCommandRepo::new()),
            Arc::new(DashMapTransferRepo::new()),
            Arc::new(DashMapSessionRepo::new()),
        )
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn list_subs_returns_all_when_no_filter() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        for path in ["shell://a/output", "shell://b/output", "command://c/output"] {
            let parts: Vec<&str> = path.split('/').collect();
            let kind = if path.starts_with("shell") {
                ResourceKind::Shell
            } else {
                ResourceKind::Command
            };
            adapter
                .open_lane(
                    path.to_string(),
                    kind,
                    parts[2].to_string(),
                    LanePolicy::default(),
                )
                .await
                .unwrap();
        }
        let uc = ListSubsUseCase::new(lane);
        let outcome = uc.execute(&ListSubsRequest::default()).unwrap();
        assert_eq!(outcome.subs.len(), 3);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn list_subs_filters_by_uri_prefix() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        for (kind, uri, id) in [
            (ResourceKind::Shell, "shell://a/output", "a"),
            (ResourceKind::Shell, "shell://b/output", "b"),
            (ResourceKind::Command, "command://c/output", "c"),
        ] {
            adapter
                .open_lane(uri.to_string(), kind, id.to_string(), LanePolicy::default())
                .await
                .unwrap();
        }
        let uc = ListSubsUseCase::new(lane);
        let outcome = uc
            .execute(&ListSubsRequest {
                uri_prefix: Some("shell://".to_string()),
                peer_id: None,
                summary: false,
            })
            .unwrap();
        assert_eq!(outcome.subs.len(), 2);
        for s in outcome.subs {
            assert!(s.uri.starts_with("shell://"));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sub_stats_snapshot() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let sub_id = adapter
            .open_lane(
                "shell://sh-stats/output".to_string(),
                ResourceKind::Shell,
                "sh-stats".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = SubStatsUseCase::new(lane);
        let outcome = uc
            .execute(&SubStatsRequest {
                sub_id: sub_id.clone(),
            })
            .unwrap();
        assert_eq!(outcome.sub_id, sub_id);
        assert_eq!(outcome.stats.events_sent, 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sub_stats_unknown_returns_sub_not_found() {
        let uc = SubStatsUseCase::new(lane_admin());
        let err = uc
            .execute(&SubStatsRequest {
                sub_id: SubId::new("ghost".to_string()),
            })
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[test]
    fn daemon_stats_aggregates_lane_counters() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let adapter = lane_admin_concrete();
            let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
            for (uri, id) in [("shell://a/output", "a"), ("shell://b/output", "b")] {
                adapter
                    .open_lane(
                        uri.to_string(),
                        ResourceKind::Shell,
                        id.to_string(),
                        LanePolicy::default(),
                    )
                    .await
                    .unwrap();
            }
            let uc = DaemonStatsUseCase::new(lane);
            let stats = uc.execute().unwrap();
            assert_eq!(stats.lanes_total, 2);
            assert_eq!(stats.events_sent_total, 0);
        });
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn list_subs_returns_empty_when_registry_is_empty() {
        let uc = ListSubsUseCase::new(lane_admin());
        let outcome = uc.execute(&ListSubsRequest::default()).unwrap();
        assert!(outcome.subs.is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn daemon_stats_returns_zero_when_registry_is_empty() {
        let uc = DaemonStatsUseCase::new(lane_admin());
        let outcome = uc.execute().unwrap();
        assert_eq!(outcome.lanes_total, 0);
        assert_eq!(outcome.events_sent_total, 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn list_subs_with_unmatched_prefix_returns_empty_set() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        adapter
            .open_lane(
                "shell://x/output".to_string(),
                ResourceKind::Shell,
                "x".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = ListSubsUseCase::new(lane);
        let outcome = uc
            .execute(&ListSubsRequest {
                uri_prefix: Some("transfer://".to_string()),
                peer_id: None,
                summary: false,
            })
            .unwrap();
        assert!(outcome.subs.is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn list_subs_summary_counts_schemes_and_states() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let paused = adapter
            .open_lane(
                "shell://a/output".to_string(),
                ResourceKind::Shell,
                "a".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        adapter.pause(&paused).await.unwrap();
        adapter
            .open_lane(
                "command://b/output".to_string(),
                ResourceKind::Command,
                "b".to_string(),
                LanePolicy::default(),
            )
            .await
            .unwrap();
        let uc = ListSubsUseCase::new(lane);
        let outcome = uc
            .execute(&ListSubsRequest {
                summary: true,
                ..ListSubsRequest::default()
            })
            .unwrap();
        let counts = outcome.counts.expect("summary carries counts");
        assert_eq!(counts.paused, 1);
        assert_eq!(counts.active, 1);
        assert_eq!(counts.by_scheme.shell, 1);
        assert_eq!(counts.by_scheme.command, 1);
        assert!(outcome.subs.is_empty());
        assert_eq!(outcome.total, 2);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn list_subs_summary_prefix_narrows_the_counted_set() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        for (kind, uri, id) in [
            (ResourceKind::Shell, "shell://a/output", "a"),
            (ResourceKind::Command, "command://c/output", "c"),
        ] {
            adapter
                .open_lane(uri.to_string(), kind, id.to_string(), LanePolicy::default())
                .await
                .unwrap();
        }
        let uc = ListSubsUseCase::new(lane);
        let outcome = uc
            .execute(&ListSubsRequest {
                uri_prefix: Some("shell://".to_string()),
                peer_id: None,
                summary: true,
            })
            .unwrap();
        let counts = outcome.counts.expect("summary carries counts");
        assert_eq!(outcome.total, 1);
        assert_eq!(counts.by_scheme.shell, 1);
        assert_eq!(counts.by_scheme.command, 0);
        assert_eq!(counts.active, 1);
    }

    #[test]
    fn summary_kind_str_returns_lowercase_label() {
        let s = crate::ports::sub_summary::SubSummary {
            sub_id: SubId::new("x".to_string()),
            kind: ResourceKind::Shell,
            resource_id: "r".to_string(),
            uri: "shell://r/output".to_string(),
            lag_policy: LagPolicy::Snapshot,
            lifetime: SubscriptionLifetime::Manual,
            paused: false,
            stats: crate::domain::subscriber_stats::SubscriberStats::default(),
        };
        assert_eq!(summary_kind_str(&s), "shell");
    }

    #[test]
    fn summary_kind_str_covers_every_resource_kind() {
        for (kind, expected) in [
            (ResourceKind::Shell, "shell"),
            (ResourceKind::Command, "command"),
            (ResourceKind::Transfer, "transfer"),
            (ResourceKind::Session, "session"),
            (ResourceKind::Forward, "forward"),
        ] {
            let s = crate::ports::sub_summary::SubSummary {
                sub_id: SubId::new("x".to_string()),
                kind,
                resource_id: "r".to_string(),
                uri: "x".to_string(),
                lag_policy: LagPolicy::Snapshot,
                lifetime: SubscriptionLifetime::Manual,
                paused: false,
                stats: crate::domain::subscriber_stats::SubscriberStats::default(),
            };
            assert_eq!(summary_kind_str(&s), expected);
        }
    }
}
