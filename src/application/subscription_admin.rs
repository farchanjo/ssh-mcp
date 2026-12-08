//! v5 Phase 3 subscription-administration use cases.
//!
//! Nine cold-path use cases that drive the Channel Mux / per-`SubId`
//! lane registry exposed by the [`LaneAdmin`] port. Each use case is a
//! small one-method orchestration over [`LaneAdmin`] (and, for
//! `Subscribe`, the URI parser from
//! [`crate::application::read_resource`]).
//!
//! The use cases intentionally bypass the peer-keyed
//! [`crate::ports::subscriber_registry::SubscriberRegistryAsync`] —
//! these tools manage lanes directly, returning the [`SubId`] for the
//! caller to drive instead of attaching the lane to a transport peer.
//! That keeps the wiring decoupled from `Mcp-Session-Id` and lets the
//! NDJSON daemon transport (Phase 4) consume the lanes through the
//! channel mux outbound sink.

use std::sync::Arc;

use crate::adapters::capability::registry::{CapabilityFlag, CapabilityRegistry};
use crate::application::read_resource::{canonical_uri, parse_uri};
use crate::application::resource_guard::ResourceGuard;
use crate::domain::error::DomainError;
use crate::domain::ids::PeerId;
use crate::domain::subscription::{
    FilterRule, LagPolicy, SubId, SubscriberStats, SubscriptionLifetime,
};
use crate::ports::notifier::{DebouncerActivator, LaneNotifierBridge, PeerHandle};
use crate::ports::subscriber_lane::{InlineLaneCounters, LaneAdmin, LanePolicy, SubSummary};
use crate::ports::subscriber_registry::ResourceKind;

// ---------------------------------------------------------------------------
// Subscribe
// ---------------------------------------------------------------------------

/// Inbound DTO for `sub_open`.
#[derive(Debug, Clone)]
pub struct SubscribeRequest {
    /// Caller-supplied resource URI.
    pub uri: String,
    /// Lifetime descriptor.
    pub lifetime: SubscriptionLifetime,
    /// Backpressure strategy.
    pub lag_policy: LagPolicy,
    /// Filter rule (regex / level / none).
    pub filter: FilterRule,
    /// Optional rmcp peer to receive `notifications/resources/updated`
    /// events. `None` for transports without a peer concept (NDJSON
    /// daemon).
    pub peer: Option<Arc<dyn PeerHandle>>,
    /// ADR 0012 phase 5 -- client requested inline-push delivery.
    /// Honoured only when the peer advertised the
    /// `experimental.ssh_inline_push` capability at `initialize`;
    /// silently downgrades otherwise.
    pub inline_push: bool,
}

/// Outbound DTO for `sub_open`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribeOutcome {
    /// Newly minted lane id.
    pub sub_id: SubId,
    /// Canonical URI keyed against the lane.
    pub uri: String,
    /// Lifetime descriptor (echoed back to the caller for confirmation).
    pub lifetime: SubscriptionLifetime,
    /// Active lag policy.
    pub lag_policy: LagPolicy,
    /// Resolved grace window in ms (0 when not applicable).
    pub grace_ms: u32,
    /// ADR 0012 phase 5 -- whether the caller requested inline-push
    /// delivery. Echoes the wire flag verbatim regardless of the
    /// capability-handshake outcome.
    pub inline_push_requested: bool,
    /// ADR 0012 phase 5 -- whether the server honoured the request
    /// after the capability check. `false` when the request was
    /// silently downgraded.
    pub inline_push_honored: bool,
}

/// `sub_open` use case.
#[derive(Debug, Clone)]
pub struct SubscribeUseCase {
    lane: Arc<dyn LaneAdmin>,
    activator: Option<Arc<dyn DebouncerActivator>>,
    capabilities: Option<Arc<CapabilityRegistry>>,
    guard: Option<Arc<dyn ResourceGuard>>,
}

impl SubscribeUseCase {
    /// Build the use case with the supplied lane handle. No debouncer
    /// activator, no capability registry -- used by tests / fixtures
    /// that bypass the full production wiring. `inline_push=true`
    /// requests are silently downgraded in this mode.
    #[must_use]
    pub const fn new(lane: Arc<dyn LaneAdmin>) -> Self {
        Self {
            lane,
            activator: None,
            capabilities: None,
            guard: None,
        }
    }

