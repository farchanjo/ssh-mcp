//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::command_status_filter::CommandStatusFilter;
use crate::domain::ids::SessionId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone, Default)]
pub struct ListCommandsRequest {
    /// Optional session filter narrowing the universe to commands owned by
    /// the given session id. `None` returns commands across every session.
    pub filter_session_id: Option<SessionId>,
    /// Optional lifecycle filter. `None` returns every status.
    pub filter_status: Option<CommandStatusFilter>,
    /// Optional caller-supplied truncation cap. `None` defers to
    /// [`crate::ports::config::ConfigPort::list_items_default`]; supplied values are clamped
    /// to `1..=ConfigPort::list_items_cap`.
    pub max_items: Option<usize>,
    /// Return a bounded grouped count with an empty entry list.
    pub summary: bool,
}
