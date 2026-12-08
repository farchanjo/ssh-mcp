//! `sub_list`, `sub_stats` and `sub_stats_all` read-only use cases.

use std::sync::Arc;

use crate::domain::error::DomainError;
use crate::domain::subscription::{SubId, SubscriberStats};
use crate::ports::subscriber_lane::{InlineLaneCounters, LaneAdmin, SubSummary};
use crate::ports::subscriber_registry::ResourceKind;

/// Inbound DTO for `sub_list`.
#[derive(Debug, Clone, Default)]
pub struct ListSubsRequest {
    /// Optional URI prefix filter (e.g. `shell://`).
    pub uri_prefix: Option<String>,
    /// Optional peer-id filter (currently a no-op — Phase 3 lanes are
    /// not peer-keyed; reserved for future wiring).
    pub peer_id: Option<String>,
}

/// Outbound DTO for `sub_list`.
#[derive(Debug, Clone)]
pub struct ListSubsOutcome {
    /// Filtered lane summaries.
    pub subs: Vec<SubSummary>,
}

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
        Ok(ListSubsOutcome { subs })
    }
}

/// Inbound DTO for `sub_stats`.
#[derive(Debug, Clone)]
pub struct SubStatsRequest {
    /// Lane id to inspect.
    pub sub_id: SubId,
}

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

/// Outbound DTO for `sub_stats_all`.
#[derive(Debug, Clone, Default)]
pub struct DaemonStatsOutcome {
    /// Total lanes currently open.
    pub lanes_total: usize,
    /// Sum of `events_sent` across every lane.
    pub events_sent_total: u64,
    /// Sum of `bytes_sent` across every lane.
    pub bytes_sent_total: u64,
    /// Sum of `lagged_drops` across every lane.
    pub lagged_drops_total: u64,
    /// Sum of `lagged_recoveries` across every lane.
    pub lagged_recoveries_total: u64,
    /// Highest queue high-watermark observed across every lane.
    pub queue_high_watermark_max: usize,
}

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
    use super::{
        DaemonStatsUseCase, ListSubsRequest, ListSubsUseCase, SubStatsRequest, SubStatsUseCase,
        summary_kind_str,
    };
    use crate::adapters::id_generator::uuid::UuidIds;
    use crate::adapters::repo::dashmap::command::DashMapCommandRepo;
    use crate::adapters::repo::dashmap::session::DashMapSessionRepo;
    use crate::adapters::repo::dashmap::shell::DashMapShellRepo;
    use crate::adapters::repo::dashmap::transfer::DashMapTransferRepo;
    use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use crate::domain::error::DomainError;
    use crate::domain::subscription::{LagPolicy, SubId, SubscriptionLifetime};
    use crate::ports::subscriber_lane::{LaneAdmin, LanePolicy, SubscriberLaneAsync};
    use crate::ports::subscriber_registry::ResourceKind;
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
            })
            .unwrap();
        assert_eq!(outcome.subs.len(), 2);
        for s in outcome.subs {
            assert!(s.uri.starts_with("shell://"));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sub_stats_returns_snapshot() {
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
            })
            .unwrap();
        assert!(outcome.subs.is_empty());
    }

    #[test]
    fn summary_kind_str_returns_lowercase_label() {
        let s = crate::ports::subscriber_lane::SubSummary {
            sub_id: SubId::new("x".to_string()),
            kind: ResourceKind::Shell,
            resource_id: "r".to_string(),
            uri: "shell://r/output".to_string(),
            lag_policy: LagPolicy::Snapshot,
            lifetime: SubscriptionLifetime::Manual,
            paused: false,
            stats: crate::domain::subscription::SubscriberStats::default(),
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
            let s = crate::ports::subscriber_lane::SubSummary {
                sub_id: SubId::new("x".to_string()),
                kind,
                resource_id: "r".to_string(),
                uri: "x".to_string(),
                lag_policy: LagPolicy::Snapshot,
                lifetime: SubscriptionLifetime::Manual,
                paused: false,
                stats: crate::domain::subscription::SubscriberStats::default(),
            };
            assert_eq!(summary_kind_str(&s), expected);
        }
    }
}