    /// Install the existence guard. Callers that do not install it keep the
    /// permissive behaviour; the production composition always installs it.
    #[must_use]
    pub fn with_resource_guard(mut self, guard: Arc<dyn ResourceGuard>) -> Self {
        self.guard = Some(guard);
        self
    }

    /// Build the use case with both the lane handle and the debouncer
    /// activator port. Production composition uses this constructor so
    /// the `sub_open`-only flow wakes the same per-resource
    /// debouncer the legacy `resources/subscribe` path uses.
    #[must_use]
    pub const fn with_activator(
        lane: Arc<dyn LaneAdmin>,
        activator: Arc<dyn DebouncerActivator>,
    ) -> Self {
        Self {
            lane,
            activator: Some(activator),
            capabilities: None,
            guard: None,
        }
    }

    /// ADR 0012 phase 5 -- attach the capability registry so the use
    /// case can honour `inline_push=true` requests when the peer
    /// echoed the capability at initialize time. Returns `self` for
    /// builder-style chaining.
    #[must_use]
    pub fn with_capabilities(mut self, capabilities: Arc<CapabilityRegistry>) -> Self {
        self.capabilities = Some(capabilities);
        self
    }

    /// Drive the orchestration.
    ///
    /// # Errors
    ///
    /// - [`DomainError::InvalidArgument`] -- URI fails to parse.
    /// - [`DomainError::MaxSubsPerUriExceeded`] / [`DomainError::MaxSubsTotalExceeded`]
    ///   -- caps reached.
    /// - [`DomainError::InvalidArgument`] -- regex fails to compile.
    pub async fn execute(&self, req: SubscribeRequest) -> Result<SubscribeOutcome, DomainError> {
        let parsed =
            parse_uri(&req.uri).map_err(|e| DomainError::InvalidArgument(e.to_string()))?;
        self.guard_resource(parsed.kind, &parsed.id).await?;
        let canonical = canonical_uri(parsed.kind, &parsed.id);
        let lifetime = req.lifetime;
        let lag_policy = req.lag_policy;
        let inline_push_requested = req.inline_push;
        let peer_id = req.peer.as_ref().map(|p| p.id());
        let policy = lane_policy_from(&req);
        let sub_id = self
            .lane
            .open(canonical.clone(), parsed.kind, parsed.id, policy)
            .await?;
        if let Some(activator) = self.activator.as_ref() {
            activator.ensure_for_uri(&canonical);
        }
        let inline_push_honored =
            self.honor_inline_push(&sub_id, inline_push_requested, peer_id.as_ref());
        Ok(SubscribeOutcome {
            sub_id,
            uri: canonical,
            lifetime,
            lag_policy,
            grace_ms: grace_ms_from(lifetime),
            inline_push_requested,
            inline_push_honored,
        })
    }

    async fn guard_resource(&self, kind: ResourceKind, id: &str) -> Result<(), DomainError> {
        match self.guard.as_ref() {
            Some(guard) => guard.ensure(kind, id).await,
            None => Ok(()),
        }
    }

    fn honor_inline_push(&self, sub_id: &SubId, requested: bool, peer_id: Option<&PeerId>) -> bool {
        let honored = self.resolve_inline_honored(requested, peer_id);
        if honored {
            self.lane.set_inline_push(sub_id, true);
        }
        honored
    }

    fn resolve_inline_honored(&self, requested: bool, peer_id: Option<&PeerId>) -> bool {
        if !requested {
            return false;
        }
        let Some(caps) = self.capabilities.as_ref() else {
            return false;
        };
        let Some(peer_id) = peer_id else {
            return false;
        };
        caps.peer_has_capability(peer_id, CapabilityFlag::InlinePush)
    }
}

const fn grace_ms_from(lifetime: SubscriptionLifetime) -> u32 {
    match lifetime {
        SubscriptionLifetime::AutoClose { grace_ms } => grace_ms,
        SubscriptionLifetime::Manual | SubscriptionLifetime::Lease { .. } => 0,
    }
}

