//! Transport-keyed [`PeerTable`] that hands out a stable [`PeerId`] per
//! peer.
//!
//! The [`PeerHandle`](crate::ports::notifier::PeerHandle) adapter that
//! resolves a peer through this table lives in
//! [`crate::adapters::notifier::rmcp_peer_handle`].
//!
//! ## Why a stable [`PeerId`]
//!
//! `subscribe`/`unsubscribe` are routed independently through rmcp; both
//! handlers need to reach the same registry entry. Minting a fresh
//! `UUIDv4` per peer would assign two distinct ids to the same client,
//! leaving `unsubscribe` as a no-op. The fix is a small per-process side
//! table keyed by something stable on the transport:
//!
//! - HTTP Streamable: the `Mcp-Session-Id` header injected by rmcp's
//!   HTTP transport into `RequestContext::extensions` via
//!   [`axum::http::request::Parts`]. Always present after the initial
//!   handshake.
//! - Stdio: a singleton key — only one peer talks to the process.
//!
//! ## Side-effects
//!
//! - [`crate::adapters::notifier::rmcp_peer_handle::RmcpPeerHandle::resolve`]
//!   looks the [`PeerKey`] up in the shared [`PeerTable`] and either
//!   returns the existing [`PeerId`] or mints a fresh one and registers
//!   the live rmcp peer.
//! - The matching [`RmcpNotifier`] reads from the same [`PeerTable`] via
//!   [`PeerTable::lookup_peer`] when fanning out
//!   `notifications/resources/updated`.
//! - The peer-GC pump removes closed peers via [`PeerTable::drop_by_id`].

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use dashmap::DashMap;
use rmcp::Peer;
use rmcp::RoleServer;
use rmcp::model::{CustomNotification, ResourceUpdatedNotificationParam, ServerNotification};
use serde_json::json;
use uuid::Uuid;

use crate::adapters::config::internal::resolve_inline_push_max_bytes_per_notify;
use crate::adapters::notifier::rmcp_peer_handle;
use crate::domain::error::DomainError;
use crate::domain::ids::PeerId;
use crate::domain::inline_payload::InlinePayload;
use crate::ports::notifier::{NotifierPort, PeerHandle};

/// Shared transport-keyed lookup serving both directions:
///
/// - forward: [`PeerKey`] -> stable [`PeerId`] (so subscribe / unsubscribe
///   addressed to the same connection share the same id).
/// - reverse: [`PeerId`] -> live [`rmcp::Peer<RoleServer>`] (so the
///   notifier can fan out without depending on the dyn-erased
///   [`PeerHandle`](crate::ports::notifier::PeerHandle) surface).
///
/// One [`PeerTable`] is created per process at the composition root and
/// shared via [`Arc`]. Construction is intentionally cheap so tests can
/// build their own side tables without setup.
#[derive(Debug, Default)]
pub struct PeerTable {
    /// Forward map: stable [`PeerKey`] -> minted [`PeerId`].
    by_key: DashMap<PeerKey, PeerId>,
    /// Reverse map: [`PeerId`] -> live rmcp [`Peer`].
    by_id: DashMap<PeerId, Peer<RoleServer>>,
}

impl PeerTable {
    /// Build an empty [`PeerTable`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the [`PeerId`] for `key`, minting and registering a new one
    /// when none exists yet. Idempotent: repeat calls with the same
    /// [`PeerKey`] (regardless of the `peer` argument) return the same
    /// [`PeerId`].
    #[must_use]
    pub fn get_or_mint(&self, key: PeerKey, peer: Peer<RoleServer>) -> PeerId {
        if let Some(existing) = self.by_key.get(&key) {
            return existing.value().clone();
        }
        let id = PeerId::new(Uuid::new_v4().to_string());
        // Race-safe insert: if another thread won the mint we re-fetch the
        // winner so every caller agrees on a single id per key.
        let entry = self.by_key.entry(key).or_insert_with(|| id.clone());
        let canonical = entry.value().clone();
        drop(entry);
        self.by_id.entry(canonical.clone()).or_insert(peer);
        canonical
    }

