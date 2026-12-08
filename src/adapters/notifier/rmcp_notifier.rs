//! Production [`crate::ports::notifier::NotifierPort`] adapter backed by rmcp.
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;

use crate::adapters::config::internal::inline_notify_cap;
use crate::domain::error::DomainError;
use crate::domain::inline_payload::InlinePayload;
use crate::infra::mcp::peer_handle::PeerTable;
use crate::ports::notifier::NotifierPort;
use crate::ports::notifier::PeerHandle;
use rmcp::model::CustomNotification;
use rmcp::model::ResourceUpdatedNotificationParam;
use rmcp::model::ServerNotification;
use serde_json::json;
use std::sync::Arc;
/// Production [`crate::ports::notifier::NotifierPort`] adapter backed by rmcp.
///
/// Constructed once at the composition root with the shared
/// [`PeerTable`] and cloned freely (the inner [`Arc`] is cheap to clone).
#[derive(Debug, Clone)]
pub struct RmcpNotifier {
    /// Shared lookup [`crate::domain::peer_id::PeerId`] -> live rmcp peer.
    /// Written by [`crate::adapters::notifier::rmcp_peer_handle::RmcpPeerHandle::resolve`].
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
        let cap_bytes = inline_notify_cap();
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

/// MCP notification method ADR 0012 reserves for v7.1 inline-push
/// delivery. Hosts that signed the matching capability flag at
/// `initialize` time route this method onto the originating subscription.
const NOTIFICATIONS_SSH_OUTPUT: &str = "notifications/ssh/output";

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
mod tests {
    use super::inline_payload_params;
    use crate::domain::inline_payload::InlinePayload;
    use crate::domain::subscription::SubId;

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
