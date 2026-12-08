//! Subscriber notification port.
//!
//! `PeerHandle` is the sync, dyn-safe handle the registry stores per
//! connected MCP peer. `NotifierPort` is the async port use cases call to
//! deliver `notifications/resources/updated` and (since ADR 0012, v7.1)
//! `notifications/ssh/output` for inline-push delivery. `PeerHandle` is
//! intentionally sync (no AFIT methods) so it remains erasable behind
//! `Arc<dyn PeerHandle>`.

use crate::domain::error::DomainError;
use crate::domain::inline_payload::InlinePayload;
use crate::domain::peer_id::PeerId;
use crate::domain::subscription::SubId;
use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// Stable, dyn-safe handle to a connected MCP peer.
///
/// Implementations wrap the underlying transport (e.g. `rmcp::Peer`) so the
/// registry can keep holding a closed-transport detection method without
/// pulling rmcp into the port crate.
pub trait PeerHandle: Send + Sync + Debug {
    /// Stable identifier minted at subscribe time.
    fn id(&self) -> PeerId;

    /// `true` once the underlying transport has been closed.
    fn is_closed(&self) -> bool;
}

/// Async notifier port. Adapters fan out `resources/updated` notifications.
#[trait_variant::make(NotifierPort: Send)]
pub trait LocalNotifierPort: Sync {
    /// Notify a single peer that `uri` has changed.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::Transport` when the underlying transport
    /// rejects the notification (closed channel, IO failure, etc).
    async fn notify_resource_updated(
        &self,
        peer: Arc<dyn PeerHandle>,
        uri: &str,
    ) -> Result<(), DomainError>;

    /// Deliver an inline-push fragment to the originating peer as a
    /// `notifications/ssh/output` MCP notification.
    ///
    /// Called by the lane-side bridge for subscriptions that negotiated
    /// inline push at `sub_open` time and that the v7.1 capability
    /// handshake authorised (see ADR 0012). The lane composes the
    /// [`InlinePayload`] from its producer ring buffer; this port is
    /// the pure-delivery boundary — payload composition, splitting, and
    /// per-lane stats live on the lane side.
    ///
    /// `peer` mirrors the `notify_resource_updated` shape so adapters
    /// share a single `PeerHandle`-to-transport resolver. The payload is
    /// moved (not borrowed) so adapters take ownership of `bytes`
    /// without an intermediate copy. Implementations MUST NOT hold any
    /// lock across the underlying `.await`; the production rmcp adapter
    /// snapshots the cheap-to-clone [`rmcp::Peer`] out of its lookup
    /// table before awaiting.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::Transport` when the underlying transport
    /// rejects the notification (closed channel, IO failure, ...). The
    /// production rmcp adapter treats a missing peer (already GC'd
    /// because the transport closed) as at-most-once delivery and
    /// returns `Ok(())`.
    async fn notify_ssh_output(
        &self,
        peer: Arc<dyn PeerHandle>,
        payload: InlinePayload,
    ) -> Result<(), DomainError>;
}

/// Sync, dyn-safe activator for the per-resource debouncer task.
///
/// Lets `sub_open`-only flows wake the same debouncer the
/// legacy `resources/subscribe` path uses, so producer pokes /
/// byte-threshold flushes drive the URI broadcast pipeline. Composition
/// root wires the production [`crate::adapters::subscription::memory_registry::MemoryRegistry`] as the impl.
pub trait DebouncerActivator: Send + Sync + Debug + 'static {
    /// Ensure a debouncer task is running for the resource URI.
    /// Idempotent — re-calling on a live debouncer is a no-op.
    fn ensure_for_uri(&self, uri: &str);
}