    /// Look the live rmcp [`Peer`] up by [`PeerId`].
    ///
    /// Returns `None` when the peer has already been GC-collected (its
    /// transport closed). The notifier treats a miss as at-most-once
    /// delivery and short-circuits with [`Ok`].
    #[must_use]
    pub fn lookup_peer(&self, id: &PeerId) -> Option<Peer<RoleServer>> {
        self.by_id.get(id).map(|kv| kv.value().clone())
    }

    /// Remove every entry that maps to `id`. Called by the peer-GC pump
    /// when an rmcp transport closes.
    pub fn drop_by_id(&self, id: &PeerId) {
        self.by_id.remove(id);
        self.by_key.retain(|_k, v| v != id);
    }

    /// Walk the reverse map and drop every entry whose underlying rmcp
    /// transport has closed. Returns the number of peers dropped.
    ///
    /// Called periodically by the binary entry points
    /// (`spawn_peer_gc`) since rmcp 3.11 does not raise a callback on
    /// peer disconnect.
    #[must_use]
    pub fn gc_closed_peers(&self) -> usize {
        self.gc_closed_peers_with(|_id| {})
    }

    /// Walk the reverse map and drop every entry whose underlying rmcp
    /// transport has closed. Fires `on_drop` once per evicted [`PeerId`]
    /// (used by ADR 0012 Phase 3 to plug
    /// [`crate::adapters::capability::registry::CapabilityRegistry::forget_peer`]
    /// into the GC pump). Returns the number of peers dropped.
    pub fn gc_closed_peers_with<F>(&self, mut on_drop: F) -> usize
    where
        F: FnMut(&PeerId),
    {
        // Snapshot ids before mutating to avoid `await_holding_lock`-style
        // shard contention; `Peer::is_transport_closed` is sync but we
        // still don't want to hold a shard guard across the prune.
        let to_drop: Vec<PeerId> = self
            .by_id
            .iter()
            .filter(|kv| kv.value().is_transport_closed())
            .map(|kv| kv.key().clone())
            .collect();
        let dropped = to_drop.len();
        for id in to_drop {
            on_drop(&id);
            self.drop_by_id(&id);
        }
        dropped
    }

    /// Number of registered peers. Test helper.
    #[cfg(test)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }
}

/// Alias kept for the `infra` layer, which may import
/// [`crate::adapters::notifier::rmcp_peer`] only.
pub type RmcpPeerHandle = rmcp_peer_handle::RmcpPeerHandle;

/// Alias kept for the `infra` layer, which may import
/// [`crate::adapters::notifier::rmcp_peer`] only.
pub type PeerKey = rmcp_peer_handle::PeerKey;

/// Build a fresh, empty [`PeerTable`] wrapped in an [`Arc`] for sharing.
#[must_use]
pub fn new_peer_table() -> Arc<PeerTable> {
    Arc::new(PeerTable::new())
}

// ---------------------------------------------------------------------------
// Production notifier adapter
// ---------------------------------------------------------------------------

/// MCP notification method ADR 0012 reserves for v7.1 inline-push
/// delivery. Hosts that signed the matching capability flag at
/// `initialize` time route this method onto the originating subscription.
const NOTIFICATIONS_SSH_OUTPUT: &str = "notifications/ssh/output";

/// Production [`crate::ports::notifier::NotifierPort`] adapter backed by rmcp.
///
/// Constructed once at the composition root with the shared
/// [`PeerTable`] and cloned freely (the inner [`Arc`] is cheap to clone).
#[derive(Debug, Clone)]
pub struct RmcpNotifier {
    /// Shared lookup [`crate::domain::ids::PeerId`] -> live rmcp peer.
    /// Written by [`rmcp_peer_handle::RmcpPeerHandle::resolve`].
    peers: Arc<PeerTable>,
}

impl RmcpNotifier {
    /// Build a notifier that resolves peers through the shared `peers`
    /// table.
    #[must_use]
    pub const fn new(peers: Arc<PeerTable>) -> Self {
        Self { peers }
    }
}

