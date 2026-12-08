//! Outbound DTO surfacing the freshly minted forwarder.

use crate::domain::forward_id::ForwardId;
use crate::domain::ids::SessionId;

/// Outbound DTO surfacing the freshly minted forwarder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardPortOutcome {
    /// Stable identifier minted at start time.
    pub forward_id: ForwardId,
    /// Echo of the requesting session.
    pub session_id: SessionId,
    /// Echo of the local port.
    pub local_port: u16,
    /// Echo of the remote host.
    pub remote_address: String,
    /// Echo of the remote port.
    pub remote_port: u16,
    /// RFC 3339 timestamp the forwarder was started.
    pub started_at: String,
}