/// Sync, dyn-safe forwarder for legacy producer pokes.
///
/// The runtime-side adapters (russh, sftp, serial) feed the legacy
/// `SUBSCRIPTION_REGISTRY` singleton via `poke` / `record_bytes`. The
/// hexagonal [`crate::adapters::subscription::memory_registry::MemoryRegistry`] runs alongside — without forwarding,
/// `sub_open` lanes only see the 1 s force-flush tick. Composition
/// root installs an implementation backed by the hexagonal registry so
/// every legacy producer event also wakes the lane bridge.
pub trait ProducerForwarder: Send + Sync + Debug + 'static {
    /// Forward a producer poke (resource updated, no byte counter
    /// change) to the hexagonal registry.
    fn forward_poke(&self, kind: super::resource_kind::ResourceKind, id: &str);

    /// Forward a producer byte delta to the hexagonal registry's
    /// per-URI byte counter.
    fn forward_record_bytes(
        &self,
        kind: super::resource_kind::ResourceKind,
        id: &str,
        bytes_added: usize,
    );

    /// ADR 0012 phase 9 — byte-tail variant. Default impl forwards
    /// to [`Self::forward_record_bytes`] with the byte count, so
    /// implementations that only care about the legacy debouncer
    /// remain unchanged. The composition root forwarder overrides to
    /// also drive the inline-push lane fan-out.
    fn forward_tail_bytes(
        &self,
        kind: super::resource_kind::ResourceKind,
        id: &str,
        bytes_added: &[u8],
    ) {
        self.forward_record_bytes(kind, id, bytes_added.len());
    }

    /// Forward a head-truncation compensation to the hexagonal registry.
    ///
    /// Called by
    /// [`crate::adapters::subscription::legacy::SubscriptionRegistry::compensate_truncation`]
    /// after its local cursor walk so both cursor indexes move together.
    /// Default impl is a no-op for fakes that keep no hexagonal cursors.
    fn forward_truncation(&self, _uri: &str, _bytes_dropped: u64) {}

    /// Forward a terminal resource to the hexagonal registry.
    ///
    /// Called by
    /// [`crate::adapters::subscription::legacy::SubscriptionRegistry::end_resource`]
    /// so the resource-end operation runs on the hexagonal side as well.
    /// Default impl is a no-op for fakes without a hexagonal registry.
    fn forward_resource_end(&self, _kind: super::resource_kind::ResourceKind, _id: &str) {}

    /// Run the hexagonal peer GC and close the lanes of every closed peer.
    ///
    /// Called once per peer-GC tick by
    /// [`crate::adapters::subscription::legacy`]. Returns the number of
    /// peers dropped. Default impl reports `0`.
    fn forward_lane_gc(&self) -> usize {
        0
    }
}