impl NotifierPort for RmcpNotifier {
    async fn notify_resource_updated(
        &self,
        peer: Arc<dyn PeerHandle>,
        uri: &str,
    ) -> Result<(), DomainError> {
        let peer_id = peer.id();
        // Snapshot the rmcp peer out of the shared table BEFORE awaiting so
        // we never hold a DashMap shard guard across `.await`. `Peer` is
        // cheap to clone (mpsc::Sender + Arc).
        let Some(rmcp_peer) = self.peers.lookup_peer(&peer_id) else {
            // The matching peer has been GC-collected (transport closed).
            // Resource notifications are at-most-once, so a miss is not
            // an error.
            return Ok(());
        };
        let params = ResourceUpdatedNotificationParam::new(uri.to_string());
        rmcp_peer
            .notify_resource_updated(params)
            .await
            .map_err(|err| DomainError::Transport(err.to_string()))
    }

    async fn notify_ssh_output(
        &self,
        peer: Arc<dyn PeerHandle>,
        payload: InlinePayload,
    ) -> Result<(), DomainError> {
        // ADR 0012 phase 10 — defensive port-boundary guard. The
        // production `LaneFanoutBridge::ship_inline_fragments` path
        // splits every payload through `InlinePayload::split(cap, ..)`
        // so each fragment is under the cap; this branch fires only
        // when a direct port caller (test harness, future SDK consumer)
        // bypasses the splitter and hands a too-large payload.
        let cap_bytes = resolve_inline_push_max_bytes_per_notify();
        if payload.bytes.len() > cap_bytes {
            return Err(DomainError::InlinePushOversize {
                payload_bytes: payload.bytes.len(),
                cap_bytes,
            });
        }
        // Snapshot the rmcp peer BEFORE awaiting, identical to the
        // `notify_resource_updated` path. ADR 0012 reuses the at-most-once
        // semantics: a missing peer means the transport already closed.
        let Some(rmcp_peer) = self.peers.lookup_peer(&peer.id()) else {
            return Ok(());
        };
        let notification = ServerNotification::CustomNotification(CustomNotification::new(
            NOTIFICATIONS_SSH_OUTPUT,
            Some(inline_payload_params(&payload)),
        ));
        rmcp_peer
            .send_notification(notification)
            .await
            .map_err(|err| DomainError::Transport(err.to_string()))
    }
}

