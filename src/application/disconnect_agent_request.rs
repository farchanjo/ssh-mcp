//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::agent_id::AgentId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct DisconnectAgentRequest {
    /// Identifier of the agent whose sessions must be disconnected. An
    /// unknown id resolves to a zero-count outcome rather than an error.
    pub agent_id: AgentId,
}