/// ADR 0012 phase 5 -- extracted lane-policy builder. Consumes the
/// non-`Copy` fields of the incoming `SubscribeRequest` so the caller
/// keeps the inexpensive `Copy` knobs in scope.
fn lane_policy_from(req: &SubscribeRequest) -> LanePolicy {
    LanePolicy {
        lag_policy: req.lag_policy,
        lifetime: req.lifetime,
        filter: req.filter.clone(),
        buffer_size: 0,
        peer: req.peer.clone(),
    }
}

// ---------------------------------------------------------------------------
// Unsubscribe
// ---------------------------------------------------------------------------

/// Inbound DTO for `sub_close`.
#[derive(Debug, Clone)]
pub struct UnsubscribeRequest {
    /// `SubId` to close.
    pub sub_id: SubId,
}

/// Outbound DTO for `sub_close`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsubscribeOutcome {
    /// Closed lane id.
    pub sub_id: SubId,
    /// URI the lane was bound to (when known — `None` for unknown lanes).
    pub uri: Option<String>,
    /// Lifecycle state observed at close time. Currently always
    /// `closed` after a successful close; reserved for richer
    /// lifecycle integrations.
    pub lifecycle_state: &'static str,
    /// Grace remaining in ms, when the lane was closed before its
    /// grace timer fired. `None` for plain manual closes.
    pub grace_remaining_ms: Option<u32>,
}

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

// ---------------------------------------------------------------------------
// Pause / Resume
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Set filter
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Replay
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// List
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Stats
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Daemon stats
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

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
mod tests {
    use super::{
        DaemonStatsUseCase, ListSubsRequest, ListSubsUseCase, PauseSubUseCase, ReplayRequest,
        ReplaySubUseCase, ResumeSubUseCase, SetFilterRequest, SetFilterUseCase, SubStatsRequest,
        SubStatsUseCase, SubToggleRequest, SubscribeRequest, SubscribeUseCase, UnsubscribeRequest,
        UnsubscribeUseCase, summary_kind_str,
    };
    use crate::adapters::id_generator::uuid::UuidIds;
    use crate::adapters::repo::dashmap::command::DashMapCommandRepo;
    use crate::adapters::repo::dashmap::session::DashMapSessionRepo;
    use crate::adapters::repo::dashmap::shell::DashMapShellRepo;
    use crate::adapters::repo::dashmap::transfer::DashMapTransferRepo;
    use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use crate::application::resource_guard::{RepositoryGuard, ResourceGuard};
    use crate::domain::command::{CommandEntity, CommandStatus};
    use crate::domain::error::DomainError;
    use crate::domain::ids::{CommandId, PeerId, SessionId, ShellId, TransferId};
    use crate::domain::shell::{ShellEntity, ShellTerminal};
    use crate::domain::subscription::{FilterRule, LagPolicy, SubId, SubscriptionLifetime};
    use crate::domain::transfer::{TransferDirection, TransferEntity, TransferStatus};
    use crate::ports::command_repo::CommandRepository;
    use crate::ports::notifier::{DebouncerActivator, LaneNotifierBridge};
    use crate::ports::shell_repo::ShellRepository;
    use crate::ports::subscriber_lane::{
        LaneAdmin, LanePolicy, SubscriberLaneAsync, SubscriberLanePort,
    };
    use crate::ports::subscriber_registry::ResourceKind;
    use crate::ports::transfer_repo::TransferRepository;
    use chrono::{TimeZone, Utc};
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