/// Serialize an [`InlinePayload`] into the JSON-RPC params object
/// described by ADR 0012 for `notifications/ssh/output`. The wire shape
/// is `{sub_id, uri, seq, cursor_after, bytes_b64, len, truncated}` —
/// `len` is derived from the raw byte slice to keep the domain
/// `bytes.len()` invariant authoritative and avoid carrying a cached
/// length on the wire.
fn inline_payload_params(payload: &InlinePayload) -> serde_json::Value {
    let len = payload.bytes.len();
    let bytes_b64 = BASE64_STANDARD.encode(&payload.bytes);
    json!({
        "sub_id": payload.sub_id.as_str(),
        "uri": payload.uri,
        "seq": payload.seq,
        "cursor_after": payload.cursor_after,
        "bytes_b64": bytes_b64,
        "len": len,
        "truncated": payload.truncated,
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::{PeerKey, PeerTable, RmcpNotifier, inline_payload_params, new_peer_table};
    use crate::adapters::config::internal::{
        INLINE_PUSH_MAX_BYTES_PER_NOTIFY_ENV_VAR, resolve_inline_push_max_bytes_per_notify,
    };
    use crate::domain::error::DomainError;
    use crate::domain::ids::PeerId;
    use crate::domain::inline_payload::InlinePayload;
    use crate::domain::subscription::SubId;
    use crate::ports::notifier::{NotifierPort, PeerHandle};

    #[derive(Debug)]
    struct StubPeer {
        id: PeerId,
        closed: AtomicBool,
    }

    impl StubPeer {
        fn new(id: &str) -> Self {
            Self {
                id: PeerId::new(id.to_string()),
                closed: AtomicBool::new(false),
            }
        }
    }

    impl PeerHandle for StubPeer {
        fn id(&self) -> PeerId {
            self.id.clone()
        }

        fn is_closed(&self) -> bool {
            self.closed.load(Ordering::Relaxed)
        }
    }

    #[test]
    fn new_peer_table_starts_empty() {
        let table: std::sync::Arc<PeerTable> = new_peer_table();
        assert_eq!(table.len(), 0);
    }

    // The next two tests exercise the table directly — no rmcp Peer is
    // available without a live transport, but `get_or_mint` only needs a
    // sentinel value for the reverse map. We construct one through the
    // table's internal API by leaning on `Default` for an empty table and
    // skipping the reverse-map assertion (covered by integration tests in
    // `tests/v4_smoke.rs`).
    #[test]
    fn peer_key_eq_and_hash_distinguishes_variants() {
        use std::collections::HashSet;
        let mut set: HashSet<PeerKey> = HashSet::new();
        set.insert(PeerKey::Http("a".to_string()));
        set.insert(PeerKey::Http("b".to_string()));
        set.insert(PeerKey::Stdio);
        assert_eq!(set.len(), 3);
        assert!(set.contains(&PeerKey::Http("a".to_string())));
        assert!(set.contains(&PeerKey::Stdio));
    }

    #[test]
    fn drop_by_id_clears_both_maps() {
        // Build a side table and emulate `get_or_mint` by inserting
        // directly through DashMap — we cannot construct a real Peer here.
        let table = PeerTable::new();
        let id = PeerId::new("p1".to_string());
        table
            .by_key
            .insert(PeerKey::Http("s".to_string()), id.clone());
        // Skip the reverse-map insert (no Peer in scope) — `drop_by_id`
        // tolerates a missing entry.
        table.drop_by_id(&id);
        assert_eq!(table.by_key.len(), 0);
        assert_eq!(table.by_id.len(), 0);
    }

    fn _assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn rmcp_notifier_is_send_sync() {
        _assert_send_sync::<RmcpNotifier>();
    }

    #[test]
    fn rmcp_notifier_compiles_as_notifier_port() {
        // Trait bound check: `RmcpNotifier` must satisfy `NotifierPort`
        // (the public `Send`-bounded alias minted by `trait_variant`).
        fn _accepts<T: NotifierPort + Send + Sync>(_t: T) {}
        let table = new_peer_table();
        let notifier = RmcpNotifier::new(table);
        _accepts(notifier);
    }

    #[tokio::test]
    async fn notify_unknown_peer_returns_ok_silently() {
        // Peer is not registered in the shared table — the adapter must
        // treat the miss as at-most-once and return Ok.
        let table = new_peer_table();
        let notifier = RmcpNotifier::new(table);
        let peer: Arc<dyn PeerHandle> = Arc::new(StubPeer::new("ghost"));
        let res = notifier
            .notify_resource_updated(peer, "shell://abc/output")
            .await;
        assert!(res.is_ok(), "missing peer must not error: {res:?}");
    }

    #[tokio::test]
    async fn notify_ssh_output_unknown_peer_returns_ok_silently() {
        // Phase-2 mirror of the resource-updated at-most-once contract:
        // the inline-push path must short-circuit with Ok when the
        // matching rmcp peer has already been GC-collected.
        let table = new_peer_table();
        let notifier = RmcpNotifier::new(table);
        let peer: Arc<dyn PeerHandle> = Arc::new(StubPeer::new("ghost"));
        let payload = InlinePayload::new(
            SubId::new("0193f04e-3a2b-7c12-8d11-1f1f04ab92e1".to_string()),
            "shell://abc/output".to_string(),
            1,
            64,
            b"hello".to_vec(),
            false,
        );
        let res = notifier.notify_ssh_output(peer, payload).await;
        assert!(res.is_ok(), "missing peer must not error: {res:?}");
    }

    #[tokio::test]
    async fn notify_ssh_output_returns_oversize_when_payload_exceeds_cap() {
        // ADR 0012 phase 10 — defensive guard at the port boundary.
        // Construct a payload larger than the server cap and confirm
        // the adapter short-circuits with `INLINE_PUSH_OVERSIZE`
        // BEFORE attempting the peer lookup. The lookup table is
        // empty here; if the guard were missing, the function would
        // return `Ok(())` via the at-most-once short-circuit, masking
        // the misuse.
        //
        // Force the cap to its default by clearing the env var; the
        // resolver returns 32 KiB. A `cap + 1024` byte payload trips
        // the guard. The env removal is single-line, immediately
        // followed by the resolver read; no other thread observes the
        // transient unset state.
        // SAFETY: env mutation is consistent with the other env tests
        // in this crate (see `inline_push_max_bytes_per_notify` tests
        // in `adapters/config/internal/mod.rs`).
        #[allow(
            unsafe_code,
            reason = "test-only env mutation paired with immediate read; same shape as the existing env tests in adapters/config/internal/mod.rs"
        )]
        unsafe {
            std::env::remove_var(INLINE_PUSH_MAX_BYTES_PER_NOTIFY_ENV_VAR);
        }
        let cap = resolve_inline_push_max_bytes_per_notify();
        let payload_size = cap + 1024;

        let table = new_peer_table();
        let notifier = RmcpNotifier::new(table);
        let peer: Arc<dyn PeerHandle> = Arc::new(StubPeer::new("p1"));
        let payload = InlinePayload::new(
            SubId::new("0193f04e-3a2b-7c12-8d11-1f1f04ab92e2".to_string()),
            "shell://abc/output".to_string(),
            1,
            payload_size as u64,
            vec![0_u8; payload_size],
            false,
        );
        let res = notifier.notify_ssh_output(peer, payload).await;
        match res {
            Err(DomainError::InlinePushOversize {
                payload_bytes,
                cap_bytes,
            }) => {
                assert_eq!(payload_bytes, payload_size);
                assert_eq!(cap_bytes, cap);
            }
            other => panic!("expected InlinePushOversize, got {other:?}"),
        }
    }

    #[test]
    fn inline_payload_params_shape_matches_adr0012() {
        // ADR 0012 wire shape: `{sub_id, uri, seq, cursor_after,
        // bytes_b64, len, truncated}`. `len` is derived from
        // `bytes.len()` and `bytes_b64` is standard base64.
        let payload = InlinePayload::new(
            SubId::new("0193f04e-3a2b-7c12-8d11-1f1f04ab92e1".to_string()),
            "shell://abc/output".to_string(),
            7,
            128,
            b"hello".to_vec(),
            true,
        );
        let params = inline_payload_params(&payload);
        assert_eq!(params["sub_id"], "0193f04e-3a2b-7c12-8d11-1f1f04ab92e1");
        assert_eq!(params["uri"], "shell://abc/output");
        assert_eq!(params["seq"], 7);
        assert_eq!(params["cursor_after"], 128);
        assert_eq!(params["len"], 5);
        assert_eq!(params["truncated"], true);
        // "hello" -> base64 standard `aGVsbG8=`
        assert_eq!(params["bytes_b64"], "aGVsbG8=");
    }

    #[test]
    fn inline_payload_params_known_answers() {
        let encode = |bytes: &[u8]| {
            let payload = InlinePayload::new(
                SubId::new("0193f04e-3a2b-7c12-8d11-1f1f04ab92e1".to_string()),
                "shell://abc/output".to_string(),
                0,
                bytes.len() as u64,
                bytes.to_vec(),
                false,
            );
            inline_payload_params(&payload)["bytes_b64"]
                .as_str()
                .unwrap()
                .to_string()
        };

        // The empty input is the empty string (RFC 4648 section 10).
        assert_eq!(encode(b""), "");

        // Every byte value, standard alphabet with padding (RFC 4648 section 4).
        let all: Vec<u8> = (0_u8..=255).collect();
        assert_eq!(
            encode(&all),
            "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0+P0BBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWltcXV5fYGFiY2RlZmdoaWprbG1ub3BxcnN0dXZ3eHl6e3x9fn+AgYKDhIWGh4iJiouMjY6PkJGSk5SVlpeYmZqbnJ2en6ChoqOkpaanqKmqq6ytrq+wsbKztLW2t7i5uru8vb6/wMHCw8TFxsfIycrLzM3Oz9DR0tPU1dbX2Nna29zd3t/g4eLj5OXm5+jp6uvs7e7v8PHy8/T19vf4+fr7/P3+/w=="
        );
    }
}
