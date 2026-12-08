//! `sub_open` use case: open a subscription lane.

use std::sync::Arc;

use crate::adapters::capability::registry::{CapabilityFlag, CapabilityRegistry};
use crate::application::read_resource::{canonical_uri, parse_uri};
use crate::application::resource_guard::ResourceGuard;
use crate::domain::error::DomainError;
use crate::domain::ids::PeerId;
use crate::domain::subscription::{FilterRule, LagPolicy, SubId, SubscriptionLifetime};
use crate::ports::notifier::{DebouncerActivator, PeerHandle};
use crate::ports::subscriber_lane::{LaneAdmin, LanePolicy};
use crate::ports::subscriber_registry::ResourceKind;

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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::{SubscribeRequest, SubscribeUseCase};
    use crate::adapters::capability::registry::{CapabilityFlag, CapabilityRegistry};
    use crate::adapters::id_generator::uuid::UuidIds;
    use crate::adapters::repo::dashmap::command::DashMapCommandRepo;
    use crate::adapters::repo::dashmap::session::DashMapSessionRepo;
    use crate::adapters::repo::dashmap::shell::DashMapShellRepo;
    use crate::adapters::repo::dashmap::transfer::DashMapTransferRepo;
    use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use crate::application::resource_guard::{RepositoryGuard, ResourceGuard};
    use crate::application::subscription_admin::query::tests::{
        lane_admin, lane_admin_concrete, repos,
    };
    use crate::application::subscription_admin::unsubscribe::{
        UnsubscribeRequest, UnsubscribeUseCase,
    };
    use crate::domain::command::{CommandEntity, CommandStatus};
    use crate::domain::error::DomainError;
    use crate::domain::ids::{CommandId, PeerId, SessionId, ShellId, TransferId};
    use crate::domain::shell::{ShellEntity, ShellTerminal};
    use crate::domain::subscription::{FilterRule, LagPolicy, SubId, SubscriptionLifetime};
    use crate::domain::transfer::{TransferDirection, TransferEntity, TransferStatus};
    use crate::ports::command_repo::CommandRepository;
    use crate::ports::notifier::{DebouncerActivator, PeerHandle};
    use crate::ports::shell_repo::ShellRepository;
    use crate::ports::subscriber_lane::{LaneAdmin, SubscriberLanePort};
    use crate::ports::transfer_repo::TransferRepository;
    use chrono::{TimeZone, Utc};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    #[test]
    fn subscribe_returns_sub_id_and_canonical_uri() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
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
        });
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
    async fn subscribe_max_subs_uri_cap_returns_typed_error() {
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

    // ------------------------------------------------------------------
    // ADR 0012 phase 5 -- SubscribeUseCase inline-push capability gate
    // ------------------------------------------------------------------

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