/// URI-keyed bridge for the legacy broadcast pipeline.
///
/// Fans `resources/updated` notifications out to every per-`SubId`
/// lane bound to a URI. Composition root installs an implementation
/// on the `MemoryRegistry` so legacy broadcast wakes up
/// `sub_open`-created lanes without a dedicated Phase 4 drain
/// task. Implementations also increment per-lane atomics
/// (`events_sent`, `bytes_sent`). Boxed-future return so the trait
/// stays dyn-safe — `MemoryRegistry` stores it as
/// `ArcSwap<Option<Arc<dyn LaneNotifierBridge>>>`.
pub trait LaneNotifierBridge: Send + Sync + Debug + 'static {
    /// Notify every lane bound to `uri`. `bytes_added` is the byte
    /// count that triggered the broadcast (used to increment lane
    /// `bytes_sent`).
    fn notify_lanes<'a>(
        &'a self,
        uri: &'a str,
        bytes_added: usize,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

    /// ADR 0012 phase 9 (B2 ordering fix) — synchronous producer-side
    /// hook for the inline-push path. The producer calls this with the
    /// actual byte tail it just appended; the bridge fans out only to
    /// opt-in inline lanes (legacy `resources/updated` notifications
    /// are still delivered by the debouncer-driven [`Self::notify_lanes`]
    /// at the regular cadence).
    ///
    /// This method is intentionally **synchronous** (returns `()`, no
    /// boxed future). The per-lane `seq`/`cursor_after` MUST be minted
    /// on the caller thread, in producer-call order, BEFORE any task is
    /// spawned — otherwise two back-to-back writes to the same `uri`
    /// could have their sequence numbers assigned in reversed order by
    /// the multi-thread runtime and the peer would reconstruct the byte
    /// stream out of order. Implementations do the `fetch_add` here and
    /// defer only the async notifier send onto a detached task.
    ///
    /// Default impl is a no-op so test bridges that do not care about
    /// the inline path compile without change.
    fn notify_lanes_inline(&self, _uri: &str, _bytes_added: &[u8]) {}

    /// Deliver the single catch-up `notifications/resources/updated` for a
    /// lane that has just left the paused state.
    ///
    /// Called once, after [`crate::ports::lane_admin::LaneAdmin::resume`]
    /// reports a true-to-false transition. Implementations resolve the lane
    /// by `sub_id`; an unknown lane or a lane without a peer is a no-op, and
    /// a transport failure is logged rather than returned.
    fn notify_lane<'a>(
        &'a self,
        _sub_id: &'a SubId,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async {})
    }

    /// Close every lane bound to `uri`.
    ///
    /// Called by the resource-end operation of
    /// [`crate::adapters::subscription::memory_registry::MemoryRegistry`]
    /// before the per-resource maps are removed, so no lane survives its
    /// resource. Best-effort: a per-lane close failure is swallowed.
    /// Default impl closes nothing.
    fn close_lanes<'a>(&'a self, _uri: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async {})
    }

    /// Close every lane whose stored peer transport is closed and return
    /// the distinct URIs touched.
    ///
    /// Called once per peer-GC tick by the hexagonal registry forwarder.
    /// Default impl returns an empty list.
    fn gc_closed_lanes(&self) -> Vec<String> {
        Vec::new()
    }

    /// Drop the inline-dispatch channel of `uri`, if any.
    ///
    /// Called by the resource-end operation after [`Self::close_lanes`] so
    /// the channel map cannot outlive its resource. Default impl is a
    /// no-op.
    fn remove_inline_channel(&self, _uri: &str) {}

    /// Whether any live lane is currently opted into inline push.
    ///
    /// The registry reads this before formatting a URI or touching the
    /// lane fan-out, so a resource without an inline lane keeps the
    /// producer path allocation-free. Default impl reports `false` for
    /// bridges that never deliver inline.
    fn has_inline_lanes(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::{LaneNotifierBridge, NotifierPort, PeerHandle, ProducerForwarder};

    fn _assert_peer_dyn_safe(_h: &dyn PeerHandle) {}

    fn _assert_notifier_port<T: NotifierPort>() {}

    #[derive(Debug)]
    struct ForwarderStub;

    impl ProducerForwarder for ForwarderStub {
        fn forward_poke(&self, _kind: crate::ports::resource_kind::ResourceKind, _id: &str) {}

        fn forward_record_bytes(
            &self,
            _kind: crate::ports::resource_kind::ResourceKind,
            _id: &str,
            _bytes_added: usize,
        ) {
        }
    }

    #[derive(Debug)]
    struct BridgeStub;

    impl LaneNotifierBridge for BridgeStub {
        fn notify_lanes<'a>(
            &'a self,
            _uri: &'a str,
            _bytes_added: usize,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
            Box::pin(async {})
        }
    }

    #[test]
    fn producer_forwarder_defaults_are_noops() {
        let forwarder = ForwarderStub;
        forwarder.forward_truncation("shell://x/output", 16);
        forwarder.forward_resource_end(crate::ports::resource_kind::ResourceKind::Shell, "x");
        assert_eq!(forwarder.forward_lane_gc(), 0);
    }

    #[tokio::test]
    async fn lane_bridge_defaults_are_noops() {
        let bridge = BridgeStub;
        bridge.close_lanes("shell://x/output").await;
        bridge.remove_inline_channel("shell://x/output");
        assert!(bridge.gc_closed_lanes().is_empty());
        assert!(!bridge.has_inline_lanes());
    }

    #[test]
    fn dyn_peer_handle_compiles_in_arc() {
        // The `Arc<dyn PeerHandle>` shape used by NotifierPort must be
        // constructable in test code — proves dyn-safety.
        #[derive(Debug)]
        struct Stub;
        impl PeerHandle for Stub {
            fn id(&self) -> crate::domain::peer_id::PeerId {
                crate::domain::peer_id::PeerId::new("p".to_string())
            }
            fn is_closed(&self) -> bool {
                false
            }
        }
        let handle: std::sync::Arc<dyn PeerHandle> = std::sync::Arc::new(Stub);
        assert_eq!(handle.id().as_str(), "p");
        assert!(!handle.is_closed());
    }
}
