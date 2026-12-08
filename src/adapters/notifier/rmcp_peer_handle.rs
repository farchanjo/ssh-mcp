//! [`PeerHandle`] adapter wrapping [`rmcp::Peer<RoleServer>`] and its
//! transport-keyed [`PeerKey`].
//!
//! ## Why a stable [`PeerId`]
//!
//! `subscribe`/`unsubscribe` are routed independently through rmcp; both
//! handlers need to reach the same registry entry. Minting a fresh
//! `UUIDv4` per [`RmcpPeerHandle`] would assign two distinct ids to the
//! same client, leaving `unsubscribe` as a no-op. The fix is a small
//! per-process side table keyed by something stable on the transport:
//!
//! - HTTP Streamable: the `Mcp-Session-Id` header injected by rmcp's
//!   `StreamableHttpService` into `RequestContext::extensions` via
//!   [`axum::http::request::Parts`]. Always present after the initial
//!   handshake.
//! - Stdio: a singleton key — only one peer talks to the process.
//!
//! ## Side-effects
//!
//! - [`RmcpPeerHandle::resolve`] looks the [`PeerKey`] up in the shared
//!   [`crate::adapters::notifier::rmcp_peer::PeerTable`] and either returns
//!   the existing [`PeerId`] or mints a fresh one and registers the live
//!   rmcp peer.
//! - The matching [`crate::adapters::notifier::rmcp_adapter::RmcpNotifier`]
//!   reads from the same table via
//!   [`crate::adapters::notifier::rmcp_peer::PeerTable::lookup_peer`] when
//!   fanning out `notifications/resources/updated`.
//! - The peer-GC pump removes closed peers via
//!   [`crate::adapters::notifier::rmcp_peer::PeerTable::drop_by_id`].

use std::sync::Arc;

use axum::http::request::Parts as HttpParts;
use rmcp::Peer;
use rmcp::RoleServer;
use rmcp::service::RequestContext;

use crate::adapters::notifier::rmcp_peer::PeerTable;
use crate::domain::ids::PeerId;
use crate::ports::notifier::PeerHandle;

/// Stable transport-level identity used to derive a single [`PeerId`]
/// across every rmcp call mounted on the same connection.
///
/// HTTP Streamable peers are keyed by their `Mcp-Session-Id` header
/// (case-insensitive — `HeaderMap::get` does the comparison for us).
/// The Stdio transport is singleton: one peer per process.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PeerKey {
    /// HTTP Streamable peer keyed by `Mcp-Session-Id` header value.
    Http(String),
    /// Stdio singleton.
    Stdio,
}

/// Derive a [`PeerKey`] from an inbound rmcp [`RequestContext`].
///
/// Reads the `Mcp-Session-Id` header out of the
/// [`axum::http::request::Parts`] extension that
/// `rmcp::transport::streamable_http_server::StreamableHttpService`
/// injects per request. Falls back to [`PeerKey::Stdio`] when the
/// extension is absent (stdio transport, in-process tests, ...).
#[must_use]
pub fn peer_key_from_context(ctx: &RequestContext<RoleServer>) -> PeerKey {
    if let Some(parts) = ctx.extensions.get::<HttpParts>()
        && let Some(sid) = parts.headers.get("mcp-session-id")
        && let Ok(s) = sid.to_str()
    {
        return PeerKey::Http(s.to_string());
    }
    PeerKey::Stdio
}

/// Production [`PeerHandle`] adapter wrapping a live
/// [`rmcp::Peer<RoleServer>`].
///
/// Created via [`RmcpPeerHandle::resolve`] from a [`RequestContext`];
/// every call resolves the same [`PeerId`] for the same transport-level
/// identity through the shared [`PeerTable`]. The handle itself owns
/// nothing — the [`PeerTable`] is the source of truth for live peers.
#[derive(Debug)]
pub struct RmcpPeerHandle {
    /// Stable identifier shared with every other handle resolved on the
    /// same connection.
    id: PeerId,
    /// Live rmcp peer (also stored in the shared table; we keep a copy
    /// here so [`PeerHandle::is_closed`] does not need a table lookup).
    peer: Peer<RoleServer>,
}

impl RmcpPeerHandle {
    /// Resolve the [`RmcpPeerHandle`] for an inbound rmcp request.
    ///
    /// Looks the request up in `table` by its [`PeerKey`] and either
    /// reuses the existing [`PeerId`] or registers a fresh one. Multiple
    /// rmcp calls mounted on the same transport (subscribe + unsubscribe,
    /// read + subscribe, ...) all see the same [`PeerId`].
    #[must_use]
    pub fn resolve(ctx: &RequestContext<RoleServer>, table: &Arc<PeerTable>) -> Self {
        let key = peer_key_from_context(ctx);
        let id = table.get_or_mint(key, ctx.peer.clone());
        Self {
            id,
            peer: ctx.peer.clone(),
        }
    }

    /// Borrow the wrapped rmcp peer. Internal helper.
    #[must_use]
    pub const fn peer(&self) -> &Peer<RoleServer> {
        &self.peer
    }
}

impl PeerHandle for RmcpPeerHandle {
    fn id(&self) -> PeerId {
        self.id.clone()
    }

    fn is_closed(&self) -> bool {
        self.peer.is_transport_closed()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use crate::ports::notifier::PeerHandle;

    fn _assert_peer_handle_dyn_safe() {
        fn _accepts(_h: &dyn PeerHandle) {}
    }
}
