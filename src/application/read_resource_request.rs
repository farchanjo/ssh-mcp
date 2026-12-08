//! Inbound DTO. The peer id is required even for stateless resources so

use crate::domain::peer_id::PeerId;

/// Inbound DTO. The peer id is required even for stateless resources so
/// the inbound adapter (etapa H16) can reuse the same plumbing it wires
/// for [`crate::application::subscribe_resource`].
#[derive(Debug, Clone)]
pub struct ReadResourceRequest {
    /// Caller-supplied URI.
    pub uri: String,
    /// Stable peer id used for `?cursor=auto` cursor tracking.
    pub peer_id: PeerId,
}
