//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::ids::SessionId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct DisconnectRequest {
    /// Session to disconnect.
    pub session_id: SessionId,
}
