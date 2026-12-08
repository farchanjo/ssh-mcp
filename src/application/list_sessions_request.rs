//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::agent_id::AgentId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct ListSessionsRequest {
    /// Optional agent id used to narrow the universe to sessions bound to a
    /// single agent.
    pub filter_agent_id: Option<AgentId>,
    /// Optional caller-supplied truncation cap. `None` defers to
    /// [`crate::ports::config::ConfigPort::list_items_default`]; values are clamped to
    /// `1..=ConfigPort::list_items_cap`.
    pub max_items: Option<usize>,
    /// Report the total count only, with an empty entry list.
    pub summary: bool,
    /// Run the per-session health probe. When false, health is unknown and
    /// dead sessions are not purged.
    pub probe: bool,
}

impl Default for ListSessionsRequest {
    fn default() -> Self {
        Self {
            filter_agent_id: None,
            max_items: None,
            summary: false,
            probe: true,
        }
    }
}
