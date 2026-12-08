//! Inbound DTO.

use crate::domain::peer_id::PeerId;

/// Inbound DTO.
#[derive(Debug, Clone)]
pub struct UnsubscribeResourceRequest {
    /// Caller-supplied URI.
    pub uri: String,
    /// Peer id (must match the id used at subscribe time).
    pub peer_id: PeerId,
}
