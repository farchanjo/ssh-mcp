//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::ids::SessionId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct ForwardPortRequest {
    /// Parent session (must already be connected).
    pub session_id: SessionId,
    /// Local TCP port the listener will bind to.
    pub local_port: u16,
    /// Remote host (server-side) the forwarder dials into.
    pub remote_address: String,
    /// Remote TCP port.
    pub remote_port: u16,
}
