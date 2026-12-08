//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::agent_id::AgentId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone, Default)]
pub struct ListSessionsRequest {
    /// Optional agent id used to narrow the universe to sessions bound to a
    /// single agent.
    pub filter_agent_id: Option<AgentId>,
    /// Optional caller-supplied truncation cap. `None` defers to
    /// [`crate::ports::config::ConfigPort::list_items_default`]; values are clamped to
    /// `1..=ConfigPort::list_items_cap`.
    pub max_items: Option<usize>,
}