    fn lane_admin() -> Arc<dyn LaneAdmin> {
        let adapter = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 8, 64);
        adapter as Arc<dyn LaneAdmin>
    }

    fn lane_admin_concrete() -> Arc<SubscriberLaneAdapter<UuidIds>> {
        SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 8, 64)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_returns_sub_id_and_canonical_uri() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "shell://sh-1/output?cursor=auto".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.uri, "shell://sh-1/output");
        assert!(!outcome.sub_id.as_str().is_empty());
        assert_eq!(outcome.lifetime, SubscriptionLifetime::Manual);
        assert_eq!(outcome.lag_policy, LagPolicy::Snapshot);
        assert_eq!(outcome.grace_ms, 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_with_auto_close_carries_grace_ms() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "shell://sh-2/output".to_string(),
                lifetime: SubscriptionLifetime::AutoClose { grace_ms: 5_000 },
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.grace_ms, 5_000);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_invalid_uri_returns_invalid_argument() {
        let uc = SubscribeUseCase::new(lane_admin());
        let err = uc
            .execute(SubscribeRequest {
                uri: "ftp://x/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::InvalidArgument(_)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_invalid_regex_returns_invalid_argument() {
        let uc = SubscribeUseCase::new(lane_admin());
        let err = uc
            .execute(SubscribeRequest {
                uri: "shell://x/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::Regex("([".to_string()),
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::InvalidArgument(_)));
    }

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

    #[tokio::test(flavor = "multi_thread")]
    async fn daemon_stats_aggregates_lane_counters() {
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
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_with_lease_lifetime_carries_zero_grace_ms() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "shell://l/output".to_string(),
                lifetime: SubscriptionLifetime::Lease { ttl_secs: 60 },
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.grace_ms, 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_with_drop_oldest_lag_policy_round_trips() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "shell://o/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::DropOldest,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.lag_policy, LagPolicy::DropOldest);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_with_block_slow_lag_policy_round_trips() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "shell://b/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::BlockSlow,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.lag_policy, LagPolicy::BlockSlow);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_carries_canonical_uri_after_query_strip() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "shell://q/output?cursor=auto".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.uri, "shell://q/output");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_command_uri_succeeds() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "command://c/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.uri, "command://c/output");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_transfer_uri_succeeds() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "transfer://t/progress".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.uri, "transfer://t/progress");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_session_uri_succeeds() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "session://s/health".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.uri, "session://s/health");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_forward_uri_succeeds() {
        let uc = SubscribeUseCase::new(lane_admin());
        let outcome = uc
            .execute(SubscribeRequest {
                uri: "forward://f/events".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        assert_eq!(outcome.uri, "forward://f/events");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_max_subs_total_returns_typed_error() {
        // Tiny adapter: max_total = 2 so the third subscribe fails.
        let adapter = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 16, 2);
        let lane: Arc<dyn LaneAdmin> = adapter as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(Arc::clone(&lane));
        let _ = uc
            .execute(SubscribeRequest {
                uri: "shell://x1/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        let _ = uc
            .execute(SubscribeRequest {
                uri: "shell://x2/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        let err = uc
            .execute(SubscribeRequest {
                uri: "shell://x3/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::MaxSubsTotalExceeded { .. }));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_max_subs_per_uri_returns_typed_error() {
        let adapter = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 1, 64);
        let lane: Arc<dyn LaneAdmin> = adapter as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(Arc::clone(&lane));
        let _ = uc
            .execute(SubscribeRequest {
                uri: "shell://same/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap();
        let err = uc
            .execute(SubscribeRequest {
                uri: "shell://same/output".to_string(),
                lifetime: SubscriptionLifetime::Manual,
                lag_policy: LagPolicy::Snapshot,
                filter: FilterRule::None,
                peer: None,
                inline_push: false,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::MaxSubsPerUriExceeded { .. }));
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
                    lag_policy: LagPolicy::Snapshot,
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

    // ------------------------------------------------------------------
    // ADR 0012 phase 5 -- SubscribeUseCase inline-push capability gate
    // ------------------------------------------------------------------

    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::adapters::capability::registry::{CapabilityFlag, CapabilityRegistry};
    use crate::ports::notifier::PeerHandle;

    #[derive(Debug)]
    struct PhaseFivePeer {
        id: PeerId,
        closed: AtomicBool,
    }

    impl PhaseFivePeer {
        fn new(id: &str) -> Arc<Self> {
            Arc::new(Self {
                id: PeerId::new(id.to_string()),
                closed: AtomicBool::new(false),
            })
        }
    }

    impl PeerHandle for PhaseFivePeer {
        fn id(&self) -> PeerId {
            self.id.clone()
        }

        fn is_closed(&self) -> bool {
            self.closed.load(Ordering::Relaxed)
        }
    }

    fn phase5_subscribe(peer: Option<Arc<dyn PeerHandle>>, inline_push: bool) -> SubscribeRequest {
        SubscribeRequest {
            uri: "shell://phase5/output".to_string(),
            lifetime: SubscriptionLifetime::Manual,
            lag_policy: LagPolicy::Snapshot,
            filter: FilterRule::None,
            peer,
            inline_push,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_push_false_default_keeps_lane_opt_out() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let caps = Arc::new(CapabilityRegistry::new());
        let uc = SubscribeUseCase::new(Arc::clone(&lane)).with_capabilities(caps);
        let peer: Arc<dyn PeerHandle> = PhaseFivePeer::new("p1");
        let outcome = uc
            .execute(phase5_subscribe(Some(peer), false))
            .await
            .unwrap();
        assert!(!outcome.inline_push_requested);
        assert!(!outcome.inline_push_honored);
        let counters = adapter.inline_stats(&outcome.sub_id).expect("lane present");
        assert!(!counters.inline_push, "lane gate must stay opt-out");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_push_true_with_capability_sets_lane_gate() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let caps = Arc::new(CapabilityRegistry::new());
        let peer = PhaseFivePeer::new("p-honored");
        caps.record_capability(peer.id(), CapabilityFlag::InlinePush, true);
        let uc = SubscribeUseCase::new(Arc::clone(&lane)).with_capabilities(Arc::clone(&caps));
        let peer_handle: Arc<dyn PeerHandle> = peer;
        let outcome = uc
            .execute(phase5_subscribe(Some(peer_handle), true))
            .await
            .unwrap();
        assert!(outcome.inline_push_requested);
        assert!(outcome.inline_push_honored);
        let counters = adapter.inline_stats(&outcome.sub_id).expect("lane present");
        assert!(counters.inline_push, "lane gate must be honoured");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_push_true_without_capability_silently_falls_back() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let caps = Arc::new(CapabilityRegistry::new());
        // No record_capability call -- the peer never advertised the flag.
        let peer: Arc<dyn PeerHandle> = PhaseFivePeer::new("p-cold");
        let uc = SubscribeUseCase::new(Arc::clone(&lane)).with_capabilities(caps);
        let outcome = uc
            .execute(phase5_subscribe(Some(peer), true))
            .await
            .unwrap();
        assert!(outcome.inline_push_requested);
        assert!(
            !outcome.inline_push_honored,
            "capability missing -- must silently downgrade"
        );
        let counters = adapter.inline_stats(&outcome.sub_id).expect("lane present");
        assert!(!counters.inline_push, "lane gate must stay opt-out");
    }

    #[derive(Debug, Default)]
    struct RecordingActivator {
        uris: Mutex<Vec<String>>,
    }

    impl RecordingActivator {
        fn uris(&self) -> Vec<String> {
            self.uris
                .lock()
                .map_or_else(|p| p.into_inner().clone(), |g| g.clone())
        }
    }

    impl DebouncerActivator for RecordingActivator {
        fn ensure_for_uri(&self, uri: &str) {
            let mut guard = self.uris.lock().unwrap_or_else(|p| p.into_inner());
            guard.push(uri.to_string());
        }
    }

    fn req(uri: &str) -> SubscribeRequest {
        SubscribeRequest {
            uri: uri.to_string(),
            lifetime: SubscriptionLifetime::Manual,
            lag_policy: LagPolicy::Snapshot,
            filter: FilterRule::None,
            peer: None,
            inline_push: false,
        }
    }

    fn repos() -> (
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

    fn guarded(
        lane: Arc<dyn LaneAdmin>,
        shells: Arc<DashMapShellRepo>,
        commands: Arc<DashMapCommandRepo>,
        transfers: Arc<DashMapTransferRepo>,
        sessions: Arc<DashMapSessionRepo>,
    ) -> SubscribeUseCase {
        let guard: Arc<dyn ResourceGuard> =
            Arc::new(RepositoryGuard::new(shells, commands, transfers, sessions));
        SubscribeUseCase::new(lane).with_resource_guard(guard)
    }

    fn sample_shell(id: &str) -> ShellEntity {
        ShellEntity::new(
            ShellId::new(id.to_string()),
            SessionId::new("s".to_string()),
            ShellTerminal::new("xterm".to_string(), 80, 24),
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            std::time::Duration::from_secs(60),
            1024,
        )
    }

    #[test]
    fn subscribe_unknown_shell_is_refused_sync() {
        subscribe_unknown_shell_is_refused();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_unknown_shell_is_refused() {
        let (shells, commands, transfers, sessions) = repos();
        let uc = guarded(lane_admin(), shells, commands, transfers, sessions);
        let err = uc.execute(req("shell://missing/output")).await.unwrap_err();
        assert_eq!(
            err,
            DomainError::ShellNotFound(ShellId::new("missing".to_string()))
        );
    }

    #[test]
    fn subscribe_unknown_command_is_refused_sync() {
        subscribe_unknown_command_is_refused();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_unknown_command_is_refused() {
        let (shells, commands, transfers, sessions) = repos();
        let uc = guarded(lane_admin(), shells, commands, transfers, sessions);
        let err = uc
            .execute(req("command://missing/output"))
            .await
            .unwrap_err();
        assert_eq!(
            err,
            DomainError::CommandNotFound(CommandId::new("missing".to_string()))
        );
    }

    #[test]
    fn subscribe_unknown_transfer_is_refused_sync() {
        subscribe_unknown_transfer_is_refused();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_unknown_transfer_is_refused() {
        let (shells, commands, transfers, sessions) = repos();
        let uc = guarded(lane_admin(), shells, commands, transfers, sessions);
        let err = uc
            .execute(req("transfer://missing/progress"))
            .await
            .unwrap_err();
        assert_eq!(
            err,
            DomainError::TransferNotFound(TransferId::new("missing".to_string()))
        );
    }

    #[test]
    fn subscribe_unknown_session_is_refused_sync() {
        subscribe_unknown_session_is_refused();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn subscribe_unknown_session_is_refused() {
        let (shells, commands, transfers, sessions) = repos();
        let uc = guarded(lane_admin(), shells, commands, transfers, sessions);
        let err = uc
            .execute(req("session://missing/health"))
            .await
            .unwrap_err();
        assert_eq!(
            err,
            DomainError::SessionNotFound(SessionId::new("missing".to_string()))
        );
    }

    #[test]
    fn refused_sub_open_leaves_no_lane_and_no_debouncer_sync() {
        refused_sub_open_leaves_no_lane_and_no_debouncer();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn refused_sub_open_leaves_no_lane_and_no_debouncer() {
        let adapter = lane_admin_concrete();
        let activator = Arc::new(RecordingActivator::default());
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let (shells, commands, transfers, sessions) = repos();
        let guard: Arc<dyn ResourceGuard> = Arc::new(RepositoryGuard::new(
            Arc::clone(&shells),
            commands,
            transfers,
            sessions,
        ));
        let uc = SubscribeUseCase::with_activator(
            lane,
            Arc::clone(&activator) as Arc<dyn DebouncerActivator>,
        )
        .with_resource_guard(guard);
        let err = uc.execute(req("shell://ghost/output")).await.unwrap_err();
        assert_eq!(
            err,
            DomainError::ShellNotFound(ShellId::new("ghost".to_string()))
        );
        assert!(adapter.list_subs().is_empty());
        assert!(activator.uris().is_empty());
        shells.insert(sample_shell("ghost")).await.unwrap();
        uc.execute(req("shell://ghost/output")).await.unwrap();
        assert_eq!(adapter.list_subs().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn refused_then_created_resource_can_be_subscribed() {
        let (shells, commands, transfers, sessions) = repos();
        let guard: Arc<dyn ResourceGuard> = Arc::new(RepositoryGuard::new(
            Arc::clone(&shells),
            commands,
            transfers,
            sessions,
        ));
        let uc = SubscribeUseCase::new(lane_admin()).with_resource_guard(guard);
        assert!(uc.execute(req("shell://later/output")).await.is_err());
        shells.insert(sample_shell("later")).await.unwrap();
        assert!(uc.execute(req("shell://later/output")).await.is_ok());
    }

    #[test]
    fn forward_serial_and_rsync_stay_permissive_sync() {
        forward_serial_and_rsync_stay_permissive();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn forward_serial_and_rsync_stay_permissive() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let (shells, commands, transfers, sessions) = repos();
        let uc = guarded(lane, shells, commands, transfers, sessions);
        for uri in [
            "forward://f/events",
            "serial://s/output",
            "rsync://r/progress",
        ] {
            uc.execute(req(uri)).await.unwrap();
        }
        assert_eq!(adapter.list_subs().len(), 3);
    }

    #[test]
    fn completed_command_row_is_accepted_sync() {
        completed_command_row_is_accepted();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn completed_command_row_is_accepted() {
        let commands = Arc::new(DashMapCommandRepo::new());
        commands
            .insert(CommandEntity::new(
                CommandId::new("c-done".to_string()),
                SessionId::new("s".to_string()),
                "true".to_string(),
                Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            ))
            .await
            .unwrap();
        let mut entity = commands
            .get(&CommandId::new("c-done".to_string()))
            .await
            .unwrap()
            .unwrap();
        entity.status = CommandStatus::Completed;
        commands.update(entity).await.unwrap();
        let (shells, _, transfers, sessions) = repos();
        let guard: Arc<dyn ResourceGuard> = Arc::new(RepositoryGuard::new(
            shells,
            Arc::clone(&commands),
            transfers,
            sessions,
        ));
        let uc = SubscribeUseCase::new(lane_admin()).with_resource_guard(guard);
        uc.execute(req("command://c-done/output")).await.unwrap();
    }

    #[test]
    fn completed_transfer_row_is_accepted_sync() {
        completed_transfer_row_is_accepted();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn completed_transfer_row_is_accepted() {
        let transfers = Arc::new(DashMapTransferRepo::new());
        transfers
            .insert(TransferEntity::new(
                TransferId::new("x-done".to_string()),
                SessionId::new("s".to_string()),
                TransferDirection::Upload,
                "/tmp/x".to_string(),
                "/r/x".to_string(),
                Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
                1024,
            ))
            .await
            .unwrap();
        let mut entity = transfers
            .get(&TransferId::new("x-done".to_string()))
            .await
            .unwrap()
            .unwrap();
        entity.status = TransferStatus::Completed;
        transfers.update(entity).await.unwrap();
        let (shells, commands, _, sessions) = repos();
        let guard: Arc<dyn ResourceGuard> = Arc::new(RepositoryGuard::new(
            shells,
            commands,
            Arc::clone(&transfers),
            sessions,
        ));
        let uc = SubscribeUseCase::new(lane_admin()).with_resource_guard(guard);
        uc.execute(req("transfer://x-done/progress")).await.unwrap();
    }

    // ------------------------------------------------------------------
    // Lifetime reaper (`auto_close` / `lease`)
    // ------------------------------------------------------------------

    #[derive(Debug)]
    struct ReaperPeer {
        id: PeerId,
    }

    impl ReaperPeer {
        fn new(id: &str) -> Arc<Self> {
            Arc::new(Self {
                id: PeerId::new(id.to_string()),
            })
        }
    }

    impl PeerHandle for ReaperPeer {
        fn id(&self) -> PeerId {
            self.id.clone()
        }

        fn is_closed(&self) -> bool {
            false
        }
    }

    fn reaper_request(uri: &str, lifetime: SubscriptionLifetime) -> SubscribeRequest {
        SubscribeRequest {
            uri: uri.to_string(),
            lifetime,
            lag_policy: LagPolicy::Snapshot,
            filter: FilterRule::None,
            peer: Some(ReaperPeer::new("peer-reaper")),
            inline_push: false,
        }
    }

    async fn wait_gone(adapter: &SubscriberLaneAdapter<UuidIds>, sub_id: &SubId) {
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
        while adapter.stats_snapshot(sub_id).is_some() {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the lane was not reaped in time"
            );
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }

    #[test]
    fn auto_close_lane_is_reaped_after_grace_window_sync() {
        auto_close_lane_is_reaped_after_grace_window();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn auto_close_lane_is_reaped_after_grace_window() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(lane);
        let outcome = uc
            .execute(reaper_request(
                "shell://reap/output",
                SubscriptionLifetime::AutoClose { grace_ms: 0 },
            ))
            .await
            .unwrap();
        wait_gone(&adapter, &outcome.sub_id).await;
    }

    #[test]
    fn lease_lane_outlives_its_ttl_sync() {
        lease_lane_outlives_its_ttl();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lease_lane_outlives_its_ttl() {
        // A zero TTL is the tight form of the check: the lane must be
        // gone on the first reaper tick, so it cannot outlive its lease.
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(lane);
        let outcome = uc
            .execute(reaper_request(
                "shell://lease/output",
                SubscriptionLifetime::Lease { ttl_secs: 0 },
            ))
            .await
            .unwrap();
        wait_gone(&adapter, &outcome.sub_id).await;
    }

    #[test]
    fn auto_close_activity_extends_the_grace_window_sync() {
        auto_close_activity_extends_the_grace_window();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn auto_close_activity_extends_the_grace_window() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(lane);
        let outcome = uc
            .execute(reaper_request(
                "shell://reap-activity/output",
                SubscriptionLifetime::AutoClose { grace_ms: 200 },
            ))
            .await
            .unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let _ = adapter.advance_cursor(&outcome.sub_id, "shell://reap-activity/output", 1);
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        assert!(
            adapter.stats_snapshot(&outcome.sub_id).is_some(),
            "activity must extend the grace window"
        );
        wait_gone(&adapter, &outcome.sub_id).await;
    }

    #[test]
    fn auto_close_zero_grace_closes_on_the_first_tick_sync() {
        auto_close_zero_grace_closes_on_the_first_tick();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn auto_close_zero_grace_closes_on_the_first_tick() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(lane);
        let outcome = uc
            .execute(reaper_request(
                "shell://reap-zero/output",
                SubscriptionLifetime::AutoClose { grace_ms: 0 },
            ))
            .await
            .unwrap();
        wait_gone(&adapter, &outcome.sub_id).await;
    }

    #[test]
    fn lease_zero_ttl_closes_on_the_first_tick_sync() {
        lease_zero_ttl_closes_on_the_first_tick();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lease_zero_ttl_closes_on_the_first_tick() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(lane);
        let outcome = uc
            .execute(reaper_request(
                "shell://lease-zero/output",
                SubscriptionLifetime::Lease { ttl_secs: 0 },
            ))
            .await
            .unwrap();
        wait_gone(&adapter, &outcome.sub_id).await;
    }

    #[test]
    fn manual_lane_is_never_reaped_sync() {
        manual_lane_is_never_reaped();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn manual_lane_is_never_reaped() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let uc = SubscribeUseCase::new(lane);
        let outcome = uc
            .execute(reaper_request(
                "shell://reap-manual/output",
                SubscriptionLifetime::Manual,
            ))
            .await
            .unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        assert!(adapter.stats_snapshot(&outcome.sub_id).is_some());
    }

    #[test]
    fn close_after_expiry_returns_sub_not_found_sync() {
        close_after_expiry_returns_sub_not_found();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn close_after_expiry_returns_sub_not_found() {
        let adapter = lane_admin_concrete();
        let lane: Arc<dyn LaneAdmin> = Arc::clone(&adapter) as Arc<dyn LaneAdmin>;
        let subscribe = SubscribeUseCase::new(Arc::clone(&lane));
        let outcome = subscribe
            .execute(reaper_request(
                "shell://reap-close/output",
                SubscriptionLifetime::AutoClose { grace_ms: 0 },
            ))
            .await
            .unwrap();
        wait_gone(&adapter, &outcome.sub_id).await;
        let unsubscribe = UnsubscribeUseCase::new(lane);
        let err = unsubscribe
            .execute(UnsubscribeRequest {
                sub_id: outcome.sub_id.clone(),
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }
}
